package pesto.input

import pesto.engine.ToolKind
import kotlin.math.PI
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

private const val MS = 1_000_000L

class GestureClassifierTest {
    private fun p(id: Long, kind: PointerKind, x: Float, y: Float, tMs: Long) =
        Pointer(id, kind, x, y, pressure = 0.5f, tilt = 0f, orientation = 0f, timeNs = tMs * MS)

    private fun GestureClassifier.feed(vararg events: PointerEvent): List<GestureAction> = events.flatMap { onEvent(it) }

    @Test
    fun stylusDrawsWhileFingersIgnored() {
        val g = GestureClassifier(GestureConfig())
        val out = g.feed(
            PointerEvent.Down(p(1, PointerKind.Stylus, 10f, 10f, 0)),
            PointerEvent.Down(p(2, PointerKind.Finger, 300f, 300f, 5)),
            PointerEvent.Move(listOf(p(1, PointerKind.Stylus, 20f, 10f, 10), p(2, PointerKind.Finger, 320f, 300f, 10))),
            PointerEvent.Up(p(2, PointerKind.Finger, 320f, 300f, 15)),
            PointerEvent.Up(p(1, PointerKind.Stylus, 30f, 10f, 20)),
        )
        assertEquals(
            listOf(GestureAction.StrokeBegin(1, ToolKind.Stylus), GestureAction.StrokeMove(1), GestureAction.StrokeEnd(1)),
            out,
        )
    }

    @Test
    fun fingerDoesNotDrawByDefault() {
        val g = GestureClassifier(GestureConfig())
        val out = g.feed(
            PointerEvent.Down(p(1, PointerKind.Finger, 10f, 10f, 0)),
            PointerEvent.Move(listOf(p(1, PointerKind.Finger, 60f, 10f, 30))),
            PointerEvent.Up(p(1, PointerKind.Finger, 60f, 10f, 400)),
        )
        assertTrue(out.none { it is GestureAction.StrokeBegin })
    }

    @Test
    fun fingerDrawsWhenEnabled() {
        val g = GestureClassifier(GestureConfig(fingerDrawing = true))
        val out = g.feed(
            PointerEvent.Down(p(1, PointerKind.Finger, 10f, 10f, 0)),
            PointerEvent.Move(listOf(p(1, PointerKind.Finger, 60f, 10f, 200))),
            PointerEvent.Up(p(1, PointerKind.Finger, 60f, 10f, 400)),
        )
        assertEquals(GestureAction.StrokeBegin(1, ToolKind.Finger), out.first())
        assertEquals(GestureAction.StrokeEnd(1), out.last())
    }

    @Test
    fun twoFingerTapUndo() {
        val g = GestureClassifier(GestureConfig())
        val out = g.feed(
            PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)),
            PointerEvent.Down(p(2, PointerKind.Finger, 200f, 100f, 20)),
            PointerEvent.Up(p(1, PointerKind.Finger, 102f, 101f, 120)),
            PointerEvent.Up(p(2, PointerKind.Finger, 201f, 100f, 130)),
        )
        assertEquals(listOf<GestureAction>(GestureAction.Undo), out)
    }

    @Test
    fun threeFingerTapRedo() {
        val g = GestureClassifier(GestureConfig())
        val out = g.feed(
            PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)),
            PointerEvent.Down(p(2, PointerKind.Finger, 200f, 100f, 10)),
            PointerEvent.Down(p(3, PointerKind.Finger, 300f, 100f, 20)),
            PointerEvent.Up(p(1, PointerKind.Finger, 100f, 100f, 150)),
            PointerEvent.Up(p(2, PointerKind.Finger, 200f, 100f, 150)),
            PointerEvent.Up(p(3, PointerKind.Finger, 300f, 100f, 160)),
        )
        assertEquals(listOf<GestureAction>(GestureAction.Redo), out)
    }

    @Test
    fun slowTwoFingerTouchIsNotATap() {
        val g = GestureClassifier(GestureConfig())
        val out = g.feed(
            PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)),
            PointerEvent.Down(p(2, PointerKind.Finger, 200f, 100f, 20)),
            PointerEvent.Up(p(1, PointerKind.Finger, 100f, 100f, 600)),
            PointerEvent.Up(p(2, PointerKind.Finger, 200f, 100f, 610)),
        )
        assertTrue(out.none { it == GestureAction.Undo })
    }

    @Test
    fun twoFingerDragNavigates() {
        val g = GestureClassifier(GestureConfig())
        val out = g.feed(
            PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)),
            PointerEvent.Down(p(2, PointerKind.Finger, 200f, 100f, 10)),
            PointerEvent.Move(listOf(p(1, PointerKind.Finger, 150f, 140f, 100), p(2, PointerKind.Finger, 250f, 140f, 100))),
        )
        val nav = out.filterIsInstance<GestureAction.Navigate>().single()
        assertEquals(50f, nav.panDx, 0.01f)
        assertEquals(40f, nav.panDy, 0.01f)
        assertEquals(1f, nav.scale, 1e-4f)
        assertEquals(0f, nav.rotation, 1e-4f)
    }

    @Test
    fun pinchProducesScaleAboutCentroid() {
        val g = GestureClassifier(GestureConfig())
        val out = g.feed(
            PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)),
            PointerEvent.Down(p(2, PointerKind.Finger, 200f, 100f, 10)),
            PointerEvent.Move(listOf(p(1, PointerKind.Finger, 50f, 100f, 400), p(2, PointerKind.Finger, 250f, 100f, 400))),
        )
        val nav = out.filterIsInstance<GestureAction.Navigate>().single()
        assertEquals(2f, nav.scale, 1e-4f)
        assertEquals(150f, nav.pivotX, 0.01f)
        assertEquals(100f, nav.pivotY, 0.01f)
    }

    @Test
    fun twoFingerTwistRotates() {
        val g = GestureClassifier(GestureConfig())
        val out = g.feed(
            PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)),
            PointerEvent.Down(p(2, PointerKind.Finger, 200f, 100f, 10)),
            PointerEvent.Move(listOf(p(1, PointerKind.Finger, 150f, 50f, 400), p(2, PointerKind.Finger, 150f, 150f, 400))),
        )
        val nav = out.filterIsInstance<GestureAction.Navigate>().single()
        assertEquals((PI / 2).toFloat(), nav.rotation, 1e-3f)
    }

    @Test
    fun secondFingerWithin100msCancelsPalmStroke() {
        val g = GestureClassifier(GestureConfig(fingerDrawing = true))
        val out = g.feed(
            PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)),
            PointerEvent.Move(listOf(p(1, PointerKind.Finger, 110f, 100f, 30))),
            PointerEvent.Down(p(2, PointerKind.Finger, 200f, 100f, 60)),
            PointerEvent.Move(listOf(p(1, PointerKind.Finger, 130f, 120f, 120), p(2, PointerKind.Finger, 220f, 120f, 120))),
        )
        val cancel = out.indexOf(GestureAction.StrokeCancel(1))
        assertTrue(cancel >= 0, "$out")
        assertTrue(out.drop(cancel).any { it is GestureAction.Navigate })
    }

    @Test
    fun penHoverBlocksTouchStrokes() {
        val g = GestureClassifier(GestureConfig(fingerDrawing = true))
        val out = g.feed(
            PointerEvent.HoverMove(p(9, PointerKind.Stylus, 50f, 50f, 0)),
            PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 5)),
            PointerEvent.Move(listOf(p(1, PointerKind.Finger, 150f, 100f, 50))),
            PointerEvent.Up(p(1, PointerKind.Finger, 150f, 100f, 300)),
        )
        assertTrue(out.isEmpty(), "$out")
    }

    @Test
    fun quickPinchInFitsCanvas() {
        val g = GestureClassifier(GestureConfig())
        val out = g.feed(
            PointerEvent.Down(p(1, PointerKind.Finger, 0f, 100f, 0)),
            PointerEvent.Down(p(2, PointerKind.Finger, 400f, 100f, 5)),
            PointerEvent.Move(listOf(p(1, PointerKind.Finger, 150f, 100f, 120), p(2, PointerKind.Finger, 250f, 100f, 120))),
            PointerEvent.Up(p(1, PointerKind.Finger, 150f, 100f, 200)),
            PointerEvent.Up(p(2, PointerKind.Finger, 250f, 100f, 210)),
        )
        assertEquals(GestureAction.FitCanvas, out.last())
    }

    @Test
    fun mousePressureIsFixed() {
        val g = GestureClassifier(GestureConfig())
        val out = g.onEvent(PointerEvent.Down(p(1, PointerKind.Mouse, 10f, 10f, 0)))
        // The engine applies its fixed pressure to Mouse strokes.
        assertEquals(listOf<GestureAction>(GestureAction.StrokeBegin(1, ToolKind.Mouse)), out)
    }

    @Test
    fun eraserEndStartsEraserStroke() {
        val g = GestureClassifier(GestureConfig())
        val out = g.onEvent(PointerEvent.Down(p(1, PointerKind.Eraser, 10f, 10f, 0)))
        assertEquals(listOf<GestureAction>(GestureAction.StrokeBegin(1, ToolKind.StylusEraser)), out)
    }

    @Test
    fun tapUndoCanBeDisabled() {
        val g = GestureClassifier(GestureConfig(tapUndo = false))
        val out = g.feed(
            PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)),
            PointerEvent.Down(p(2, PointerKind.Finger, 200f, 100f, 20)),
            PointerEvent.Up(p(1, PointerKind.Finger, 100f, 100f, 120)),
            PointerEvent.Up(p(2, PointerKind.Finger, 200f, 100f, 130)),
        )
        assertTrue(out.none { it == GestureAction.Undo })
    }

    @Test
    fun fingerLongPressEmitsLongPress() {
        var now = 0L
        val g = GestureClassifier(GestureConfig(), clockNs = { now })
        assertEquals(emptyList(), g.feed(PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0))))
        now = 400 * MS
        g.feed(PointerEvent.Move(listOf(p(1, PointerKind.Finger, 104f, 102f, 400))))
        assertEquals(emptyList(), g.poll())
        now = 520 * MS
        assertEquals(listOf<GestureAction>(GestureAction.LongPress(104f, 102f)), g.poll())
        assertEquals(emptyList(), g.poll(), "fires once")
        assertEquals(listOf<GestureAction>(GestureAction.LongPressMove(150f, 120f)),
            g.feed(PointerEvent.Move(listOf(p(1, PointerKind.Finger, 150f, 120f, 600)))))
        assertEquals(listOf<GestureAction>(GestureAction.LongPressEnd(150f, 120f)),
            g.feed(PointerEvent.Up(p(1, PointerKind.Finger, 150f, 120f, 700))))
    }

    @Test
    fun movingFingerCancelsLongPress() {
        var now = 0L
        val g = GestureClassifier(GestureConfig(), clockNs = { now })
        g.feed(PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)))
        now = 100 * MS
        val pan = g.feed(PointerEvent.Move(listOf(p(1, PointerKind.Finger, 160f, 100f, 100))))
        assertTrue(pan.any { it is GestureAction.Navigate })
        now = 800 * MS
        assertEquals(emptyList(), g.poll())
    }

    @Test
    fun noLongPressWithTwoFingersOrFingerDrawing() {
        var now = 0L
        val g = GestureClassifier(GestureConfig(), clockNs = { now })
        g.feed(PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)), PointerEvent.Down(p(2, PointerKind.Finger, 300f, 100f, 10)))
        now = 900 * MS
        assertEquals(emptyList(), g.poll())
        val d = GestureClassifier(GestureConfig(fingerDrawing = true), clockNs = { now })
        d.feed(PointerEvent.Down(p(1, PointerKind.Finger, 100f, 100f, 0)))
        now = 2000 * MS
        assertEquals(emptyList(), d.poll())
    }
}
