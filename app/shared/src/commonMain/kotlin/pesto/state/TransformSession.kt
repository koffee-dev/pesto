package pesto.state

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.round
import kotlin.math.sin

/** 2D affine map in canvas px: x' = a·x + b·y + c, y' = d·x + e·y + f. */
data class Affine(val a: Float = 1f, val b: Float = 0f, val c: Float = 0f, val d: Float = 0f, val e: Float = 1f, val f: Float = 0f) {
    fun apply(x: Float, y: Float): Pair<Float, Float> = (a * x + b * y + c) to (d * x + e * y + f)

    /** `this` after `other` (applies `other` first). */
    operator fun times(other: Affine) = Affine(
        a * other.a + b * other.d, a * other.b + b * other.e, a * other.c + b * other.f + c,
        d * other.a + e * other.d, d * other.b + e * other.e, d * other.c + e * other.f + f,
    )

    fun inverse(): Affine {
        val det = a * e - b * d
        if (abs(det) < 1e-9f) return Affine()
        val ia = e / det
        val ib = -b / det
        val id = -d / det
        val ie = a / det
        return Affine(ia, ib, -(ia * c + ib * f), id, ie, -(id * c + ie * f))
    }

    fun toList() = listOf(a, b, c, d, e, f)

    companion object {
        fun translate(x: Float, y: Float) = Affine(c = x, f = y)
        fun scale(sx: Float, sy: Float, cx: Float, cy: Float) = translate(cx, cy) * Affine(a = sx, e = sy) * translate(-cx, -cy)
        fun rotate(rad: Float, cx: Float, cy: Float): Affine {
            val co = cos(rad)
            val si = sin(rad)
            return translate(cx, cy) * Affine(co, -si, 0f, si, co, 0f) * translate(-cx, -cy)
        }
    }
}

/** Box handles: corners scale uniformly about the opposite corner, edges stretch one axis. */
enum class TransformHandle(val u: Int, val v: Int) {
    TopLeft(0, 0), Top(1, 0), TopRight(2, 0), Right(2, 1), BottomRight(2, 2), Bottom(1, 2), BottomLeft(0, 2), Left(0, 1);

    val corner: Boolean get() = u != 1 && v != 1
}

/**
 * Fresco's Move & transform box for one layer: the content bounds the engine reported and the
 * transform built up by drags. Inside the box moves, a handle scales, outside the box rotates
 * (snapping to 45° steps near them). All coordinates are canvas px; `tolerance` is the handle hit
 * radius in canvas px (screen radius divided by the zoom).
 */
class TransformSession(val x0: Float, val y0: Float, val x1: Float, val y1: Float) {
    var matrix = Affine()
        private set

    private sealed interface Drag {
        data class Move(val start: Affine, val sx: Float, val sy: Float) : Drag
        data class Scale(val start: Affine, val handle: TransformHandle) : Drag
        data class Rotate(val start: Affine, val cx: Float, val cy: Float, val angle0: Float) : Drag
    }

    private var drag: Drag? = null

    private fun coord(i: Int, lo: Float, hi: Float) = when (i) { 0 -> lo; 1 -> (lo + hi) / 2; else -> hi }

    /** Handle position in source (untransformed) canvas px. */
    fun handleSource(h: TransformHandle): Pair<Float, Float> = coord(h.u, x0, x1) to coord(h.v, y0, y1)

    /** Handle position on the canvas, transformed. */
    fun handle(h: TransformHandle): Pair<Float, Float> = handleSource(h).let { (x, y) -> matrix.apply(x, y) }

    /** The box's four corners on the canvas (clockwise from top-left). */
    fun corners(): List<Pair<Float, Float>> =
        listOf(TransformHandle.TopLeft, TransformHandle.TopRight, TransformHandle.BottomRight, TransformHandle.BottomLeft).map(::handle)

    val center: Pair<Float, Float> get() = matrix.apply((x0 + x1) / 2, (y0 + y1) / 2)

    private fun inside(x: Float, y: Float, tolerance: Float): Boolean {
        val (sx, sy) = matrix.inverse().apply(x, y)
        // The tolerance is in canvas px; in source px it scales with the box.
        val scale = hypot(matrix.a, matrix.d).coerceAtLeast(1e-3f)
        val t = tolerance / scale
        return sx >= x0 - t && sx <= x1 + t && sy >= y0 - t && sy <= y1 + t
    }

    /** Which handle (if any) is within `tolerance` of (x, y). */
    fun hit(x: Float, y: Float, tolerance: Float): TransformHandle? {
        // On a small box the handles must not cover the middle (that is where a drag moves it).
        val c = corners()
        val shorter = minOf(hypot(c[1].first - c[0].first, c[1].second - c[0].second), hypot(c[3].first - c[0].first, c[3].second - c[0].second))
        val reach = minOf(tolerance, shorter / 4)
        return TransformHandle.entries.minByOrNull { h -> handle(h).let { (hx, hy) -> hypot(hx - x, hy - y) } }
            ?.takeIf { h -> handle(h).let { (hx, hy) -> hypot(hx - x, hy - y) } <= reach }
    }

    fun down(x: Float, y: Float, tolerance: Float) {
        val h = hit(x, y, tolerance)
        drag = when {
            h != null -> Drag.Scale(matrix, h)
            inside(x, y, tolerance) -> Drag.Move(matrix, x, y)
            else -> {
                val (cx, cy) = center
                Drag.Rotate(matrix, cx, cy, atan2(y - cy, x - cx))
            }
        }
    }

    /** Continues the drag; returns true when the matrix changed. */
    fun move(x: Float, y: Float): Boolean {
        val next = when (val g = drag ?: return false) {
            is Drag.Move -> Affine.translate(x - g.sx, y - g.sy) * g.start
            is Drag.Rotate -> {
                var angle = atan2(y - g.cy, x - g.cx) - g.angle0
                val total = currentAngle(g.start) + angle
                val step = (PI / 4).toFloat()
                val snapped = round(total / step) * step
                if (abs(total - snapped) < SNAP_RAD) angle += snapped - total
                Affine.rotate(angle, g.cx, g.cy) * g.start
            }
            is Drag.Scale -> {
                val opposite = TransformHandle.entries.first { it.u == 2 - g.handle.u && it.v == 2 - g.handle.v }
                val (ax, ay) = handleSource(opposite)
                val (hx, hy) = handleSource(g.handle)
                val (px, py) = g.start.inverse().apply(x, y)
                var sx = if (g.handle.u == 1) 1f else (px - ax) / (hx - ax).nonZero()
                var sy = if (g.handle.v == 1) 1f else (py - ay) / (hy - ay).nonZero()
                if (g.handle.corner) {
                    // Uniform: the pointer's projection on the handle's diagonal.
                    val dx = hx - ax
                    val dy = hy - ay
                    val s = ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy).nonZero()
                    sx = s
                    sy = s
                }
                g.start * Affine.scale(sx.clampScale(), sy.clampScale(), ax, ay)
            }
        }
        if (next == matrix) return false
        matrix = next
        return true
    }

    fun up() {
        drag = null
    }

    fun flip(horizontal: Boolean) {
        val cx = (x0 + x1) / 2
        val cy = (y0 + y1) / 2
        matrix = matrix * (if (horizontal) Affine.scale(-1f, 1f, cx, cy) else Affine.scale(1f, -1f, cx, cy))
    }

    fun reset() {
        matrix = Affine()
    }

    private fun currentAngle(m: Affine) = atan2(m.d, m.a)

    private fun Float.nonZero() = if (abs(this) < 1e-4f) 1e-4f else this

    /** Scales keep their sign (dragging past the anchor mirrors) but never collapse to zero. */
    private fun Float.clampScale() = if (abs(this) < MIN_SCALE) (if (this < 0) -MIN_SCALE else MIN_SCALE) else this

    companion object {
        const val MIN_SCALE = 0.02f
        /** Rotation snaps to multiples of 45° within this many radians (3°). */
        val SNAP_RAD = (3.0 * PI / 180.0).toFloat()
    }
}
