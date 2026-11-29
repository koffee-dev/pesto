package pesto.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun IconButton(glyph: Glyph, onClick: () -> Unit, enabled: Boolean = true, selected: Boolean = false, size: Dp = 40.dp) {
    Box(
        Modifier
            .size(size)
            .clip(RoundedCornerShape(6.dp))
            .background(if (selected) PestoColors.PanelRaised else Color.Transparent)
            .clickable(enabled = enabled, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(glyph, tint = if (enabled) (if (selected) PestoColors.Accent else PestoColors.Icon) else PestoColors.IconDim.copy(alpha = 0.4f))
    }
}

/**
 * Fresco-style tool option: drag up/down to change the value, double-tap to reset to [default].
 * [format] renders the value shown inside the control.
 */
@Composable
fun DragValue(
    label: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    default: Float,
    onChange: (Float) -> Unit,
    format: (Float) -> String,
    pxPerUnit: Float,
) {
    val current by rememberUpdatedState(value)
    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.padding(vertical = 4.dp)) {
        Box(
            Modifier
                .size(44.dp)
                .clip(CircleShape)
                .background(PestoColors.PanelRaised)
                .border(1.dp, PestoColors.Divider, CircleShape)
                .pointerInput(Unit) {
                    detectTapGestures(onDoubleTap = { onChange(default) })
                }
                .pointerInput(Unit) {
                    detectDragGestures { change, drag ->
                        change.consume()
                        onChange((current - drag.y / pxPerUnit).coerceIn(range.start, range.endInclusive))
                    }
                },
            contentAlignment = Alignment.Center,
        ) {
            Text(format(value), color = PestoColors.Text, fontSize = 12.sp)
        }
        Text(label, color = PestoColors.TextDim, fontSize = 10.sp, modifier = Modifier.padding(top = 2.dp))
    }
}

/** Horizontal 0..1 slider used in popovers. */
@Composable
fun BarSlider(value: Float, onChange: (Float) -> Unit, modifier: Modifier = Modifier, track: Color = PestoColors.PanelRaised) {
    Box(
        modifier
            .fillMaxWidth()
            .height(22.dp)
            .clip(RoundedCornerShape(11.dp))
            .background(track)
            .pointerInput(Unit) {
                detectTapGestures { onChange((it.x / size.width).coerceIn(0f, 1f)) }
            }
            .pointerInput(Unit) {
                detectDragGestures { change, _ ->
                    change.consume()
                    onChange((change.position.x / size.width).coerceIn(0f, 1f))
                }
            },
    ) {
        Box(Modifier.fillMaxWidth(value.coerceIn(0f, 1f)).height(22.dp).background(PestoColors.Accent.copy(alpha = 0.6f)))
    }
}
