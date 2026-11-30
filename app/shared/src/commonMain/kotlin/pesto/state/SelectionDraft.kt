package pesto.state

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/** Fresco's selection shapes (Paint selection comes later). The magic wand selects on a tap. */
enum class SelectionKind(val label: String) { Lasso("Lasso"), Rectangle("Rectangle"), Ellipse("Ellipse"), Polygon("Polygon"), MagicWand("Magic wand") }

/** How the next shape combines with the selection (engine names). */
enum class SelectionCombine(val engine: String) { Replace("Replace"), Add("Add"), Subtract("Subtract") }

/**
 * A selection shape being drawn, in canvas px. Lasso collects the pen path; Rectangle and Ellipse
 * span from the first point to the current one; Polygon adds a corner per tap and closes when a tap
 * lands on the first corner.
 */
class SelectionDraft(val kind: SelectionKind) {
    private val pts = mutableListOf<Pair<Float, Float>>()
    /** Polygon: where the pen is now (the edge being placed). */
    var hover: Pair<Float, Float>? = null
        private set

    val points: List<Pair<Float, Float>> get() = pts

    fun start(x: Float, y: Float) {
        when (kind) {
            SelectionKind.Polygon -> hover = x to y
            else -> {
                pts.clear()
                pts += x to y
            }
        }
    }

    fun move(x: Float, y: Float) {
        when (kind) {
            SelectionKind.Lasso, SelectionKind.MagicWand -> {
                val (lx, ly) = pts.last()
                if (hypot(x - lx, y - ly) >= 1f) pts += x to y
            }
            SelectionKind.Rectangle, SelectionKind.Ellipse -> {
                if (pts.size == 1) pts += x to y else pts[1] = x to y
            }
            SelectionKind.Polygon -> hover = x to y
        }
    }

    /**
     * Pen up. Returns the finished polygon when the shape is complete (null while a polygon is
     * still being placed, or when the shape is too small to select anything). `closeRadius` is in
     * canvas px.
     */
    fun end(x: Float, y: Float, closeRadius: Float): List<Pair<Float, Float>>? {
        when (kind) {
            SelectionKind.Polygon -> {
                hover = null
                val first = pts.firstOrNull()
                if (first != null && pts.size >= 3 && hypot(x - first.first, y - first.second) <= closeRadius) return pts.toList()
                pts += x to y
                return null
            }
            else -> move(x, y)
        }
        return polygon()
    }

    /** The shape as a polygon (null when it would select nothing). */
    fun polygon(): List<Pair<Float, Float>>? = when (kind) {
        SelectionKind.Lasso, SelectionKind.MagicWand -> pts.takeIf { it.size >= 3 }?.toList()
        SelectionKind.Polygon -> pts.takeIf { it.size >= 3 }?.toList()
        SelectionKind.Rectangle -> corners()?.let { (a, b) -> listOf(a.first to a.second, b.first to a.second, b.first to b.second, a.first to b.second) }
        SelectionKind.Ellipse -> corners()?.let { (a, b) ->
            val cx = (a.first + b.first) / 2
            val cy = (a.second + b.second) / 2
            val rx = (b.first - a.first) / 2
            val ry = (b.second - a.second) / 2
            (0 until ELLIPSE_POINTS).map { i ->
                val t = 2 * PI * i / ELLIPSE_POINTS
                (cx + rx * cos(t)).toFloat() to (cy + ry * sin(t)).toFloat()
            }
        }
    }

    /** The outline to preview while drawing (open for the lasso and an unfinished polygon). */
    fun preview(): List<Pair<Float, Float>> = when (kind) {
        SelectionKind.Lasso, SelectionKind.MagicWand -> pts
        SelectionKind.Polygon -> pts + listOfNotNull(hover)
        else -> polygon().orEmpty()
    }

    private fun corners(): Pair<Pair<Float, Float>, Pair<Float, Float>>? {
        if (pts.size < 2) return null
        val (x0, y0) = pts[0]
        val (x1, y1) = pts[1]
        val a = minOf(x0, x1) to minOf(y0, y1)
        val b = maxOf(x0, x1) to maxOf(y0, y1)
        if (b.first - a.first < 1f || b.second - a.second < 1f) return null
        return a to b
    }

    companion object {
        const val ELLIPSE_POINTS = 96
    }
}
