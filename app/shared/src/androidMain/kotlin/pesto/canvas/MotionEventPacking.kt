package pesto.canvas

import android.view.MotionEvent
import pesto.input.Pointer
import pesto.input.PointerEvent
import pesto.input.PointerKind

fun kindOf(toolType: Int): PointerKind = when (toolType) {
    MotionEvent.TOOL_TYPE_STYLUS -> PointerKind.Stylus
    MotionEvent.TOOL_TYPE_ERASER -> PointerKind.Eraser
    MotionEvent.TOOL_TYPE_MOUSE -> PointerKind.Mouse
    else -> PointerKind.Finger
}

/** Every sample of pointer [index] in [ev]: all batched history first, then the current one. */
fun samplesOf(ev: MotionEvent, index: Int): List<RawSample> {
    val out = ArrayList<RawSample>(ev.historySize + 1)
    for (h in 0 until ev.historySize) {
        out += RawSample(
            ev.getHistoricalX(index, h), ev.getHistoricalY(index, h), ev.getHistoricalPressure(index, h),
            ev.getHistoricalAxisValue(MotionEvent.AXIS_TILT, index, h),
            ev.getHistoricalAxisValue(MotionEvent.AXIS_ORIENTATION, index, h),
            ev.getHistoricalEventTimeNanos(h),
        )
    }
    out += RawSample(
        ev.getX(index), ev.getY(index), ev.getPressure(index),
        ev.getAxisValue(MotionEvent.AXIS_TILT, index), ev.getAxisValue(MotionEvent.AXIS_ORIENTATION, index),
        ev.eventTimeNanos,
    )
    return out
}

private fun pointerAt(ev: MotionEvent, index: Int) = Pointer(
    ev.getPointerId(index).toLong(), kindOf(ev.getToolType(index)), ev.getX(index), ev.getY(index),
    ev.getPressure(index), ev.getAxisValue(MotionEvent.AXIS_TILT, index), ev.getAxisValue(MotionEvent.AXIS_ORIENTATION, index),
    ev.eventTimeNanos,
)

/** Translates one MotionEvent into a pointer event plus every sample per pointer id. */
fun translate(ev: MotionEvent): Pair<PointerEvent, Map<Long, List<RawSample>>>? {
    val i = ev.actionIndex
    return when (ev.actionMasked) {
        MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN ->
            PointerEvent.Down(pointerAt(ev, i)) to mapOf(ev.getPointerId(i).toLong() to samplesOf(ev, i))
        MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP ->
            PointerEvent.Up(pointerAt(ev, i)) to mapOf(ev.getPointerId(i).toLong() to samplesOf(ev, i))
        MotionEvent.ACTION_MOVE -> {
            val pointers = (0 until ev.pointerCount).map { pointerAt(ev, it) }
            PointerEvent.Move(pointers) to (0 until ev.pointerCount).associate { ev.getPointerId(it).toLong() to samplesOf(ev, it) }
        }
        MotionEvent.ACTION_CANCEL -> PointerEvent.Cancel to emptyMap()
        MotionEvent.ACTION_HOVER_ENTER, MotionEvent.ACTION_HOVER_MOVE -> PointerEvent.HoverMove(pointerAt(ev, 0)) to emptyMap()
        MotionEvent.ACTION_HOVER_EXIT -> PointerEvent.HoverExit(pointerAt(ev, 0)) to emptyMap()
        else -> null
    }
}
