package pesto.ui.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import pesto.state.Loupe
import kotlin.math.roundToInt

private val Diameter = 96.dp
private val Lift = 120.dp

/**
 * Fresco's eyedropper loupe: a ring above the finger whose upper half shows the colour under it
 * and lower half the previous colour. Coordinates are canvas-host px.
 */
@Composable
fun LoupeView(loupe: Loupe, modifier: Modifier = Modifier) {
    Canvas(
        modifier.testTag("loupe").size(Diameter).offset {
            val d = Diameter.toPx()
            IntOffset((loupe.x - d / 2).roundToInt(), (loupe.y - Lift.toPx() - d / 2).roundToInt())
        },
    ) {
        val ring = 14.dp.toPx()
        val r = size.minDimension / 2 - ring / 2
        val box = Size(r * 2, r * 2)
        val topLeft = Offset(ring / 2, ring / 2)
        drawArc(loupe.current.toColor(), 180f, 180f, false, topLeft, box, style = Stroke(ring))
        drawArc(loupe.previous.toColor(), 0f, 180f, false, topLeft, box, style = Stroke(ring))
        drawCircle(Color.White, size.minDimension / 2 - 0.5.dp.toPx(), style = Stroke(1.dp.toPx()))
        drawCircle(Color.White, r - ring / 2, style = Stroke(1.dp.toPx()))
    }
}
