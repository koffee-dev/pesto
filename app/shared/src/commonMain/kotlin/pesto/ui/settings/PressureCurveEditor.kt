package pesto.ui.settings

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import pesto.ui.kit.FrescoText
import pesto.ui.kit.SegmentedControl
import pesto.ui.theme.Fresco
import kotlin.math.abs

/**
 * Fresco's stylus pressure curve: presets plus a curve whose inner nodes drag (x = pen pressure,
 * y = output). Endpoints stay at x = 0 and x = 1; the curve never decreases.
 */
@Composable
fun PressureCurveEditor(points: List<Pair<Float, Float>>, onChange: (List<Pair<Float, Float>>) -> Unit, modifier: Modifier = Modifier) {
    val c = Fresco.colors
    val current by rememberUpdatedState(points)
    val change by rememberUpdatedState(onChange)
    val preset = PressurePresets.indexOfFirst { it.second == points }
    Column(modifier, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SegmentedControl(PressurePresets.map { it.first }, preset, { change(PressurePresets[it].second) }, Modifier.fillMaxWidth())
        Canvas(
            Modifier.testTag("pressure-curve").fillMaxWidth().aspectRatio(1f)
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        val w = size.width.toFloat()
                        val h = size.height.toFloat()
                        fun toCurve(o: Offset) = (o.x / w).coerceIn(0f, 1f) to (1f - o.y / h).coerceIn(0f, 1f)
                        val (dx, dy) = toCurve(down.position)
                        var pts = current
                        // Grab the nearest inner node, or add one on the curve where pressed.
                        var index = pts.indices.drop(1).dropLast(1).minByOrNull { i ->
                            abs(pts[i].first - dx) + abs(pts[i].second - dy)
                        }?.takeIf { i -> abs(pts[i].first - dx) < 0.08f && abs(pts[i].second - dy) < 0.08f }
                        if (index == null && dx > 0.02f && dx < 0.98f) {
                            pts = (pts + (dx to dy)).sortedBy { it.first }
                            index = pts.indexOfFirst { it.first == dx }
                            change(pts)
                        }
                        val i = index ?: return@awaitEachGesture
                        while (true) {
                            val ev = awaitPointerEvent()
                            val ch = ev.changes.firstOrNull { it.id == down.id } ?: break
                            if (!ch.pressed) break
                            ch.consume()
                            val (x, y) = toCurve(ch.position)
                            val lo = pts[i - 1]
                            val hi = pts[i + 1]
                            val nx = x.coerceIn(lo.first + 0.02f, hi.first - 0.02f)
                            val ny = y.coerceIn(lo.second, hi.second)
                            pts = pts.toMutableList().also { it[i] = nx to ny }
                            change(pts)
                        }
                    }
                },
        ) {
            val w = size.width
            val h = size.height
            for (k in 1..3) {
                drawLine(c.panelBorder, Offset(w * k / 4, 0f), Offset(w * k / 4, h))
                drawLine(c.panelBorder, Offset(0f, h * k / 4), Offset(w, h * k / 4))
            }
            drawRect(c.panelBorder, style = Stroke(1.dp.toPx()))
            val path = Path()
            val n = 64
            for (s in 0..n) {
                val x = s / n.toFloat()
                val p = Offset(x * w, (1f - curveAt(points, x)) * h)
                if (s == 0) path.moveTo(p.x, p.y) else path.lineTo(p.x, p.y)
            }
            drawPath(path, c.accent, style = Stroke(2.dp.toPx()))
            for ((x, y) in points) drawCircle(c.text, 5.dp.toPx(), Offset(x * w, (1f - y) * h))
        }
        FrescoText("Drag the curve: up for a lighter touch, down for a firmer one.", style = Fresco.type.secondary, maxLines = 2)
    }
}

/** Monotone cubic (Fritsch-Carlson) through [pts] at [x], like the engine's pressure curve. */
fun curveAt(pts: List<Pair<Float, Float>>, x: Float): Float {
    if (pts.size < 2) return x
    val k = pts.sortedBy { it.first }
    if (x <= k.first().first) return k.first().second
    if (x >= k.last().first) return k.last().second
    val n = k.size
    val d = FloatArray(n - 1) { (k[it + 1].second - k[it].second) / (k[it + 1].first - k[it].first) }
    val m = FloatArray(n) { i ->
        when (i) {
            0 -> d[0]
            n - 1 -> d[n - 2]
            else -> if (d[i - 1] * d[i] <= 0f) 0f else (d[i - 1] + d[i]) / 2f
        }
    }
    for (i in 0 until n - 1) {
        if (d[i] == 0f) { m[i] = 0f; m[i + 1] = 0f; continue }
        val a = m[i] / d[i]
        val b = m[i + 1] / d[i]
        val s = a * a + b * b
        if (s > 9f) {
            val t = 3f / kotlin.math.sqrt(s)
            m[i] = t * a * d[i]
            m[i + 1] = t * b * d[i]
        }
    }
    val i = (0 until n - 1).first { x <= k[it + 1].first }
    val hgt = k[i + 1].first - k[i].first
    val t = (x - k[i].first) / hgt
    val t2 = t * t
    val t3 = t2 * t
    return (2 * t3 - 3 * t2 + 1) * k[i].second + (t3 - 2 * t2 + t) * hgt * m[i] +
        (-2 * t3 + 3 * t2) * k[i + 1].second + (t3 - t2) * hgt * m[i + 1]
}
