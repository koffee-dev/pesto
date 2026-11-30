package pesto.state

import pesto.canvas.PickPhase
import pesto.engine.EngineEvent
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class SelectionDraftTest {
    @Test fun rectangleSpansTheDragInAnyDirection() {
        val d = SelectionDraft(SelectionKind.Rectangle)
        d.start(50f, 60f)
        d.move(10f, 20f)
        val poly = assertNotNull(d.end(10f, 20f, 5f))
        assertEquals(listOf(10f to 20f, 50f to 20f, 50f to 60f, 10f to 60f), poly)
    }

    @Test fun ellipseIsInsideItsBox() {
        val d = SelectionDraft(SelectionKind.Ellipse)
        d.start(0f, 0f)
        val poly = assertNotNull(d.end(100f, 50f, 5f))
        assertEquals(SelectionDraft.ELLIPSE_POINTS, poly.size)
        assertTrue(poly.all { (x, y) -> x in -0.01f..100.01f && y in -0.01f..50.01f })
    }

    @Test fun aTapIsTooSmallToSelect() {
        val d = SelectionDraft(SelectionKind.Rectangle)
        d.start(5f, 5f)
        assertNull(d.end(5.2f, 5.3f, 5f))
    }

    @Test fun polygonAddsCornersAndClosesOnTheFirst() {
        val d = SelectionDraft(SelectionKind.Polygon)
        for ((x, y) in listOf(0f to 0f, 100f to 0f, 100f to 100f)) {
            d.start(x, y)
            assertNull(d.end(x, y, 5f))
        }
        d.start(2f, 1f)
        val poly = assertNotNull(d.end(2f, 1f, 5f), "a tap on the first corner closes")
        assertEquals(3, poly.size)
    }

    @Test fun lassoSendsAPolygonAndTheShortcutAdds() {
        val engine = RecordingEngine()
        val state = EditorState(engine)
        state.selectFrescoTool(FrescoTool.Selection)
        state.toolPointer(PickPhase.Start, 10f, 10f)
        state.toolPointer(PickPhase.Move, 80f, 10f)
        state.toolPointer(PickPhase.Move, 80f, 80f)
        state.toolPointer(PickPhase.End, 10f, 80f)
        val cmd = engine.commands.last()
        assertTrue("Polygon" in cmd && "Replace" in cmd, cmd)
        assertNull(state.selectionDraft)
        // Holding the Touch Shortcut adds to the selection.
        state.shortcut.press()
        state.toolPointer(PickPhase.Start, 100f, 100f)
        state.toolPointer(PickPhase.Move, 150f, 100f)
        state.toolPointer(PickPhase.End, 150f, 150f)
        assertTrue("\"Add\"" in engine.commands.last(), engine.commands.last())
    }

    @Test fun tappingTheCanvasDeselects() {
        val engine = RecordingEngine()
        val state = EditorState(engine)
        state.selectFrescoTool(FrescoTool.Selection)
        state.selectionKind = SelectionKind.Rectangle
        state.onEvent(EngineEvent.Selection(true, listOf(listOf(0f to 0f, 10f to 0f, 10f to 10f, 0f to 0f))))
        state.toolPointer(PickPhase.Start, 50f, 50f)
        state.toolPointer(PickPhase.End, 50f, 50f)
        assertTrue("Deselect" in engine.commands.last(), engine.commands.last())
    }

    @Test fun theMagicWandSelectsOnATap() {
        val engine = RecordingEngine()
        val state = EditorState(engine)
        state.selectFrescoTool(FrescoTool.Selection)
        state.selectionKind = SelectionKind.MagicWand
        state.wandTolerance = 40f
        state.wandAllLayers = true
        state.toolPointer(PickPhase.Start, 30f, 40f)
        val cmd = engine.commands.last()
        assertTrue("Wand" in cmd && "0.4" in cmd && "\"all_layers\":true" in cmd && "Replace" in cmd, cmd)
        state.toolPointer(PickPhase.End, 30f, 40f)
        assertEquals(cmd, engine.commands.last(), "pen-up sends nothing more")
    }
}
