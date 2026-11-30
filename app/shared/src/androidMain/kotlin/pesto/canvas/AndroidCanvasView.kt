package pesto.canvas

import android.annotation.SuppressLint
import android.content.Context
import android.view.Choreographer
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import androidx.input.motionprediction.MotionEventPredictor
import pesto.engine.NativeEngine

/**
 * The canvas surface. The engine renders straight into this SurfaceView; Compose UI draws over it.
 * Stylus events are dispatched unbuffered (every sample as it arrives, not once per frame) and a
 * motion predictor supplies the predicted tail drawn ahead of the pen.
 */
@SuppressLint("ViewConstructor")
class PestoSurfaceView(
    context: Context,
    private val engine: NativeEngine,
    private val controller: CanvasController,
) : SurfaceView(context), SurfaceHolder.Callback, Choreographer.FrameCallback {
    private val predictor = MotionEventPredictor.newInstance(this)
    private var hasSurface = false
    private var framePending = false

    init {
        holder.addCallback(this)
        controller.onNeedsFrame = ::scheduleFrame
    }

    override fun surfaceCreated(holder: SurfaceHolder) {}

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        if (hasSurface) {
            engine.resize(width, height)
        } else {
            engine.attachAndroidSurface(holder.surface, width, height)
            hasSurface = true
        }
        controller.setViewport(width, height)
        scheduleFrame()
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        hasSurface = false
        // Finishes any stroke and blocks until the engine no longer uses the surface.
        engine.detachSurface()
    }

    private fun scheduleFrame() {
        if (!framePending && hasSurface) {
            framePending = true
            Choreographer.getInstance().postFrameCallback(this)
        }
    }

    override fun doFrame(frameTimeNanos: Long) {
        framePending = false
        if (!hasSurface) return
        engine.requestFrame(frameTimeNanos)
        // Keep frames coming while a stroke is in progress (prediction moves every frame) and while
        // Motion plays.
        if (controller.isStroking || controller.animating) scheduleFrame()
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(ev: MotionEvent): Boolean {
        if (ev.actionMasked == MotionEvent.ACTION_DOWN && kindOf(ev.getToolType(0)) != pesto.input.PointerKind.Finger) {
            requestUnbufferedDispatch(ev)
        }
        predictor.record(ev)
        val (event, samples) = translate(ev) ?: return true
        val predicted = if (ev.actionMasked == MotionEvent.ACTION_MOVE) {
            predictor.predict()?.let { p ->
                try {
                    (0 until p.pointerCount).associate { p.getPointerId(it).toLong() to samplesOf(p, it) }
                } finally {
                    p.recycle()
                }
            } ?: emptyMap()
        } else {
            emptyMap()
        }
        controller.handle(event, samples, predicted)
        return true
    }

    override fun onHoverEvent(ev: MotionEvent): Boolean {
        val (event, samples) = translate(ev) ?: return false
        controller.handle(event, samples)
        return true
    }
}

@Composable
fun AndroidCanvasHost(engine: NativeEngine, controller: CanvasController, modifier: Modifier = Modifier) {
    AndroidView(factory = { ctx -> PestoSurfaceView(ctx, engine, controller) }, modifier = modifier)
}
