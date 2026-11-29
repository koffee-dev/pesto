package pesto.canvas

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.unit.Density
import androidx.compose.ui.use
import org.jetbrains.skia.Bitmap
import pesto.engine.Commands
import pesto.engine.EngineConfig
import pesto.engine.NativeEngine
import pesto.input.GestureConfig
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertTrue

@OptIn(ExperimentalComposeUiApi::class)
class DesktopCanvasHostTest {
    private fun darkestRed(bitmap: Bitmap, y: Int, x0: Int, x1: Int) = (x0 until x1).minOf { x -> (bitmap.getColor(x, y) shr 16) and 0xFF }

    @Test
    fun mouseDragPaintsThroughTheRealCanvasHost() {
        val dir = Files.createTempDirectory("pesto-host").toFile()
        NativeEngine(EngineConfig(cacheDir = dir.resolve("cache").path)).use { engine ->
            engine.command(Commands.newDocument(300, 300, 72f, dir.resolve("d.pesto").path))
            engine.command(Commands.setColor(0f, 0f, 0f, 1f))
            engine.command(Commands.setBrush("pesto.builtin.round", 10f, 1f, 1f, 0f))
            val controller = CanvasController(engine, GestureConfig(), snapAngleDeg = 5f)
            controller.setDocumentSize(300, 300)
            ImageComposeScene(300, 300, Density(1f)) {
                DesktopCanvasHost(engine, controller, PenSource(engine), { DragMode.Draw }, { Offset.Zero }, Modifier.fillMaxSize())
            }.use { scene ->
                var t = 0L
                fun frame(): org.jetbrains.skia.Image {
                    t += 16_000_000L
                    engine.sync()
                    return scene.render(t)
                }
                repeat(3) { frame() }
                scene.sendPointerEvent(PointerEventType.Press, Offset(40f, 150f))
                for (i in 1..20) {
                    scene.sendPointerEvent(PointerEventType.Move, Offset(40f + i * 11f, 150f))
                    frame()
                }
                scene.sendPointerEvent(PointerEventType.Release, Offset(260f, 150f))
                var image = frame()
                repeat(4) { image = frame() }
                val bitmap = Bitmap.makeFromImage(image)
                val darkest = darkestRed(bitmap, 150, 60, 240)
                assertTrue(darkest < 60, "stroke not visible through the canvas host (darkest red $darkest)")
                assertTrue(darkestRed(bitmap, 40, 60, 240) > 200, "paper should stay white away from the stroke")
            }
        }
        dir.deleteRecursively()
    }
}
