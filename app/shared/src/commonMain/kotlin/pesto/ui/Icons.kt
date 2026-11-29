package pesto.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Simple line icons drawn on a 24-unit grid (placeholders until the Fresco UI project's icon set). */
enum class Glyph { Home, Undo, Redo, Brush, Eraser, Plus, Eye, EyeOff, Lock, AlphaLock, Trash, Gear, More, Clear, Up, Down }

@Composable
fun Icon(glyph: Glyph, tint: Color = PestoColors.Icon, size: Dp = 22.dp, modifier: Modifier = Modifier) {
    Canvas(modifier.size(size)) { drawGlyph(glyph, tint) }
}

private fun DrawScope.drawGlyph(g: Glyph, c: Color) {
    val u = size.minDimension / 24f
    val line = Stroke(width = 1.8f * u, cap = StrokeCap.Round, join = StrokeJoin.Round)
    fun p(x: Float, y: Float) = Offset(x * u, y * u)
    fun path(vararg pts: Pair<Float, Float>, close: Boolean = false) = Path().apply {
        moveTo(pts[0].first * u, pts[0].second * u)
        pts.drop(1).forEach { (x, y) -> lineTo(x * u, y * u) }
        if (close) close()
    }
    when (g) {
        Glyph.Home -> drawPath(path(4f to 11f, 12f to 4f, 20f to 11f, 18f to 11f, 18f to 20f, 6f to 20f, 6f to 11f, close = true), c, style = line)
        Glyph.Undo, Glyph.Redo -> {
            val flip = g == Glyph.Redo
            fun x(v: Float) = if (flip) 24f - v else v
            drawPath(Path().apply {
                moveTo(x(9f) * u, 6f * u)
                lineTo(x(4f) * u, 11f * u)
                lineTo(x(9f) * u, 16f * u)
                moveTo(x(4f) * u, 11f * u)
                cubicTo(x(12f) * u, 11f * u, x(20f) * u, 11f * u, x(20f) * u, 18f * u)
            }, c, style = line)
        }
        Glyph.Brush -> {
            drawPath(path(15f to 3f, 21f to 9f, 11f to 19f, 5f to 13f, close = true), c, style = line)
            drawPath(path(5f to 13f, 3f to 21f, 11f to 19f), c, style = line)
        }
        Glyph.Eraser -> {
            drawPath(path(3f to 15f, 13f to 5f, 21f to 13f, 13f to 21f, 9f to 21f, close = true), c, style = line)
            drawLine(c, p(8f, 10f), p(16f, 18f), strokeWidth = line.width)
        }
        Glyph.Plus -> {
            drawLine(c, p(12f, 5f), p(12f, 19f), strokeWidth = line.width, cap = StrokeCap.Round)
            drawLine(c, p(5f, 12f), p(19f, 12f), strokeWidth = line.width, cap = StrokeCap.Round)
        }
        Glyph.Eye, Glyph.EyeOff -> {
            drawPath(Path().apply {
                moveTo(2f * u, 12f * u)
                quadraticTo(12f * u, 2f * u, 22f * u, 12f * u)
                quadraticTo(12f * u, 22f * u, 2f * u, 12f * u)
            }, c, style = line)
            drawCircle(c, 3f * u, p(12f, 12f), style = line)
            if (g == Glyph.EyeOff) drawLine(c, p(4f, 20f), p(20f, 4f), strokeWidth = line.width, cap = StrokeCap.Round)
        }
        Glyph.Lock, Glyph.AlphaLock -> {
            drawRoundRect(c, p(5f, 11f), Size(14f * u, 10f * u), CornerRadius(2f * u), style = line)
            drawPath(Path().apply {
                moveTo(8f * u, 11f * u)
                lineTo(8f * u, 8f * u)
                cubicTo(8f * u, 3f * u, 16f * u, 3f * u, 16f * u, 8f * u)
                lineTo(16f * u, 11f * u)
            }, c, style = line)
            if (g == Glyph.AlphaLock) drawRect(c, p(9f, 14f), Size(6f * u, 4f * u))
        }
        Glyph.Trash -> {
            drawLine(c, p(4f, 6f), p(20f, 6f), strokeWidth = line.width, cap = StrokeCap.Round)
            drawPath(path(6f to 6f, 7f to 21f, 17f to 21f, 18f to 6f), c, style = line)
            drawPath(path(9f to 6f, 9f to 3f, 15f to 3f, 15f to 6f), c, style = line)
        }
        Glyph.Gear -> {
            drawCircle(c, 3.5f * u, p(12f, 12f), style = line)
            drawCircle(c, 8f * u, p(12f, 12f), style = line)
        }
        Glyph.More -> for (x in listOf(6f, 12f, 18f)) drawCircle(c, 1.6f * u, p(x, 12f))
        Glyph.Clear -> {
            drawLine(c, p(6f, 6f), p(18f, 18f), strokeWidth = line.width, cap = StrokeCap.Round)
            drawLine(c, p(18f, 6f), p(6f, 18f), strokeWidth = line.width, cap = StrokeCap.Round)
        }
        Glyph.Up -> drawPath(path(6f to 15f, 12f to 9f, 18f to 15f), c, style = line)
        Glyph.Down -> drawPath(path(6f to 9f, 12f to 15f, 18f to 9f), c, style = line)
    }
}
