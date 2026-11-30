package pesto.state

import pesto.canvas.PickPhase
import pesto.engine.EngineEvent
import pesto.engine.LayerInfo
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class TransformSessionTest {
    private fun near(a: Float, b: Float, eps: Float = 0.01f) = assertTrue(abs(a - b) < eps, "$a != $b")
    private fun near(p: Pair<Float, Float>, x: Float, y: Float, eps: Float = 0.01f) {
        near(p.first, x, eps)
        near(p.second, y, eps)
    }

    private fun box() = TransformSession(100f, 100f, 200f, 150f)

    @Test fun dragInsideMoves() {
        val t = box()
        t.down(150f, 120f, 5f)
        assertTrue(t.move(170f, 160f))
        t.up()
        near(t.handle(TransformHandle.TopLeft), 120f, 140f)
        near(t.handle(TransformHandle.BottomRight), 220f, 190f)
    }

    @Test fun cornerScalesUniformlyAboutTheOppositeCorner() {
        val t = box()
        // Grab bottom-right (200,150) and pull it to (300, 160): uniform scale from top-left.
        t.down(200f, 150f, 5f)
        t.move(300f, 200f)
        near(t.handle(TransformHandle.TopLeft), 100f, 100f)
        val (x, y) = t.handle(TransformHandle.BottomRight)
        near((x - 100f) / 100f, (y - 100f) / 50f) // same factor on both axes
        assertTrue(x > 250f)
    }

    @Test fun edgeStretchesOneAxis() {
        val t = box()
        t.down(200f, 125f, 5f) // Right edge midpoint
        t.move(250f, 140f)
        near(t.handle(TransformHandle.TopLeft), 100f, 100f)
        near(t.handle(TransformHandle.BottomRight), 250f, 150f)
    }

    @Test fun dragOutsideRotatesAboutTheCentreAndSnaps() {
        val t = box()
        // Centre (150,125). Start right of the box, sweep to straight below: +90°.
        t.down(260f, 125f, 5f)
        t.move(150f, 300f)
        val (cx, cy) = t.center
        near(cx, 150f)
        near(cy, 125f)
        val m = t.matrix
        near(atan2(m.d, m.a), (PI / 2).toFloat(), 1e-3f)
        // 2° away from 90° snaps back to exactly 90°.
        t.move(150f - 175f * 0.035f, 300f)
        near(atan2(t.matrix.d, t.matrix.a), (PI / 2).toFloat(), 1e-4f)
    }

    @Test fun flipsMirrorAboutTheBoxCentre() {
        val t = box()
        t.flip(horizontal = true)
        near(t.handle(TransformHandle.TopLeft), 200f, 100f)
        t.flip(horizontal = true)
        near(t.handle(TransformHandle.TopLeft), 100f, 100f)
        t.flip(horizontal = false)
        near(t.handle(TransformHandle.TopLeft), 100f, 150f)
        t.reset()
        assertEquals(Affine(), t.matrix)
    }

    @Test fun inverseUndoesTheMatrix() {
        val m = Affine.rotate(0.7f, 10f, 20f) * Affine.scale(2f, 0.5f, 3f, 4f) * Affine.translate(5f, -6f)
        near((m.inverse() * m).apply(37f, -11f), 37f, -11f, 1e-3f)
    }

    private fun layer(id: Long) = LayerInfo(id, "Pixel", "Layer $id", true, locked = false, alphaLock = false, opacity = 1f, blend = "Normal")

    @Test fun theToolBoxesTheLayerAndDoneCommits() {
        val engine = RecordingEngine()
        val state = EditorState(engine)
        state.onEvent(EngineEvent.LayersChanged(listOf(layer(1)), active = 1))
        state.selectFrescoTool(FrescoTool.MoveTransform)
        assertTrue(engine.commands.last().contains("Begin"))
        state.onEvent(EngineEvent.Transform(true, listOf(10f, 20f, 110f, 70f)))
        // Drag inside the box (view is identity): an Update with the translation goes out.
        state.transformPointer(PickPhase.Start, 50f, 40f)
        state.transformPointer(PickPhase.Move, 80f, 90f)
        state.transformPointer(PickPhase.End, Float.NaN, Float.NaN)
        val update = engine.commands.last()
        assertTrue("Update" in update && "30.0" in update && "50.0" in update, update)
        state.commitTransform()
        assertTrue(engine.commands.last().contains("Commit"))
        // The engine ends the box; the tool immediately boxes the layer again.
        state.onEvent(EngineEvent.Transform(false, listOf(0f, 0f, 0f, 0f)))
        assertNull(state.transform)
        assertTrue(engine.commands.last().contains("Begin"))
    }

    @Test fun aRefusedLayerIsNotRetriedAndLeavingTheToolCommits() {
        val engine = RecordingEngine()
        val state = EditorState(engine)
        state.onEvent(EngineEvent.LayersChanged(listOf(layer(1)), active = 1))
        state.selectFrescoTool(FrescoTool.MoveTransform)
        state.onEvent(EngineEvent.Transform(false, listOf(0f, 0f, 0f, 0f))) // empty layer: refused
        val sent = engine.commands.size
        state.onEvent(EngineEvent.LayersChanged(listOf(layer(1)), active = 1))
        assertEquals(sent, engine.commands.size, "no retry on the same layer")
        state.onEvent(EngineEvent.LayersChanged(listOf(layer(1), layer(2)), active = 2))
        assertTrue(engine.commands.last().contains("Begin"), "a new active layer gets a box")
        state.onEvent(EngineEvent.Transform(true, listOf(0f, 0f, 10f, 10f)))
        state.selectFrescoTool(FrescoTool.PixelBrush)
        assertTrue(engine.commands.any { "Commit" in it }, "leaving the tool applies the box")
    }
}
