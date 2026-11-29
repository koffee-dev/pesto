package pesto.input

import pesto.engine.ToolKind
import kotlin.math.atan2
import kotlin.math.hypot

enum class PointerKind { Stylus, Eraser, Finger, Mouse }

/** One pointer position in screen px. */
data class Pointer(
    val id: Long,
    val kind: PointerKind,
    val x: Float,
    val y: Float,
    val pressure: Float,
    val tilt: Float,
    val orientation: Float,
    val timeNs: Long,
)

sealed interface PointerEvent {
    data class Down(val p: Pointer) : PointerEvent
    /** Current positions of the pointers that moved (one event may carry several). */
    data class Move(val pointers: List<Pointer>) : PointerEvent
    data class Up(val p: Pointer) : PointerEvent
    /** The platform cancelled all pointers (e.g. a system gesture took over). */
    data object Cancel : PointerEvent
    data class HoverMove(val p: Pointer) : PointerEvent
    data class HoverExit(val p: Pointer) : PointerEvent
}

sealed interface GestureAction {
    /** The host starts sending this pointer's samples as a stroke. */
    data class StrokeBegin(val pointerId: Long, val tool: ToolKind) : GestureAction
    data class StrokeMove(val pointerId: Long) : GestureAction
    data class StrokeEnd(val pointerId: Long) : GestureAction
    data class StrokeCancel(val pointerId: Long) : GestureAction
    /** Pan by (panDx, panDy), then scale and rotate (radians) about the pivot, all in screen px. */
    data class Navigate(val panDx: Float, val panDy: Float, val scale: Float, val rotation: Float, val pivotX: Float, val pivotY: Float) : GestureAction
    data object NavigateEnd : GestureAction
    data object Undo : GestureAction
    data object Redo : GestureAction
    data object FitCanvas : GestureAction
    /** A still finger held for [GestureConfig.longPressMs]: the eyedropper starts at (x, y), screen px. */
    data class LongPress(val x: Float, val y: Float) : GestureAction
    data class LongPressMove(val x: Float, val y: Float) : GestureAction
    data class LongPressEnd(val x: Float, val y: Float) : GestureAction
}

data class GestureConfig(
    /** Fresco's "draw with finger" (off by default). */
    val fingerDrawing: Boolean = false,
    /** Two-finger tap = undo, three-finger tap = redo. */
    val tapUndo: Boolean = true,
    val tapMaxMs: Long = 250,
    val tapSlopPx: Float = 20f,
    /** A second finger this soon after a finger stroke started means the stroke was a palm. */
    val palmCancelMs: Long = 100,
    /** A pinch-in to below this scale within [quickPinchMs] fits the canvas to the screen. */
    val quickPinchScale: Float = 0.6f,
    val quickPinchMs: Long = 300,
    /** Fresco's long-press eyedropper (Settings > Touch); fires after [longPressMs] within [longPressSlopPx]. */
    val longPressEyedropper: Boolean = true,
    val longPressMs: Long = 500,
    val longPressSlopPx: Float = 15f,
)

private const val NS_PER_MS = 1_000_000L

/**
 * Routes pen and touch input: the pen always draws; fingers navigate (and draw only when finger
 * drawing is on); touches are ignored while the pen is drawing or hovering (palm rejection).
 */
class GestureClassifier(var config: GestureConfig, private val clockNs: () -> Long = ::monotonicNs) {
    private var penStroke: Long? = null
    private var penNear = false
    private val fingers = LinkedHashMap<Long, Pointer>()
    private val fingerStart = HashMap<Long, Pointer>()
    private val blocked = HashSet<Long>()
    private var fingerStroke: Long? = null
    private var fingerStrokeStartNs = 0L
    private var gestureStartNs = 0L
    private var maxFingers = 0
    private var moved = false
    private var navigating = false
    private var cumulativeScale = 1f
    private var baseCentroid = 0f to 0f
    private var baseDistance = 0f
    private var baseAngle = 0f
    private var longPressArmed = false
    private var longPressDownNs = 0L
    private var longPressing = false
    private var lastFinger: Pointer? = null

    /**
     * Time-based gestures (the long press) need no input to fire: call every frame with the same
     * clock passed to the constructor.
     */
    fun poll(): List<GestureAction> {
        val f = lastFinger
        if (!longPressArmed || longPressing || f == null) return emptyList()
        if (clockNs() - longPressDownNs < config.longPressMs * NS_PER_MS) return emptyList()
        longPressArmed = false
        longPressing = true
        return listOf(GestureAction.LongPress(f.x, f.y))
    }

    fun onEvent(e: PointerEvent): List<GestureAction> = when (e) {
        is PointerEvent.Down -> down(e.p)
        is PointerEvent.Move -> move(e.pointers)
        is PointerEvent.Up -> up(e.p)
        PointerEvent.Cancel -> cancelAll()
        is PointerEvent.HoverMove -> { if (e.p.kind != PointerKind.Finger) penNear = true; emptyList() }
        is PointerEvent.HoverExit -> { penNear = false; emptyList() }
    }

    private fun tool(kind: PointerKind) = when (kind) {
        PointerKind.Stylus -> ToolKind.Stylus
        PointerKind.Eraser -> ToolKind.StylusEraser
        PointerKind.Finger -> ToolKind.Finger
        PointerKind.Mouse -> ToolKind.Mouse
    }

    private fun down(p: Pointer): List<GestureAction> {
        val out = mutableListOf<GestureAction>()
        if (p.kind != PointerKind.Finger) {
            if (penStroke != null) return out
            fingerStroke?.let { out += GestureAction.StrokeCancel(it); fingerStroke = null }
            if (navigating) { out += GestureAction.NavigateEnd; navigating = false }
            endLongPress(out)
            // Fingers already down stay ignored until lifted.
            blocked += fingers.keys
            fingers.clear()
            penStroke = p.id
            out += GestureAction.StrokeBegin(p.id, tool(p.kind))
            return out
        }
        if (penStroke != null || penNear) {
            blocked += p.id
            return out
        }
        fingers[p.id] = p
        fingerStart[p.id] = p
        if (fingers.size == 1) {
            gestureStartNs = p.timeNs
            maxFingers = 1
            moved = false
            navigating = false
            cumulativeScale = 1f
            lastFinger = p
            longPressArmed = config.longPressEyedropper && !config.fingerDrawing
            longPressDownNs = clockNs()
            if (config.fingerDrawing) {
                fingerStroke = p.id
                fingerStrokeStartNs = p.timeNs
                out += GestureAction.StrokeBegin(p.id, ToolKind.Finger)
            }
        } else {
            longPressArmed = false
            maxFingers = maxOf(maxFingers, fingers.size)
            fingerStroke?.let { id ->
                if (p.timeNs - fingerStrokeStartNs <= config.palmCancelMs * NS_PER_MS) {
                    out += GestureAction.StrokeCancel(id)
                    fingerStroke = null
                } else {
                    // An established finger stroke keeps going; the new touch is a resting palm.
                    fingers.remove(p.id)
                    blocked += p.id
                    return out
                }
            }
        }
        resetBaseline()
        return out
    }

    private fun move(ps: List<Pointer>): List<GestureAction> {
        val out = mutableListOf<GestureAction>()
        var fingerMoved = false
        for (p in ps) {
            when {
                p.id == penStroke -> if (out.none { it == GestureAction.StrokeMove(p.id) }) out += GestureAction.StrokeMove(p.id)
                p.id in fingers -> {
                    fingers[p.id] = p
                    lastFinger = p
                    if (longPressing) {
                        out += GestureAction.LongPressMove(p.x, p.y)
                        continue
                    }
                    fingerMoved = true
                    val s = fingerStart.getValue(p.id)
                    val d = hypot(p.x - s.x, p.y - s.y)
                    if (d > config.longPressSlopPx) longPressArmed = false
                    if (d > config.tapSlopPx) moved = true
                }
            }
        }
        if (!fingerMoved) return out
        val stroke = fingerStroke
        if (stroke != null) {
            out += GestureAction.StrokeMove(stroke)
            return out
        }
        if (fingers.size >= 2 || moved) {
            navigate()?.let { out += it }
        }
        return out
    }

    private fun up(p: Pointer): List<GestureAction> {
        val out = mutableListOf<GestureAction>()
        if (p.id == penStroke) {
            penStroke = null
            out += GestureAction.StrokeEnd(p.id)
            return out
        }
        if (blocked.remove(p.id) || fingers.remove(p.id) == null) return out
        fingerStart.remove(p.id)
        longPressArmed = false
        if (longPressing) {
            longPressing = false
            out += GestureAction.LongPressEnd(p.x, p.y)
            return out
        }
        if (p.id == fingerStroke) {
            fingerStroke = null
            out += GestureAction.StrokeEnd(p.id)
        }
        if (fingers.isNotEmpty()) {
            resetBaseline()
            return out
        }
        val durationNs = p.timeNs - gestureStartNs
        if (!moved && !navigating && config.tapUndo && durationNs <= config.tapMaxMs * NS_PER_MS) {
            when (maxFingers) {
                2 -> out += GestureAction.Undo
                3 -> out += GestureAction.Redo
            }
        }
        if (navigating) {
            out += GestureAction.NavigateEnd
            if (durationNs <= config.quickPinchMs * NS_PER_MS && cumulativeScale < config.quickPinchScale) {
                out += GestureAction.FitCanvas
            }
        }
        navigating = false
        return out
    }

    private fun cancelAll(): List<GestureAction> {
        val out = mutableListOf<GestureAction>()
        penStroke?.let { out += GestureAction.StrokeCancel(it) }
        fingerStroke?.let { out += GestureAction.StrokeCancel(it) }
        if (navigating) out += GestureAction.NavigateEnd
        endLongPress(out)
        penStroke = null
        fingerStroke = null
        navigating = false
        fingers.clear()
        fingerStart.clear()
        blocked.clear()
        return out
    }

    private fun endLongPress(out: MutableList<GestureAction>) {
        longPressArmed = false
        if (longPressing) {
            longPressing = false
            lastFinger?.let { out += GestureAction.LongPressEnd(it.x, it.y) }
        }
    }

    private fun centroid(): Pair<Float, Float> {
        val n = fingers.size.toFloat()
        return fingers.values.sumOf { it.x.toDouble() }.toFloat() / n to fingers.values.sumOf { it.y.toDouble() }.toFloat() / n
    }

    private fun resetBaseline() {
        baseCentroid = centroid()
        val (a, b) = firstTwo() ?: return
        baseDistance = hypot(b.x - a.x, b.y - a.y)
        baseAngle = atan2(b.y - a.y, b.x - a.x)
    }

    private fun firstTwo(): Pair<Pointer, Pointer>? {
        if (fingers.size < 2) return null
        val it = fingers.values.iterator()
        return it.next() to it.next()
    }

    private fun navigate(): GestureAction.Navigate? {
        val c = centroid()
        var scale = 1f
        var rotation = 0f
        firstTwo()?.let { (a, b) ->
            val d = hypot(b.x - a.x, b.y - a.y)
            val ang = atan2(b.y - a.y, b.x - a.x)
            if (baseDistance > 0f) scale = d / baseDistance
            rotation = ang - baseAngle
            baseDistance = d
            baseAngle = ang
        }
        val nav = GestureAction.Navigate(c.first - baseCentroid.first, c.second - baseCentroid.second, scale, rotation, c.first, c.second)
        baseCentroid = c
        cumulativeScale *= scale
        navigating = true
        return nav
    }
}

private val clockStart = kotlin.time.TimeSource.Monotonic.markNow()

/** Monotonic nanoseconds (for time-based gestures). */
fun monotonicNs(): Long = clockStart.elapsedNow().inWholeNanoseconds
