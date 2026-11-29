package pesto.state

import pesto.engine.BrushInfo
import pesto.engine.EngineApi
import pesto.engine.EngineEvent
import pesto.engine.LayerInfo
import pesto.engine.StrokePhase
import pesto.engine.ToolKind
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

private class RecordingEngine : EngineApi {
    val commands = mutableListOf<String>()
    override fun stroke(phase: StrokePhase, tool: ToolKind, samples: FloatArray, times: LongArray, count: Int,
                        predicted: FloatArray, predictedTimes: LongArray, predictedCount: Int) {}
    override fun command(json: String) { commands += json }
    override fun requestFrame(vsyncNanos: Long) {}
    override fun sync() {}
    override fun pollEvents(): List<EngineEvent> = emptyList()
    override fun close() {}
}

class EditorStateTest {
    private val pencil = BrushInfo("pesto.sketch.pencil", "Pencil", "Sketching", 5f, 1f, 1f, 25f)
    private val ink = BrushInfo("pesto.ink.pen", "Ink Pen", "Ink", 6f, 1f, 1f, 55f)
    private val hardEraser = BrushInfo("pesto.eraser.hard", "Hard Eraser", "Erasers", 30f, 1f, 1f, 20f)

    private fun state(): Pair<EditorState, RecordingEngine> {
        val e = RecordingEngine()
        val s = EditorState(e)
        s.onEvent(EngineEvent.Brushes(listOf(pencil, ink, hardEraser)))
        return s to e
    }

    @Test
    fun sizePerBrushIsRemembered() {
        val (s, _) = state()
        s.selectBrush(pencil.id)
        s.setSize(12f)
        s.selectBrush(ink.id)
        assertEquals(6f, s.current.size)
        s.selectBrush(pencil.id)
        assertEquals(12f, s.current.size)
    }

    @Test
    fun switchingEraserKeepsBrushSettings() {
        val (s, e) = state()
        s.selectBrush(ink.id)
        s.setSize(9f)
        s.selectTool(Tool.Eraser)
        assertEquals(hardEraser.id, s.activeBrushId)
        assertTrue(e.commands.last().contains("\"SetEraser\":true") || e.commands.any { it.contains("\"SetEraser\":true") })
        s.selectTool(Tool.Brush)
        assertEquals(ink.id, s.activeBrushId)
        assertEquals(9f, s.current.size)
        assertTrue(e.commands.any { it.contains("\"SetEraser\":false") })
    }

    @Test
    fun selectingBrushSendsItsSettings() {
        val (s, e) = state()
        s.selectBrush(pencil.id)
        val cmd = e.commands.last { it.contains("SetBrush") }
        assertTrue(cmd.contains("\"preset_id\":\"pesto.sketch.pencil\""), cmd)
        assertTrue(cmd.contains("\"size_px\":5.0"), cmd)
        assertTrue(cmd.contains("\"smoothing\":25.0"), cmd)
    }

    @Test
    fun colorIsSentAsRgb() {
        val (s, e) = state()
        s.setColor(Hsva(h = 0f, s = 1f, v = 1f, a = 0.5f))
        assertTrue(e.commands.last().contains("\"SetColor\":[1.0,0.0,0.0,0.5]"), e.commands.last())
    }

    @Test
    fun layerEventsUpdateLayerList() {
        val (s, _) = state()
        val l = LayerInfo(3, "Pixel", "Layer 1", visible = true, locked = false, alphaLock = false, opacity = 1f, blend = "Normal")
        s.onEvent(EngineEvent.LayersChanged(listOf(l), 3))
        assertEquals(listOf(l), s.layers)
        assertEquals(3L, s.activeLayer)
        s.onEvent(EngineEvent.UndoState(canUndo = true, canRedo = false))
        assertTrue(s.canUndo)
        assertFalse(s.canRedo)
    }

    @Test
    fun toggleVisibilitySendsLayerProps() {
        val (s, e) = state()
        val l = LayerInfo(3, "Pixel", "Layer 1", visible = true, locked = false, alphaLock = false, opacity = 1f, blend = "Normal")
        s.onEvent(EngineEvent.LayersChanged(listOf(l), 3))
        s.toggleVisible(3)
        assertTrue(e.commands.last().contains("\"visible\":false"), e.commands.last())
    }

    @Test
    fun rejectedStrokeShowsMessage() {
        val (s, _) = state()
        s.onEvent(EngineEvent.StrokeRejected("Hidden"))
        assertEquals("This layer is hidden", s.toast)
    }
}
