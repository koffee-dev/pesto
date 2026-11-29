package pesto.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import pesto.state.Hsva

fun Hsva.toColor(): Color {
    val (r, g, b) = rgb()
    return Color(r, g, b, a)
}

/** Saturation/brightness square, hue bar and opacity bar. */
@Composable
fun ColorPicker(color: Hsva, onChange: (Hsva) -> Unit) {
    val c by rememberUpdatedState(color)
    Column(
        Modifier
            .size(width = 240.dp, height = 320.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(PestoColors.Panel)
            .border(1.dp, PestoColors.Divider, RoundedCornerShape(10.dp))
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text("Color", color = PestoColors.Text, fontSize = 13.sp)
        val pickSv = { o: Offset, w: Float, h: Float ->
            onChange(c.copy(s = (o.x / w).coerceIn(0f, 1f), v = 1f - (o.y / h).coerceIn(0f, 1f)))
        }
        Canvas(
            Modifier
                .fillMaxWidth()
                .height(180.dp)
                .clip(RoundedCornerShape(6.dp))
                .pointerInput(Unit) { detectTapGestures { pickSv(it, size.width.toFloat(), size.height.toFloat()) } }
                .pointerInput(Unit) {
                    detectDragGestures { ch, _ -> ch.consume(); pickSv(ch.position, size.width.toFloat(), size.height.toFloat()) }
                },
        ) {
            drawRect(Brush.horizontalGradient(listOf(Color.White, Hsva(c.h, 1f, 1f, 1f).toColor())))
            drawRect(Brush.verticalGradient(listOf(Color.Transparent, Color.Black)))
            drawCircle(Color.White, 7.dp.toPx(), Offset(c.s * size.width, (1 - c.v) * size.height), style = Stroke(2.dp.toPx()))
        }
        val pickHue = { x: Float, w: Float -> onChange(c.copy(h = (x / w).coerceIn(0f, 1f) * 360f)) }
        Canvas(
            Modifier
                .fillMaxWidth()
                .height(20.dp)
                .clip(CircleShape)
                .pointerInput(Unit) { detectTapGestures { pickHue(it.x, size.width.toFloat()) } }
                .pointerInput(Unit) { detectDragGestures { ch, _ -> ch.consume(); pickHue(ch.position.x, size.width.toFloat()) } },
        ) {
            drawRect(Brush.horizontalGradient((0..6).map { Hsva(it * 60f, 1f, 1f, 1f).toColor() }))
            drawCircle(Color.White, size.height / 2 - 1, Offset(c.h / 360f * size.width, size.height / 2), style = Stroke(2.dp.toPx()))
        }
        BarSlider(c.a, { onChange(c.copy(a = it)) })
    }
}
