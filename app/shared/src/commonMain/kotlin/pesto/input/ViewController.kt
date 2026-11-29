package pesto.input

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin

const val MIN_ZOOM = 0.01f
const val MAX_ZOOM = 64f
/** Fraction of the viewport a fitted canvas fills (same as the engine). */
const val FIT_MARGIN = 0.92f

/** Canvas -> screen: screen = pan + R(rotation) * zoom * F(flipX) * canvas. Mirrors the engine's ViewTransform. */
data class ViewTransform(
    val panX: Float = 0f,
    val panY: Float = 0f,
    val zoom: Float = 1f,
    val rotation: Float = 0f,
    val flipX: Boolean = false,
) {
    private fun linear(x: Float, y: Float): Pair<Float, Float> {
        val fx = if (flipX) -x else x
        val c = cos(rotation)
        val s = sin(rotation)
        return (fx * c - y * s) * zoom to (fx * s + y * c) * zoom
    }

    fun canvasToScreen(x: Float, y: Float): Pair<Float, Float> {
        val (lx, ly) = linear(x, y)
        return panX + lx to panY + ly
    }

    fun screenToCanvas(x: Float, y: Float): Pair<Float, Float> {
        val dx = x - panX
        val dy = y - panY
        val c = cos(-rotation)
        val s = sin(-rotation)
        val rx = (dx * c - dy * s) / zoom
        val ry = (dx * s + dy * c) / zoom
        return (if (flipX) -rx else rx) to ry
    }
}

private fun wrapAngle(a: Float): Float {
    var r = a % (2 * PI).toFloat()
    if (r > PI) r -= (2 * PI).toFloat()
    if (r < -PI) r += (2 * PI).toFloat()
    return r
}

/**
 * Applies navigation gestures to the view, with rotation snapping: while the accumulated rotation is
 * within [snapAngleDeg] of upright the canvas stays exactly upright.
 */
class ViewController(var snapAngleDeg: Float) {
    var view = ViewTransform()
        private set
    private var rawRotation = 0f
    private var upright = true

    /** Called when a rotation gesture snaps the canvas back to upright (for a haptic tick). */
    var onSnap: () -> Unit = {}

    private fun snapped(raw: Float): Float {
        val w = wrapAngle(raw)
        return if (abs(w) < snapAngleDeg * PI.toFloat() / 180f) 0f else raw
    }

    fun fit(canvasW: Float, canvasH: Float, viewportW: Float, viewportH: Float) {
        val zoom = (min(viewportW / canvasW, viewportH / canvasH) * FIT_MARGIN).coerceIn(MIN_ZOOM, MAX_ZOOM)
        view = ViewTransform(viewportW / 2 - canvasW / 2 * zoom, viewportH / 2 - canvasH / 2 * zoom, zoom, 0f, false)
        rawRotation = 0f
        upright = true
    }

    /** Keeps the canvas point under (px, py) there while changing zoom/rotation/flip. */
    private fun withAnchor(px: Float, py: Float, change: (ViewTransform) -> ViewTransform) {
        val (cx, cy) = view.screenToCanvas(px, py)
        val next = change(view)
        val (sx, sy) = next.canvasToScreen(cx, cy)
        view = next.copy(panX = next.panX + px - sx, panY = next.panY + py - sy)
    }

    fun navigate(n: GestureAction.Navigate) {
        view = view.copy(panX = view.panX + n.panDx, panY = view.panY + n.panDy)
        rawRotation += n.rotation
        val rotation = snapped(rawRotation)
        val nowUpright = rotation == 0f
        if (nowUpright && !upright) onSnap()
        upright = nowUpright
        withAnchor(n.pivotX, n.pivotY) { it.copy(zoom = (it.zoom * n.scale).coerceIn(MIN_ZOOM, MAX_ZOOM), rotation = rotation) }
    }

    fun flipHorizontal(pivotX: Float, pivotY: Float) = withAnchor(pivotX, pivotY) { it.copy(flipX = !it.flipX) }

    fun resetRotation(pivotX: Float, pivotY: Float) {
        rawRotation = 0f
        upright = true
        withAnchor(pivotX, pivotY) { it.copy(rotation = 0f) }
    }
}
