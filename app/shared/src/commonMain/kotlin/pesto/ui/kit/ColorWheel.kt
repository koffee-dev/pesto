package pesto.ui.kit

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import pesto.state.Hsva
import pesto.ui.theme.Fresco
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.roundToInt
import kotlin.math.sqrt

fun Hsva.color(alpha: Float = a): Color {
    val (r, g, b) = rgb()
    return Color(r, g, b, alpha)
}

/** Hue sweep for Fresco's wheel: hue grows counter-clockwise from 3 o'clock (red). */
private val HueSweep = listOf(0f, 300f, 240f, 180f, 120f, 60f, 0f).map { Hsva(it, 1f, 1f, 1f).color(1f) }

/** Calls [onPoint] with each pointer position from down to up (drag or tap). */
private suspend fun PointerInputScope.track(onPoint: (Offset) -> Unit) = awaitEachGesture {
    val down = awaitFirstDown()
    down.consume()
    onPoint(down.position)
    while (true) {
        val ev = awaitPointerEvent()
        val ch = ev.changes.firstOrNull { it.id == down.id } ?: break
        ch.consume()
        if (!ch.pressed) break
        onPoint(ch.position)
    }
}

/**
 * Fresco's colour wheel: hue ring with a saturation/brightness square inside. The ring and the
 * square each take their own drags, so a stroke started on one never changes the other.
 */
@Composable
fun ColorWheel(color: Hsva, onChange: (Hsva) -> Unit, modifier: Modifier = Modifier) {
    val current by rememberUpdatedState(color)
    val change by rememberUpdatedState(onChange)
    BoxWithConstraints(modifier.aspectRatio(1f), contentAlignment = Alignment.Center) {
        val ring = 22.dp
        val side = (maxWidth / 2 - ring) * sqrt(2f) * 0.9f
        Canvas(
            Modifier.fillMaxSize().testTag("hue-ring").pointerInput(Unit) {
                track { p ->
                    val c = Offset(size.width / 2f, size.height / 2f)
                    val deg = (atan2(-(p.y - c.y), p.x - c.x) * 180f / PI.toFloat() + 360f) % 360f
                    change(current.copy(h = deg))
                }
            },
        ) {
            val w = ring.toPx()
            val r = size.minDimension / 2 - w / 2
            drawCircle(Brush.sweepGradient(HueSweep), r, style = Stroke(w))
            val a = color.h * PI.toFloat() / 180f
            val knob = center + Offset(r * kotlin.math.cos(a), -r * kotlin.math.sin(a))
            drawKnob(knob, Hsva(color.h, 1f, 1f, 1f).color(1f))
        }
        Canvas(
            Modifier.size(side).testTag("sb-square").pointerInput(Unit) {
                track { p ->
                    val s = (p.x / size.width).coerceIn(0f, 1f)
                    val v = (1f - p.y / size.height).coerceIn(0f, 1f)
                    change(current.copy(s = s, v = v))
                }
            },
        ) {
            drawRect(Brush.horizontalGradient(listOf(Color.White, Hsva(color.h, 1f, 1f, 1f).color(1f))))
            drawRect(Brush.verticalGradient(listOf(Color.Transparent, Color.Black)))
            drawKnob(Offset(color.s * size.width, (1f - color.v) * size.height), color.color(1f))
        }
    }
}

private fun DrawScope.drawKnob(at: Offset, fill: Color) {
    val r = 8.dp.toPx()
    drawCircle(fill, r, at)
    drawCircle(Color.White, r, at, style = Stroke(2.dp.toPx()))
}

private fun DrawScope.checker(cell: Float) {
    var y = 0
    while (y * cell < size.height) {
        var x = 0
        while (x * cell < size.width) {
            drawRect(if ((x + y) % 2 == 0) Color(0xFFBDBDBD) else Color.White, Offset(x * cell, y * cell), Size(cell, cell))
            x++
        }
        y++
    }
}

/** Checkerboard bar fading to the colour; sets alpha. */
@Composable
fun OpacityBar(color: Hsva, onChange: (Hsva) -> Unit, modifier: Modifier = Modifier) {
    val current by rememberUpdatedState(color)
    val change by rememberUpdatedState(onChange)
    Canvas(
        modifier.height(28.dp).testTag("opacity-bar").clipToBounds().pointerInput(Unit) {
            track { p -> change(current.copy(a = (p.x / size.width).coerceIn(0f, 1f))) }
        },
    ) {
        checker(7.dp.toPx())
        drawRect(Brush.horizontalGradient(listOf(color.color(0f), color.color(1f))))
        drawKnob(Offset(color.a * size.width, size.height / 2), color.color(1f))
    }
}

/** A colour slider row: label, editable value, gradient track (Fresco's HSB/RGB sliders). */
@Composable
fun ColorSlider(
    label: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    track: Brush,
    thumb: Color,
    onChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val change by rememberUpdatedState(onChange)
    Column(modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            FrescoText(label, Modifier.weight(1f), style = Fresco.type.label, color = Fresco.colors.textDim)
            ValueField("${value.roundToInt()}", Modifier.width(56.dp), tag = "field-$label") { text ->
                text.toFloatOrNull()?.let { change(it.coerceIn(range)) }
            }
        }
        Canvas(
            Modifier.fillMaxWidth().height(24.dp).testTag("track-$label").pointerInput(range) {
                track { p ->
                    val f = ((p.x - 8.dp.toPx()) / (size.width - 16.dp.toPx())).coerceIn(0f, 1f)
                    change(range.start + f * (range.endInclusive - range.start))
                }
            },
        ) {
            val inset = 8.dp.toPx()
            val y = size.height / 2
            drawRoundRect(track, Offset(inset, y - 2.dp.toPx()), Size(size.width - 2 * inset, 4.dp.toPx()),
                androidx.compose.ui.geometry.CornerRadius(2.dp.toPx()))
            val f = (value - range.start) / (range.endInclusive - range.start)
            drawKnob(Offset(inset + f * (size.width - 2 * inset), y), thumb)
        }
    }
}

/** Underlined numeric/text field that commits on Done or when it loses focus. */
@Composable
fun ValueField(value: String, modifier: Modifier = Modifier, tag: String? = null, onCommit: (String) -> Unit) {
    var text by remember(value) { mutableStateOf(value) }
    val c = Fresco.colors
    Column(modifier) {
        BasicTextField(
            text, { text = it },
            Modifier.fillMaxWidth().then(if (tag != null) Modifier.testTag(tag) else Modifier)
                .onFocusChanged { if (!it.isFocused && text != value) onCommit(text) },
            textStyle = Fresco.type.value.copy(color = c.text, textAlign = TextAlign.End),
            singleLine = true,
            cursorBrush = SolidColor(c.accent),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { onCommit(text) }),
        )
        Box(Modifier.padding(top = 3.dp).fillMaxWidth().height(1.dp).background(c.chip))
    }
}

/** Round colour swatch (recent colours, previous/current chips). */
@Composable
fun Swatch(color: Hsva, modifier: Modifier = Modifier, size: androidx.compose.ui.unit.Dp = 28.dp) {
    Canvas(modifier.size(size).border(1.dp, Fresco.colors.panelBorder, CircleShape)) {
        drawCircle(color.color(1f))
    }
}
