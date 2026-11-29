package pesto

import android.content.Intent
import android.os.Build
import android.os.Bundle
import androidx.core.content.FileProvider
import pesto.debug.ReportExporter
import pesto.platform.AndroidSettingsStore
import pesto.ui.settings.ExperimentalHost
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import pesto.canvas.AndroidCanvasHost
import pesto.docs.DocumentStore
import pesto.engine.Commands
import pesto.engine.EngineConfig
import pesto.engine.NativeEngine
import pesto.ui.App
import pesto.ui.AppHost
import pesto.ui.AppModel
import java.io.File

/** Version of the brush set bundled in the APK; bump to recopy brushes on update. */
private const val BRUSH_SET_VERSION = 1

open class PestoActivity : ComponentActivity() {
    private lateinit var engine: NativeEngine
    private var onImagePicked: ((String) -> Unit)? = null
    private var onBrushPicked: ((String) -> Unit)? = null

    private val pickBrush = registerForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        val callback = onBrushPicked ?: return@registerForActivityResult
        onBrushPicked = null
        uri ?: return@registerForActivityResult
        val name = contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { c -> if (c.moveToFirst()) c.getString(0) else null } ?: "imported.pbrush"
        if (!name.endsWith(".pbrush", ignoreCase = true) && !name.endsWith(".abr", ignoreCase = true)) return@registerForActivityResult
        val dest = File(cacheDir, name)
        contentResolver.openInputStream(uri)?.use { input -> dest.outputStream().use { input.copyTo(it) } }
        callback(dest.path)
    }

    private val pickImage = registerForActivityResult(ActivityResultContracts.GetContent()) { uri ->
        val callback = onImagePicked ?: return@registerForActivityResult
        onImagePicked = null
        uri ?: return@registerForActivityResult
        // Engine reads files, not content URIs: copy into the cache first.
        val name = contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { c -> if (c.moveToFirst()) c.getString(0) else null } ?: "import"
        val dest = File(cacheDir, "import-${System.currentTimeMillis()}-$name")
        contentResolver.openInputStream(uri)?.use { input -> dest.outputStream().use { input.copyTo(it) } }
        callback(dest.path)
    }

    /** Copies the bundled `.pbrush` files to app storage (the engine reads plain files). */
    private fun installBrushes(): File {
        val dir = File(filesDir, "brushes")
        val stamp = File(dir, ".version")
        val bundled = assets.list("brushes").orEmpty().filter { it.endsWith(".pbrush") }.sorted()
        // Recopy when the bundled set changes (version bump, or brushes added to a private build).
        val version = "$BRUSH_SET_VERSION:${bundled.size}:${bundled.hashCode()}"
        if (stamp.takeIf { it.exists() }?.readText() != version) {
            dir.mkdirs()
            bundled.forEach { name ->
                assets.open("brushes/$name").use { input -> File(dir, name).outputStream().use { input.copyTo(it) } }
            }
            stamp.writeText(version)
        }
        return dir
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        pesto.platform.Haptics.attach(window.decorView)
        if (isEmulator()) android.system.Os.setenv("WGPU_BACKEND", "gl", false)
        engine = NativeEngine(EngineConfig(cacheDir = File(cacheDir, "engine").path, brushesDir = installBrushes().path))
        val model = AppModel(engine, AndroidSettingsStore(this))
        val store = DocumentStore(File(filesDir, "documents"))
        val metrics = resources.displayMetrics
        setContent {
            App(
                model = model,
                host = AppHost(
                    listDocuments = store::list,
                    newDocumentPath = store::newPath,
                    deleteDocument = store::delete,
                    pickImage = { callback -> onImagePicked = callback; pickImage.launch("image/*") },
                    pickBrushFile = { callback -> onBrushPicked = callback; pickBrush.launch("*/*") },
                    screenSize = maxOf(metrics.widthPixels, metrics.heightPixels) to minOf(metrics.widthPixels, metrics.heightPixels),
                    experimental = ExperimentalHost(
                        recordingPath = { File(recordingsDir(), "session-${stamp()}.pinput").path },
                        exportReport = { shareReport(model) },
                    ),
                ),
                canvas = { modifier -> AndroidCanvasHost(engine, model.controller, modifier) },
            )
        }
    }

    private fun recordingsDir() = File(filesDir, "recordings").apply { mkdirs() }

    private fun stamp() = SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(Date())

    /** Writes the device report zip and opens the share sheet for it (FileProvider `reports`). */
    private fun shareReport(model: AppModel): String? = runCatching {
        val m = resources.displayMetrics
        val device = buildMap {
            put("manufacturer", Build.MANUFACTURER)
            put("model", Build.MODEL)
            put("android", "${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")
            if (Build.VERSION.SDK_INT >= 31) put("soc", "${Build.SOC_MANUFACTURER} ${Build.SOC_MODEL}")
            put("screen_px", "${m.widthPixels}x${m.heightPixels}")
            put("density", m.density.toString())
        }
        val zip = ReportExporter.export(File(cacheDir, "reports"), device, model.state.frameStats,
            recordingsDir().listFiles()?.toList().orEmpty(), stamp())
        val uri = FileProvider.getUriForFile(this, "$packageName.reports", zip)
        val send = Intent(Intent.ACTION_SEND).setType("application/zip")
            .putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        startActivity(Intent.createChooser(send, "Share Pesto report"))
        zip.path
    }.getOrNull()

    /** Emulators only have a software Vulkan that cannot present; use GLES there. */
    private fun isEmulator() = android.os.Build.HARDWARE.let { it == "ranchu" || it == "goldfish" } ||
        android.os.Build.FINGERPRINT.contains("generic")

    override fun onPause() {
        super.onPause()
        // Finishes any stroke and saves (Fresco saves when you leave the app).
        engine.command(Commands.background())
    }

    override fun onResume() {
        super.onResume()
        engine.command(Commands.foreground())
    }

    override fun onDestroy() {
        engine.sync()
        engine.close()
        super.onDestroy()
    }
}
