package pesto.canvas

import pesto.engine.EngineApi
import pesto.engine.EngineEvent
import pesto.engine.SAMPLE_STRIDE
import pesto.engine.StrokePhase
import pesto.engine.ToolKind
import pesto.input.GestureConfig
import pesto.input.Pointer
import pesto.input.PointerEvent
import pesto.input.PointerKind
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private class FakeEngine : EngineApi {
    data class Stroke(val phase: StrokePhase, val tool: ToolKind, val samples: List<Float>, val times: List<Long>, val predicted: Int)
    val strokes = mutableListOf<Stroke>()
    val commands = mutableListOf<String>()
    var frames = 0

    override fun stroke(phase: StrokePhase, tool: ToolKind, samples: FloatArray, times: LongArray, count: Int,
                        predicted: FloatArray, predictedTimes: LongArray, predictedCount: Int) {
        strokes += Stroke(phase, tool, samples.take(count * SAMPLE_STRIDE), times.take(count), predictedCount)
    }
    override fun command(json: String) { commands += json }
    override fun requestFrame(vsyncNanos: Long) { frames++ }
    override fun sync() {}
    override fun pollEvents(): List<EngineEvent> = emptyList()
    override fun close() {}
}

class CanvasControllerTest {
    private fun p(id: Long, kind: PointerKind, x: Float, y: Float, tMs: Long) =
        Pointer(id, kind, x, y, 0.6f, 0.1f, 0.2f, tMs * 1_000_000)

    private fun raw(x: Float, y: Float, tMs: Long) = RawSample(x, y, 0.6f, 0.1f, 0.2f, tMs * 1_000_000)

    /** Canvas 1000x1000 fitted into an 800x800 viewport: zoom 0.736, pan (32, 32). */
    private fun controller(engine: FakeEngine) = CanvasController(engine, GestureConfig(), snapAngleDeg = 5f).apply {
        setDocumentSize(1000, 1000)
        setViewport(800, 800)
    }

    @Test
    fun penStrokeSendsCanvasSpaceSamplesWithHistory() {
        val e = FakeEngine()
        val c = controller(e)
        val zoom = 800f * 0.92f / 1000f
        c.handle(PointerEvent.Down(p(1, PointerKind.Stylus, 32f, 32f, 0)), mapOf(1L to listOf(raw(32f, 32f, 0))))
        c.handle(
            PointerEvent.Move(listOf(p(1, PointerKind.Stylus, 32f + 2 * zoom, 32f, 8))),
            mapOf(1L to listOf(raw(32f + zoom, 32f, 4), raw(32f + 2 * zoom, 32f, 8))),
            predicted = mapOf(1L to listOf(raw(32f + 3 * zoom, 32f, 12))),
        )
        c.handle(PointerEvent.Up(p(1, PointerKind.Stylus, 32f + 2 * zoom, 32f, 10)), mapOf(1L to listOf(raw(32f + 2 * zoom, 32f, 10))))
        assertEquals(listOf(StrokePhase.Down, StrokePhase.Move, StrokePhase.Up), e.strokes.map { it.phase })
        assertTrue(e.strokes.all { it.tool == ToolKind.Stylus })
        val move = e.strokes[1]
        assertEquals(2, move.times.size)
        assertEquals(1f, move.samples[0], 1e-3f)
        assertEquals(0f, move.samples[1], 1e-3f)
        assertEquals(2f, move.samples[SAMPLE_STRIDE], 1e-3f)
        assertEquals(0.6f, move.samples[2], 1e-6f)
        assertEquals(1, move.predicted)
    }

    @Test
    fun twoFingerDragUpdatesEngineView() {
        val e = FakeEngine()
        val c = controller(e)
        val before = e.commands.size
        c.handle(PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)), emptyMap())
        c.handle(PointerEvent.Down(p(2, PointerKind.Finger, 200f, 100f, 5)), emptyMap())
        c.handle(PointerEvent.Move(listOf(p(1, PointerKind.Finger, 150f, 100f, 300), p(2, PointerKind.Finger, 250f, 100f, 300))), emptyMap())
        val view = e.commands.drop(before).last { it.contains("\"View\"") }
        assertTrue(view.contains("\"pan\":[82.0,32.0]"), view)
        assertTrue(e.strokes.isEmpty())
    }

    @Test
    fun twoFingerTapSendsUndo() {
        val e = FakeEngine()
        val c = controller(e)
        c.handle(PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)), emptyMap())
        c.handle(PointerEvent.Down(p(2, PointerKind.Finger, 200f, 100f, 10)), emptyMap())
        c.handle(PointerEvent.Up(p(1, PointerKind.Finger, 100f, 100f, 100)), emptyMap())
        c.handle(PointerEvent.Up(p(2, PointerKind.Finger, 200f, 100f, 110)), emptyMap())
        assertEquals("\"Undo\"", e.commands.last())
    }

    @Test
    fun viewportChangeRefitsUntilUserNavigates() {
        val e = FakeEngine()
        val c = controller(e)
        c.setViewport(400, 400)
        assertEquals(400f * 0.92f / 1000f, c.view.zoom, 1e-5f)
    }

    @Test
    fun anyInputRequestsAFrame() {
        val e = FakeEngine()
        val c = controller(e)
        var asked = 0
        c.onNeedsFrame = { asked++ }
        c.handle(PointerEvent.Down(p(1, PointerKind.Stylus, 50f, 50f, 0)), mapOf(1L to listOf(raw(50f, 50f, 0))))
        assertTrue(asked > 0)
    }

    @Test
    fun longPressSendsPickColorInCanvasSpace() {
        val e = FakeEngine()
        var now = 0L
        val c = CanvasController(e, GestureConfig(), snapAngleDeg = 5f, clockNs = { now }).apply {
            setDocumentSize(1000, 1000)
            setViewport(800, 800)
        }
        val picks = mutableListOf<Pair<PickPhase, Pair<Float, Float>>>()
        c.onPick = { phase, x, y -> picks += phase to (x to y) }
        c.handle(PointerEvent.Down(p(1, PointerKind.Finger, 32f, 32f, 0)), emptyMap())
        now = 600_000_000
        c.tick()
        assertEquals(listOf(PickPhase.Start to (32f to 32f)), picks)
        assertTrue(e.commands.last().startsWith("""{"PickColor":{"x":0.0,"y":0.0"""), e.commands.last())
        c.handle(PointerEvent.Up(p(1, PointerKind.Finger, 32f, 32f, 700)), emptyMap())
        assertEquals(PickPhase.End, picks.last().first)
        assertTrue(e.strokes.isEmpty())
    }

    @Test
    fun eyedropperModeTurnsPenStrokeIntoPicks() {
        val e = FakeEngine()
        val c = controller(e)
        c.pickMode = { true }
        val phases = mutableListOf<PickPhase>()
        c.onPick = { phase, _, _ -> phases += phase }
        c.handle(PointerEvent.Down(p(1, PointerKind.Stylus, 100f, 100f, 0)), mapOf(1L to listOf(raw(100f, 100f, 0))))
        c.handle(PointerEvent.Move(listOf(p(1, PointerKind.Stylus, 120f, 100f, 8))), mapOf(1L to listOf(raw(120f, 100f, 8))))
        c.handle(PointerEvent.Up(p(1, PointerKind.Stylus, 120f, 100f, 10)), mapOf(1L to listOf(raw(120f, 100f, 10))))
        assertEquals(listOf(PickPhase.Start, PickPhase.Move, PickPhase.End), phases)
        assertTrue(e.strokes.isEmpty())
        assertEquals(3, e.commands.count { it.startsWith("{\"PickColor\"") })
    }
}
