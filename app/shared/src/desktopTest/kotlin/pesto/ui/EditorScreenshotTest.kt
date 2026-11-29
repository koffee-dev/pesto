package pesto.ui

import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.unit.Density
import androidx.compose.ui.use
import org.jetbrains.skia.EncodedImageFormat
import pesto.canvas.DesktopCanvasHost
import pesto.canvas.DragMode
import pesto.canvas.PenSource
import pesto.engine.Commands
import pesto.engine.EngineConfig
import pesto.engine.NativeEngine
import pesto.ui.editor.EditorScreen
import pesto.ui.theme.FrescoTheme
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * Renders the real editor (engine included) headlessly, draws a stroke through the UI, and writes
 * `build/screenshots/editor-chrome.png` for review.
 */
@OptIn(ExperimentalComposeUiApi::class)
class EditorScreenshotTest {
    @Test
    fun editorShellRendersAndDraws() {
        val dir = Files.createTempDirectory("pesto-shot").toFile()
        val brushes = File("../../engine/assets/brushes").takeIf { it.isDirectory }?.absolutePath
        NativeEngine(EngineConfig(cacheDir = dir.resolve("cache").path, brushesDir = brushes)).use { engine ->
            val model = AppModel(engine)
            engine.command(Commands.requestBrushes())
            engine.command(Commands.newDocument(1600, 1200, 132f, dir.resolve("Sketch.pesto").path))
            engine.sync()
            engine.pollEvents().forEach { e ->
                model.state.onEvent(e)
                if (e is pesto.engine.EngineEvent.DocumentOpened) model.controller.setDocumentSize(e.width, e.height)
            }
            model.state.selectBrush("pesto.sketch.pencil")
            model.state.setSize(14f)
            ImageComposeScene(1920, 1052, Density(1f)) {
                FrescoTheme {
                    EditorScreen(model.state, model.ui, "Untitled - November 29, 2026 8.33.49", onHome = {}, onSettings = {}) { m ->
                        DesktopCanvasHost(engine, model.controller, PenSource(engine), { DragMode.Draw }, { Offset.Zero }, m)
                    }
                }
            }.use { scene ->
                var t = 0L
                fun frame() = run { t += 16_000_000L; engine.sync(); engine.pollEvents().forEach(model.state::onEvent); scene.render(t) }
                repeat(3) { frame() }
                scene.sendPointerEvent(PointerEventType.Press, Offset(500f, 400f))
                for (i in 1..40) {
                    scene.sendPointerEvent(PointerEventType.Move, Offset(500f + i * 15f, 400f + kotlin.math.sin(i / 5f) * 80f))
                    frame()
                }
                scene.sendPointerEvent(PointerEventType.Release, Offset(1100f, 400f))
                var image = frame()
                repeat(6) { image = frame() }
                val out = File("build/screenshots").apply { mkdirs() }.resolve("editor-chrome.png")
                out.writeBytes(image.encodeToData(EncodedImageFormat.PNG)!!.bytes)
                assertTrue(out.length() > 0)
            }
        }
        dir.deleteRecursively()
    }
}
