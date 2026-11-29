package pesto.canvas

import pesto.engine.Commands
import pesto.engine.EngineApi
import pesto.engine.SAMPLE_STRIDE
import pesto.engine.StrokePhase
import pesto.engine.ToolKind
import pesto.input.GestureAction
import pesto.input.GestureClassifier
import pesto.input.GestureConfig
import pesto.input.PointerEvent
import pesto.input.ViewController
import pesto.input.ViewTransform

/** One raw pointer sample in screen px (platform hosts fill these from their native events). */
data class RawSample(
    val x: Float,
    val y: Float,
    val pressure: Float,
    val tilt: Float,
    val orientation: Float,
    val timeNs: Long,
)

/**
 * Platform-neutral canvas input: routes pointer events through the gesture classifier, sends stroke
 * samples (converted to canvas px) to the engine, and keeps the engine's view in sync with
 * navigation gestures. Platform hosts only translate native events and draw frames.
 */
class CanvasController(
    private val engine: EngineApi,
    gestures: GestureConfig,
    snapAngleDeg: Float,
) {
    private val classifier = GestureClassifier(gestures)
    private val viewController = ViewController(snapAngleDeg)
    private val strokeTools = HashMap<Long, ToolKind>()
    private var canvasW = 1
    private var canvasH = 1
    private var viewportW = 1
    private var viewportH = 1
    private var userMoved = false
    private var buf = FloatArray(64 * SAMPLE_STRIDE)
    private var times = LongArray(64)
    private var pbuf = FloatArray(8 * SAMPLE_STRIDE)
    private var ptimes = LongArray(8)

    /** Called before the first sample of each stroke reaches the engine, and after its last. */
    var onStrokeStart: () -> Unit = {}
    var onStrokeEnd: () -> Unit = {}

    /** Called after every view change (pan, zoom, rotation, flip, fit). */
    var onViewChanged: (ViewTransform) -> Unit = {}

    /** Pen/mouse hover position in canvas-host px, or null when the pointer leaves. */
    var onHover: (Float?, Float?) -> Unit = { _, _ -> }

    /** Rotation snapped back to upright. */
    var onRotationSnap: () -> Unit
        get() = viewController.onSnap
        set(v) { viewController.onSnap = v }

    /** Called whenever something changed that needs a new frame. */
    var onNeedsFrame: () -> Unit = {}

    val view: ViewTransform get() = viewController.view

    var gestureConfig: GestureConfig
        get() = classifier.config
        set(v) { classifier.config = v }

    var snapAngleDeg: Float
        get() = viewController.snapAngleDeg
        set(v) { viewController.snapAngleDeg = v }

    val isStroking: Boolean get() = strokeTools.isNotEmpty()

    fun setDocumentSize(w: Int, h: Int) {
        canvasW = w.coerceAtLeast(1)
        canvasH = h.coerceAtLeast(1)
        userMoved = false
        fit()
    }

    fun setViewport(w: Int, h: Int) {
        viewportW = w.coerceAtLeast(1)
        viewportH = h.coerceAtLeast(1)
        if (!userMoved) fit() else pushView()
    }

    fun fit() {
        viewController.fit(canvasW.toFloat(), canvasH.toFloat(), viewportW.toFloat(), viewportH.toFloat())
        pushView()
    }

    fun flipHorizontal() {
        viewController.flipHorizontal(viewportW / 2f, viewportH / 2f)
        userMoved = true
        pushView()
    }

    fun resetRotation() {
        viewController.resetRotation(viewportW / 2f, viewportH / 2f)
        pushView()
    }

    /** Zooms about the centre of the viewport (keyboard zoom). */
    fun zoomBy(factor: Float) = navigate(GestureAction.Navigate(0f, 0f, factor, 0f, viewportW / 2f, viewportH / 2f))

    /** Applies a navigation step from a source other than touch (keyboard, mouse wheel). */
    fun navigate(n: GestureAction.Navigate) {
        viewController.navigate(n)
        userMoved = true
        pushView()
    }

    private fun pushView() {
        val v = viewController.view
        engine.command(Commands.view(v.panX, v.panY, v.zoom, v.rotation, v.flipX))
        onViewChanged(v)
        onNeedsFrame()
    }

    /**
     * Handles one pointer event. [samples] holds every sample (including batched history) per
     * pointer id for this event, in screen px; [predicted] holds predicted samples for the pen.
     */
    fun handle(event: PointerEvent, samples: Map<Long, List<RawSample>>, predicted: Map<Long, List<RawSample>> = emptyMap()) {
        when (event) {
            is PointerEvent.HoverMove -> onHover(event.p.x, event.p.y)
            is PointerEvent.HoverExit -> onHover(null, null)
            is PointerEvent.Down -> onHover(null, null)
            else -> {}
        }
        for (action in classifier.onEvent(event)) {
            when (action) {
                is GestureAction.StrokeBegin -> {
                    strokeTools[action.pointerId] = action.tool
                    onStrokeStart()
                    send(StrokePhase.Down, action.pointerId, samples, emptyMap())
                }
                is GestureAction.StrokeMove -> send(StrokePhase.Move, action.pointerId, samples, predicted)
                is GestureAction.StrokeEnd -> {
                    send(StrokePhase.Up, action.pointerId, samples, emptyMap())
                    strokeTools.remove(action.pointerId)
                    onStrokeEnd()
                }
                is GestureAction.StrokeCancel -> {
                    send(StrokePhase.Cancel, action.pointerId, emptyMap(), emptyMap())
                    strokeTools.remove(action.pointerId)
                    onStrokeEnd()
                }
                is GestureAction.Navigate -> navigate(action)
                GestureAction.NavigateEnd -> {}
                GestureAction.Undo -> engine.command(Commands.undo())
                GestureAction.Redo -> engine.command(Commands.redo())
                GestureAction.FitCanvas -> {
                    userMoved = false
                    fit()
                }
            }
        }
        onNeedsFrame()
    }

    private fun pack(list: List<RawSample>, into: FloatArray, t: LongArray): Pair<FloatArray, LongArray> {
        var f = into
        var tt = t
        if (f.size < list.size * SAMPLE_STRIDE) {
            f = FloatArray(list.size * SAMPLE_STRIDE * 2)
            tt = LongArray(list.size * 2)
        }
        val v = viewController.view
        list.forEachIndexed { i, s ->
            val (cx, cy) = v.screenToCanvas(s.x, s.y)
            val o = i * SAMPLE_STRIDE
            f[o] = cx
            f[o + 1] = cy
            f[o + 2] = s.pressure
            f[o + 3] = s.tilt
            // Orientation is screen-relative; make it canvas-relative.
            f[o + 4] = if (v.flipX) -(s.orientation - v.rotation) else s.orientation - v.rotation
            tt[i] = s.timeNs
        }
        return f to tt
    }

    private fun send(phase: StrokePhase, id: Long, samples: Map<Long, List<RawSample>>, predicted: Map<Long, List<RawSample>>) {
        val tool = strokeTools[id] ?: return
        val s = samples[id].orEmpty()
        val p = predicted[id].orEmpty()
        pack(s, buf, times).let { (f, t) -> buf = f; times = t }
        pack(p, pbuf, ptimes).let { (f, t) -> pbuf = f; ptimes = t }
        engine.stroke(phase, tool, buf, times, s.size, pbuf, ptimes, p.size)
    }
}
