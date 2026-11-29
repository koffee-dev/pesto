package pesto.ui.kit

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import pesto.ui.theme.Fresco
import kotlin.math.abs
import kotlin.math.roundToInt

private val ThumbSize = 16.dp

/**
 * Fresco slider row: label left, value right, track below with a 16 dp round thumb.
 * Tapping the track on either side of the thumb steps by [step]; dragging moves the thumb;
 * double-tapping the thumb resets to [default]; tapping the value opens a numeric keypad.
 * [onChange] fires while editing, [onCommit] once per finished gesture.
 */
@Composable
fun SliderRow(
    label: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    step: Float,
    default: Float,
    format: (Float) -> String,
    onChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    onCommit: (Float) -> Unit = {},
) {
    val c = Fresco.colors
    var keypad by remember { mutableStateOf(false) }
    val current by rememberUpdatedState(value)
    val change by rememberUpdatedState(onChange)
    val commit by rememberUpdatedState(onCommit)
    fun set(v: Float) {
        val snapped = if (step > 0f) (range.start + ((v - range.start) / step).roundToInt() * step) else v
        val clamped = snapped.coerceIn(range)
        change(clamped); commit(clamped)
    }
    Column(modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            FrescoText(label, Modifier.weight(1f), style = Fresco.type.label)
            Box {
                FrescoText(
                    format(value),
                    Modifier.testTag("slider-value")
                        .clickable(interactionSource = null, indication = null, role = Role.Button) { keypad = true }
                        .padding(start = 8.dp),
                    style = Fresco.type.value,
                )
                if (keypad) {
                    Popup(offset = IntOffset(0, 24), onDismissRequest = { keypad = false }, properties = PopupProperties(focusable = true)) {
                        NumericKeypad(value, range, onDone = { v -> keypad = false; if (v != null) set(v) })
                    }
                }
            }
        }
        BoxWithConstraints(Modifier.fillMaxWidth()) {
        val widthPx = constraints.maxWidth.coerceAtLeast(1)
        val thumbPx = with(LocalDensity.current) { ThumbSize.toPx() }
        val span = range.endInclusive - range.start
        fun fraction(v: Float) = if (span == 0f) 0f else ((v - range.start) / span).coerceIn(0f, 1f)
        fun thumbX(v: Float) = thumbPx / 2 + fraction(v) * (widthPx - thumbPx)
        var dragValue by remember { mutableFloatStateOf(value) }
        Box(
            Modifier.fillMaxWidth().height(24.dp).testTag("slider-track")
                .pointerInput(range, step) {
                    detectTapGestures { pos ->
                        val tx = thumbX(current)
                        if (abs(pos.x - tx) > thumbPx) set(current + if (pos.x > tx) step else -step)
                    }
                }
                .draggable(
                    rememberDraggableState { dx ->
                        dragValue = (dragValue + dx / (widthPx - thumbPx).coerceAtLeast(1f) * span).coerceIn(range)
                        change(if (step > 0f) (range.start + ((dragValue - range.start) / step).roundToInt() * step) else dragValue)
                    },
                    Orientation.Horizontal,
                    onDragStarted = { dragValue = current },
                    onDragStopped = { commit(current) },
                ),
        ) {
            Canvas(Modifier.matchParentSize()) {
                val y = size.height / 2
                val x = thumbX(value)
                drawLine(c.chip, Offset(thumbPx / 2, y), Offset(size.width - thumbPx / 2, y), 2.dp.toPx(), StrokeCap.Round)
                drawLine(c.icon, Offset(thumbPx / 2, y), Offset(x, y), 2.dp.toPx(), StrokeCap.Round)
            }
            val offsetDp = with(LocalDensity.current) { (thumbX(value) - thumbPx / 2).toDp() }
            Box(
                Modifier.align(Alignment.CenterStart).offset(x = offsetDp).size(ThumbSize).testTag("slider-thumb")
                    .clip(CircleShape).background(c.panel).border(2.dp, c.icon, CircleShape)
                    .pointerInput(default) { detectTapGestures(onDoubleTap = { set(default) }) },
            )
        }
        }
    }
}

/**
 * Numeric entry pad shown when a slider value is tapped. [onDone] receives the typed value,
 * or null when cancelled; Done is disabled while the text is empty or outside [range].
 */
@Composable
fun NumericKeypad(initial: Float, range: ClosedFloatingPointRange<Float>, onDone: (Float?) -> Unit, modifier: Modifier = Modifier) {
    val c = Fresco.colors
    var text by remember { mutableStateOf(if (initial % 1f == 0f) initial.toInt().toString() else initial.toString()) }
    val parsed = text.toFloatOrNull()
    val valid = parsed != null && parsed in range
    Column(modifier.testTag("keypad").width(180.dp).frescoSurface().padding(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Box(Modifier.fillMaxWidth().height(32.dp).background(c.field, PanelShape).padding(horizontal = 8.dp), contentAlignment = Alignment.CenterEnd) {
            FrescoText(text, Modifier.testTag("keypad-display"), color = if (valid || text.isEmpty()) c.text else Color(0xFFE34850))
        }
        val keys = listOf("1", "2", "3", "4", "5", "6", "7", "8", "9", ".", "0", "⌫")
        keys.chunked(3).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                row.forEach { k ->
                    Key(k, Modifier.weight(1f)) {
                        text = when (k) {
                            "⌫" -> text.dropLast(1)
                            "." -> if ('.' in text) text else "$text."
                            else -> if (text.length < 8) text + k else text
                        }
                    }
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Key("Cancel", Modifier.weight(1f)) { onDone(null) }
            Key("Done", Modifier.weight(1f), enabled = valid, accent = true) { onDone(parsed) }
        }
    }
}

@Composable
private fun Key(label: String, modifier: Modifier, enabled: Boolean = true, accent: Boolean = false, onClick: () -> Unit) {
    val c = Fresco.colors
    Box(
        modifier.height(36.dp).clip(PanelShape).background(if (accent) c.accent else c.chip)
            .clickable(enabled = enabled, interactionSource = null, indication = null, role = Role.Button, onClick = onClick)
            .alpha(if (enabled) 1f else 0.4f),
        contentAlignment = Alignment.Center,
    ) { FrescoText(label) }
}
