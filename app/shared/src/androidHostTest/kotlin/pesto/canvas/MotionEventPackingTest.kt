package pesto.canvas

import android.view.MotionEvent
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import pesto.input.PointerEvent
import pesto.input.PointerKind
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class MotionEventPackingTest {
    private fun props(tool: Int) = arrayOf(MotionEvent.PointerProperties().apply { id = 7; toolType = tool })
    private fun coords(x: Float, p: Float) = arrayOf(MotionEvent.PointerCoords().apply { this.x = x; y = 10f; pressure = p })

    private fun moveWithHistory(tool: Int): MotionEvent {
        val ev = MotionEvent.obtain(0, 0, MotionEvent.ACTION_MOVE, 1, props(tool), coords(0f, 0.1f), 0, 0, 1f, 1f, 0, 0, 0, 0)
        for (i in 1..5) ev.addBatch(i * 4L, coords(i * 2f, 0.1f * (i + 1)), 0)
        return ev
    }

    @Test
    fun packsAllHistoricalSamples() {
        val ev = moveWithHistory(MotionEvent.TOOL_TYPE_STYLUS)
        val (event, samples) = translate(ev)!!
        assertTrue(event is PointerEvent.Move)
        val s = samples.getValue(7L)
        assertEquals(6, s.size)
        assertEquals(listOf(0f, 2f, 4f, 6f, 8f, 10f), s.map { it.x })
        assertTrue(s.zipWithNext().all { (a, b) -> b.timeNs >= a.timeNs }, "timestamps must ascend")
        assertEquals(0.6f, s.last().pressure, 1e-5f)
    }

    @Test
    fun eraserToolTypeMapsToEraser() {
        val ev = MotionEvent.obtain(0, 0, MotionEvent.ACTION_DOWN, 1, props(MotionEvent.TOOL_TYPE_ERASER), coords(5f, 0.5f), 0, 0, 1f, 1f, 0, 0, 0, 0)
        val (event, _) = translate(ev)!!
        assertEquals(PointerKind.Eraser, (event as PointerEvent.Down).p.kind)
    }

    @Test
    fun fingerToolTypeMapsToFinger() {
        assertEquals(PointerKind.Finger, kindOf(MotionEvent.TOOL_TYPE_FINGER))
        assertEquals(PointerKind.Stylus, kindOf(MotionEvent.TOOL_TYPE_STYLUS))
        assertEquals(PointerKind.Mouse, kindOf(MotionEvent.TOOL_TYPE_MOUSE))
    }
}
