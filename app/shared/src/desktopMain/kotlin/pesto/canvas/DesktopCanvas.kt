package pesto.canvas

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asComposeImageBitmap
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.isCtrlPressed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.positionInWindow
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.ColorAlphaType
import org.jetbrains.skia.ImageInfo
import pesto.engine.NativeEngine
import pesto.engine.PEN_STRIDE
import pesto.input.GestureAction
import pesto.input.Pointer
import pesto.input.PointerEvent
import pesto.input.PointerKind
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.atan2
import kotlin.math.exp

/** Pen samples from the Windows pointer hook (screen px) and the window's on-screen origin. */
class PenSource(private val engine: NativeEngine) {
    private val floats = FloatArray(256 * PEN_STRIDE)
    private val times = LongArray(256)

    /** Top-left of the canvas in physical screen px; set by the host. */
    var canvasOriginOnScreen = Offset.Zero

    /** Pen samples since the last call, converted to canvas-host px. */
    fun drain(): List<Pair<RawSample, Int>> {
        val n = engine.readPenSamples(floats, times)
        return (0 until n).map { i ->
            val o = i * PEN_STRIDE
            RawSample(
                floats[o] - canvasOriginOnScreen.x, floats[o + 1] - canvasOriginOnScreen.y,
                floats[o + 2], floats[o + 3], floats[o + 4], times[i],
            ) to floats[o + 5].toInt()
        }
    }
}

private const val PEN_ERASER = 1
private const val WHEEL_ZOOM_PER_NOTCH = 1.1f
/** Frames to keep reading back after the last frame request (the engine renders asynchronously). */
private const val READBACK_FRAMES = 3

/**
 * Desktop canvas: the engine renders offscreen and the frame is shown as a Compose image, so Compose
 * UI can float over it. Mouse drags draw; with the pen hook installed, Windows pen data (pressure,
 * tilt, eraser end) replaces the mouse samples while the pen is in contact.
 */
@Composable
fun DesktopCanvasHost(
    engine: NativeEngine,
    controller: CanvasController,
    pen: PenSource,
    dragMode: () -> DragMode,
    windowOriginOnScreen: () -> Offset,
    modifier: Modifier = Modifier,
) {
    var image by remember { mutableStateOf<ImageBitmap?>(null) }
    var size by remember { mutableStateOf(0 to 0) }
    var dirty by remember { mutableStateOf(true) }
    val frame = remember { FrameBuffer() }
    controller.onNeedsFrame = { dirty = true }

    LaunchedEffect(size) {
        val (w, h) = size
        if (w <= 0 || h <= 0) return@LaunchedEffect
        engine.attachOffscreen(w, h)
        controller.setViewport(w, h)
        dirty = true
    }
    LaunchedEffect(Unit) {
        var readFrames = 0
        while (true) {
            withFrameNanos { }
            if (dirty || controller.isStroking || controller.animating) {
                dirty = false
                engine.requestFrame(System.nanoTime())
                readFrames = READBACK_FRAMES
            }
            if (readFrames > 0) {
                readFrames--
                val (w, h) = size
                frame.read(engine, w, h)?.let { image = it }
            }
        }
    }

    Canvas(
        modifier
            .onSizeChanged { size = it.width to it.height }
            .onGloballyPositioned { coords ->
                val origin = windowOriginOnScreen()
                val inWindow = coords.positionInWindow()
                pen.canvasOriginOnScreen = Offset(origin.x + inWindow.x, origin.y + inWindow.y)
            }
            .pointerInput(controller) {
                var dragStart: Offset? = null
                var lastAngle = 0f
                awaitPointerEventScope {
                    while (true) {
                        val ev = awaitPointerEvent()
                        val change = ev.changes.firstOrNull() ?: continue
                        val pos = change.position
                        if (ev.type == PointerEventType.Scroll) {
                            val notches = change.scrollDelta.y
                            if (ev.keyboardModifiers.isCtrlPressed) {
                                val scale = exp(-notches * kotlin.math.ln(WHEEL_ZOOM_PER_NOTCH))
                                controller.navigate(GestureAction.Navigate(0f, 0f, scale, 0f, pos.x, pos.y))
                            } else {
                                controller.navigate(GestureAction.Navigate(-change.scrollDelta.x * 40f, -notches * 40f, 1f, 0f, pos.x, pos.y))
                            }
                            change.consume()
                            continue
                        }
                        val mode = dragMode()
                        if (mode != DragMode.Draw && !controller.isStroking) {
                            when (ev.type) {
                                PointerEventType.Press -> {
                                    dragStart = pos
                                    lastAngle = atan2(pos.y - size.second / 2f, pos.x - size.first / 2f)
                                }
                                PointerEventType.Move -> dragStart?.let { start ->
                                    if (mode == DragMode.Pan) {
                                        controller.navigate(GestureAction.Navigate(pos.x - start.x, pos.y - start.y, 1f, 0f, pos.x, pos.y))
                                    } else {
                                        val a = atan2(pos.y - size.second / 2f, pos.x - size.first / 2f)
                                        controller.navigate(GestureAction.Navigate(0f, 0f, 1f, a - lastAngle, size.first / 2f, size.second / 2f))
                                        lastAngle = a
                                    }
                                    dragStart = pos
                                }
                                PointerEventType.Release -> dragStart = null
                            }
                            change.consume()
                            continue
                        }
                        val penSamples = pen.drain()
                        val eraser = penSamples.any { it.second and PEN_ERASER != 0 }
                        val kind = when {
                            penSamples.isNotEmpty() -> if (eraser) PointerKind.Eraser else PointerKind.Stylus
                            change.type == PointerType.Stylus -> PointerKind.Stylus
                            change.type == PointerType.Eraser -> PointerKind.Eraser
                            change.type == PointerType.Touch -> PointerKind.Finger
                            else -> PointerKind.Mouse
                        }
                        val t = System.nanoTime()
                        val samples = if (penSamples.isNotEmpty()) {
                            penSamples.map { it.first }
                        } else {
                            listOf(RawSample(pos.x, pos.y, if (change.pressed) change.pressure.coerceIn(0f, 1f) else 0f, 0f, 0f, t))
                        }
                        val last = samples.last()
                        val p = Pointer(change.id.value, kind, last.x, last.y, last.pressure, last.tilt, last.orientation, last.timeNs)
                        val event = when (ev.type) {
                            PointerEventType.Press -> PointerEvent.Down(p)
                            PointerEventType.Release -> PointerEvent.Up(p)
                            PointerEventType.Move -> if (change.pressed) PointerEvent.Move(listOf(p)) else PointerEvent.HoverMove(p)
                            PointerEventType.Exit -> PointerEvent.HoverExit(p)
                            else -> null
                        } ?: continue
                        controller.handle(event, mapOf(p.id to samples))
                        change.consume()
                    }
                }
            },
    ) {
        image?.let { drawImage(it) }
    }
}

/** Reuses one Skia bitmap for engine frames (ARGB ints == little-endian BGRA bytes == N32 on Windows). */
private class FrameBuffer {
    private var ints = IntArray(0)
    private var bytes = ByteArray(0)
    private var bitmap: Bitmap? = null

    fun read(engine: NativeEngine, w: Int, h: Int): ImageBitmap? {
        if (w <= 0 || h <= 0) return null
        if (ints.size != w * h) {
            ints = IntArray(w * h)
            bytes = ByteArray(w * h * 4)
            bitmap = Bitmap().apply { allocPixels(ImageInfo.makeN32(w, h, ColorAlphaType.OPAQUE)) }
        }
        if (!engine.readOffscreen(ints)) return null
        ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN).asIntBuffer().put(ints)
        val b = bitmap ?: return null
        b.installPixels(bytes)
        return b.asComposeImageBitmap()
    }
}
