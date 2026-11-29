package pesto

import android.os.Bundle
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
        if (stamp.takeIf { it.exists() }?.readText() != BRUSH_SET_VERSION.toString()) {
            dir.deleteRecursively()
            dir.mkdirs()
            assets.list("brushes").orEmpty().filter { it.endsWith(".pbrush") }.forEach { name ->
                assets.open("brushes/$name").use { input -> File(dir, name).outputStream().use { input.copyTo(it) } }
            }
            stamp.writeText(BRUSH_SET_VERSION.toString())
        }
        return dir
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        pesto.platform.Haptics.attach(window.decorView)
        if (isEmulator()) android.system.Os.setenv("WGPU_BACKEND", "gl", false)
        engine = NativeEngine(EngineConfig(cacheDir = File(cacheDir, "engine").path, brushesDir = installBrushes().path))
        val model = AppModel(engine)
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
                    screenSize = maxOf(metrics.widthPixels, metrics.heightPixels) to minOf(metrics.widthPixels, metrics.heightPixels),
                ),
                canvas = { modifier -> AndroidCanvasHost(engine, model.controller, modifier) },
            )
        }
    }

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
