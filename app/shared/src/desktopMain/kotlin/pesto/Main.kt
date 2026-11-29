package pesto

import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isAltPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.type
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.WindowState
import androidx.compose.ui.window.application
import androidx.compose.ui.unit.dp
import com.sun.jna.Native
import pesto.canvas.DesktopCanvasHost
import pesto.debug.ReportExporter
import pesto.ui.settings.ExperimentalHost
import pesto.canvas.PenSource
import pesto.canvas.Shortcut
import pesto.canvas.dragModeFor
import pesto.canvas.shortcutFor
import pesto.docs.DocumentStore
import pesto.engine.Commands
import pesto.engine.EngineConfig
import pesto.engine.NativeEngine
import pesto.state.Tool
import pesto.ui.App
import pesto.ui.AppModel
import pesto.ui.AppHost
import java.awt.FileDialog
import java.io.File

/** Brush library: `-Dpesto.brushes=<dir>`, else the repo's generated brushes (dev runs). */
private fun brushesDir(): String? =
    System.getProperty("pesto.brushes")
        ?: listOf("engine/assets/brushes", "../engine/assets/brushes", "../../engine/assets/brushes")
            .map(::File).firstOrNull { it.isDirectory }?.absolutePath

fun main() = application {
    val home = File(System.getProperty("user.home"), "Pesto")
    val store = remember { DocumentStore(File(home, "Documents")) }
    val engine = remember { NativeEngine(EngineConfig(cacheDir = File(home, "cache").path, brushesDir = brushesDir())) }
    val model = remember { AppModel(engine, pesto.platform.DesktopSettingsStore()) }
    val windowState = remember { WindowState(width = 1400.dp, height = 900.dp) }
    var spaceHeld = false
    var rHeld = false

    Window(
        onCloseRequest = {
            engine.command(Commands.background())
            engine.sync()
            engine.close()
            exitApplication()
        },
        title = "Pesto",
        state = windowState,
        onPreviewKeyEvent = { e ->
            if (e.key == Key.Spacebar) spaceHeld = e.type == KeyEventType.KeyDown
            if (e.key == Key.R && !e.isCtrlPressed) rHeld = e.type == KeyEventType.KeyDown
            if (e.type != KeyEventType.KeyDown) return@Window false
            val c = model.controller
            val s = model.state
            val shortcut = shortcutFor(e.key, e.isCtrlPressed, e.isShiftPressed, e.isAltPressed)
            when (shortcut) {
                Shortcut.Undo -> engine.command(Commands.undo())
                Shortcut.Redo -> engine.command(Commands.redo())
                Shortcut.Fit -> c.fit()
                Shortcut.ZoomIn -> c.zoomBy(1.25f)
                Shortcut.ZoomOut -> c.zoomBy(0.8f)
                Shortcut.FlipHorizontal -> c.flipHorizontal()
                Shortcut.Eraser -> s.selectTool(Tool.Eraser)
                Shortcut.PixelBrush, Shortcut.LastBrush -> s.selectTool(Tool.Brush)
                Shortcut.NewLayer -> s.addLayer()
                Shortcut.ClearLayer -> s.clearLayer(s.activeLayer)
                Shortcut.ToggleLayerVisibility -> s.toggleVisible(s.activeLayer)
                Shortcut.ToggleLayerLock -> s.toggleLock(s.activeLayer)
                Shortcut.PreviousLayer, Shortcut.NextLayer -> {
                    val i = s.layers.indexOfFirst { it.id == s.activeLayer }
                    s.layers.getOrNull(if (shortcut == Shortcut.NextLayer) i + 1 else i - 1)?.let { s.selectLayer(it.id) }
                }
                else -> return@Window false
            }
            true
        },
    ) {
        val pen = remember { PenSource(engine) }
        LaunchedEffect(Unit) {
            // Pen data comes from the Win32 pointer hook (AWT reports pens as plain mice).
            runCatching { engine.installPenHook(Native.getWindowID(window)) }
        }
        App(
            model = model,
            host = AppHost(
                listDocuments = store::list,
                newDocumentPath = store::newPath,
                deleteDocument = store::delete,
                pickImage = { onPicked ->
                    val dialog = FileDialog(window, "Import image", FileDialog.LOAD).apply {
                        setFilenameFilter { _, name -> name.lowercase().let { it.endsWith(".png") || it.endsWith(".jpg") || it.endsWith(".jpeg") } }
                        isVisible = true
                    }
                    dialog.file?.let { onPicked(File(dialog.directory, it).path) }
                },
                pickBrushFile = { onPicked ->
                    val dialog = FileDialog(window, "Add brushes", FileDialog.LOAD).apply {
                        setFilenameFilter { _, name -> name.lowercase().let { it.endsWith(".pbrush") || it.endsWith(".abr") } }
                        isVisible = true
                    }
                    dialog.file?.let { onPicked(File(dialog.directory, it).path) }
                },
                screenSize = 2200 to 1440,
                experimental = ExperimentalHost(
                    recordingPath = { File(File(home, "recordings").apply { mkdirs() }, "session-${stamp()}.pinput").path },
                    exportReport = {
                        runCatching {
                            val device = mapOf(
                                "os" to "${System.getProperty("os.name")} ${System.getProperty("os.version")}",
                                "java" to System.getProperty("java.version"),
                            )
                            val recordings = File(home, "recordings").listFiles()?.toList().orEmpty()
                            ReportExporter.export(File(home, "reports"), device, model.state.frameStats, recordings, stamp()).path
                        }.getOrNull()
                    },
                ),
            ),
            canvas = { modifier ->
                DesktopCanvasHost(
                    engine, model.controller, pen,
                    dragMode = { dragModeFor(spaceHeld, rHeld) },
                    windowOriginOnScreen = {
                        val scale = window.graphicsConfiguration.defaultTransform.scaleX.toFloat()
                        val content = window.contentPane.locationOnScreen
                        Offset(content.x * scale, content.y * scale)
                    },
                    modifier = modifier,
                )
            },
        )
    }
}

private fun stamp(): String = java.text.SimpleDateFormat("yyyyMMdd-HHmmss", java.util.Locale.US).format(java.util.Date())
