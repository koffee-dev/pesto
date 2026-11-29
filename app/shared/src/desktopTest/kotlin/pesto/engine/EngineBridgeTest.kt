package pesto.engine

import java.nio.file.Files
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class EngineBridgeTest {
    private val dir = Files.createTempDirectory("pesto-bridge").toFile()
    private val engine = NativeEngine(EngineConfig(cacheDir = dir.resolve("cache").path))

    @AfterTest
    fun tearDown() {
        engine.close()
        dir.deleteRecursively()
    }

    private fun events(): List<EngineEvent> {
        engine.sync()
        return engine.pollEvents()
    }

    @Test
    fun strokeThroughJniPaintsPixels() {
        engine.attachOffscreen(256, 256)
        engine.command(Commands.newDocument(256, 256, 72f, dir.resolve("doc.pesto").path))
        engine.command(Commands.setColor(0f, 0f, 0f, 1f))
        val n = 25
        val samples = FloatArray(n * SAMPLE_STRIDE)
        val times = LongArray(n)
        for (i in 0 until n) {
            samples[i * SAMPLE_STRIDE] = 20f + i * 9f
            samples[i * SAMPLE_STRIDE + 1] = 128f
            samples[i * SAMPLE_STRIDE + 2] = 0.8f
            times[i] = i * 4_000_000L
        }
        engine.stroke(StrokePhase.Down, ToolKind.Stylus, samples, times, 1, FloatArray(0), LongArray(0), 0)
        engine.stroke(StrokePhase.Move, ToolKind.Stylus, samples.copyOfRange(SAMPLE_STRIDE, samples.size), times.copyOfRange(1, n), n - 1, FloatArray(0), LongArray(0), 0)
        engine.stroke(StrokePhase.Up, ToolKind.Stylus, FloatArray(0), LongArray(0), 0, FloatArray(0), LongArray(0), 0)
        engine.requestFrame(200_000_000L)
        engine.sync()
        val frame = IntArray(256 * 256)
        assertTrue(engine.readOffscreen(frame))
        val darkest = (24 until 232).minOf { x -> (frame[128 * 256 + x] shr 16) and 0xFF }
        assertTrue(darkest < 40, "stroke not visible, darkest red=$darkest")
    }

    @Test
    fun eventsParse() {
        engine.attachOffscreen(64, 64)
        engine.command(Commands.newDocument(64, 64, 72f, dir.resolve("e.pesto").path))
        val evs = events()
        val layers = evs.filterIsInstance<EngineEvent.LayersChanged>().last()
        assertEquals(1, layers.layers.size)
        assertEquals("Layer 1", layers.layers[0].name)
        assertEquals(layers.layers[0].id, layers.active)
        assertTrue(evs.any { it is EngineEvent.UndoState && !it.canUndo })
        assertTrue(evs.any { it is EngineEvent.DocumentOpened && it.width == 64 })
    }

    @Test
    fun badCommandJsonReportsErrorInsteadOfCrashing() {
        engine.command("{\"NotACommand\":1}")
        assertTrue(events().any { it is EngineEvent.Error })
    }
}
