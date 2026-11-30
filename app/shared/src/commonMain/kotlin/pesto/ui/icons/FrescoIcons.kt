package pesto.ui.icons

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/**
 * Pesto's icon set, redrawn on a 20-unit grid to match the glyphs in Fresco's Windows UI
 * (crops in docs/research/screens/). Icons are white; tint them with a ColorFilter.
 * Nothing here is copied from the Fresco install.
 */
object FrescoIcons {
    private class Draw(name: String) {
        val b = ImageVector.Builder(name, 20.dp, 20.dp, 20f, 20f)
        fun fill(d: String, evenOdd: Boolean = false) {
            b.addPath(addPathNodes(d), fill = SolidColor(Color.White),
                pathFillType = if (evenOdd) PathFillType.EvenOdd else PathFillType.NonZero)
        }
        fun stroke(d: String, w: Float = 1.5f) {
            b.addPath(addPathNodes(d), stroke = SolidColor(Color.White), strokeLineWidth = w,
                strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round)
        }
    }

    private fun icon(name: String, block: Draw.() -> Unit): ImageVector = Draw(name).apply(block).b.build()

    private fun f(v: Float) = ((v * 100).toInt() / 100f).toString()
    private fun circle(cx: Float, cy: Float, r: Float) =
        "M${f(cx - r)} ${f(cy)} a${f(r)} ${f(r)} 0 1 0 ${f(2 * r)} 0 a${f(r)} ${f(r)} 0 1 0 ${f(-2 * r)} 0Z"

    private fun star(cx: Float, cy: Float, outer: Float, inner: Float): String = buildString {
        for (i in 0 until 10) {
            val r = if (i % 2 == 0) outer else inner
            val a = -PI / 2 + i * PI / 5
            append(if (i == 0) "M" else "L").append(f(cx + r * cos(a).toFloat())).append(' ').append(f(cy + r * sin(a).toFloat()))
        }
        append('Z')
    }

    private fun gear(): String = buildString {
        val teeth = 8
        for (i in 0 until teeth * 4) {
            val a = 2 * PI * i / (teeth * 4) - PI / 2
            val r = if ((i / 2) % 2 == 0) 8f else 6.1f
            append(if (i == 0) "M" else "L").append(f(10 + r * cos(a).toFloat())).append(' ').append(f(10 + r * sin(a).toFloat()))
        }
        append('Z').append(circle(10f, 10f, 2.8f))
    }

    /** Dashes along an ellipse, for the lasso. */
    private fun dashedEllipse(cx: Float, cy: Float, rx: Float, ry: Float, dashes: Int, from: Double, to: Double): String = buildString {
        val step = (to - from) / dashes
        for (i in 0 until dashes) {
            val a0 = from + i * step
            val a1 = a0 + step * 0.6
            append("M${f(cx + rx * cos(a0).toFloat())} ${f(cy + ry * sin(a0).toFloat())}")
            append("L${f(cx + rx * cos((a0 + a1) / 2).toFloat())} ${f(cy + ry * sin((a0 + a1) / 2).toFloat())}")
            append("L${f(cx + rx * cos(a1).toFloat())} ${f(cy + ry * sin(a1).toFloat())}")
        }
    }

    // Brush body shared by the three brush tools: handle to the top right, bristles bottom left.
    private const val BRUSH_HANDLE = "M16.4 2.1L17.9 3.6L11.3 11.4L9.6 9.7Z"
    private const val BRUSH_TIP = "M8.9 10.4L10.6 12.1C10.4 14.6 8.2 16.4 5 16.2L2.2 16C3.6 15 4 13.8 4.6 12.6C5.3 11 6.8 10.2 8.9 10.4Z"

    private const val EYE = "M10 4.5C5.5 4.5 2.6 8 1.5 10C2.6 12 5.5 15.5 10 15.5C14.5 15.5 17.4 12 18.5 10C17.4 8 14.5 4.5 10 4.5Z"

    val Back = icon("Back") { stroke("M12.5 4L6.5 10L12.5 16", 1.6f) }
    val Undo = icon("Undo") {
        stroke("M7 6H12A4.5 4.5 0 0 1 12 15H6", 1.6f)
        fill("M7.6 2.6L3.6 6L7.6 9.4Z")
    }
    val Redo = icon("Redo") {
        stroke("M13 6H8A4.5 4.5 0 0 0 8 15H14", 1.6f)
        fill("M12.4 2.6L16.4 6L12.4 9.4Z")
    }
    val Help = icon("Help") {
        stroke(circle(10f, 10f, 7.5f))
        stroke("M7.8 7.9A2.2 2.2 0 1 1 10.9 9.9C10.2 10.3 10 10.7 10 11.4V11.9")
        fill(circle(10f, 14.3f, 1f))
    }
    val Share = icon("Share") {
        stroke("M7 8H5V17H15V8H13")
        stroke("M10 12V3M6.9 5.9L10 2.8L13.1 5.9")
    }
    val Settings = icon("Settings") { fill(gear(), evenOdd = true) }
    val FullScreen = icon("FullScreen") {
        fill("M11 3H17V9L14.8 6.8L12 9.6L10.4 8L13.2 5.2Z")
        fill("M9 17H3V11L5.2 13.2L8 10.4L9.6 12L6.8 14.8Z")
    }

    val PixelBrush = icon("PixelBrush") {
        fill(BRUSH_HANDLE); fill(BRUSH_TIP)
        for (r in 0..2) for (c in 0..2) {
            val x = 12.4f + c * 2.1f; val y = 11.6f + r * 2.1f
            fill("M${f(x)} ${f(y)}h1.6v1.6h-1.6Z")
        }
    }
    val LiveBrush = icon("LiveBrush") {
        fill(BRUSH_HANDLE); fill(BRUSH_TIP)
        stroke("M5 2.4C5 2.4 2.6 5.3 2.6 6.8A2.4 2.4 0 0 0 7.4 6.8C7.4 5.3 5 2.4 5 2.4Z", 1.3f)
    }
    val VectorBrush = icon("VectorBrush") {
        fill(BRUSH_HANDLE); fill(BRUSH_TIP)
        stroke(circle(14.6f, 14.4f, 3.1f), 1.4f)
        fill(circle(14.6f, 14.4f, 1.4f))
    }
    val Eraser = icon("Eraser") {
        fill("M11.6 2.4L17.6 8.4L12.4 13.6L6.4 7.6Z")
        stroke("M6.4 7.6L2.8 11.2L7 15.4H10.6L12.4 13.6", 1.4f)
        stroke("M11 16.6H17", 1.4f)
    }
    val Smudge = icon("Smudge") {
        fill("M4 17.2L7.6 11.6C6.4 10.4 5.9 8.5 6.5 6.6C7.5 3.6 10.8 2.1 13.7 3.1C16.6 4.1 17.9 7.2 16.9 9.9C16.1 12 14 13.3 11.9 13C11.6 12.2 10.9 11.8 10.1 12L6.6 17.9Z")
    }
    val MoveTransform = icon("MoveTransform") {
        fill("M2.4 2.4L9.2 5.4L6.1 6.4L5.1 9.5Z")
        stroke("M12.5 7.8V17.2M7.8 12.5H17.2", 1.4f)
        fill("M12.5 5.8L14.3 8H10.7Z M12.5 19.2L10.7 17H14.3Z M5.8 12.5L8 10.7V14.3Z M19.2 12.5L17 14.3V10.7Z")
    }
    val Lasso = icon("Lasso") {
        stroke(dashedEllipse(11f, 7.6f, 6.6f, 4.6f, 7, 0.0, 2 * PI), 1.4f)
        stroke("M5.6 10.6C3.4 12.2 3.6 15 6 15.2C8 15.4 8.2 17 6.6 18.4", 1.4f)
    }
    val Fill = icon("Fill") {
        fill("M2.8 10.4L9.4 3.8L16 10.4L9.4 17Z")
        stroke("M6.6 1.8L9.4 4.6", 1.4f)
        fill("M16.8 11.4C17.7 12.8 18.2 13.8 18.2 14.5A1.4 1.4 0 0 1 15.4 14.5C15.4 13.8 15.9 12.8 16.8 11.4Z")
    }
    val Shapes = icon("Shapes") {
        fill("M7 2.8L12.2 11.6H1.8Z")
        stroke(circle(12.8f, 12.6f, 4.6f), 1.5f)
    }
    val Type = icon("Type") {
        fill("M3.5 3H16.5V6.6H15V4.6H11V15.4H13V17H7V15.4H9V4.6H5V6.6H3.5Z")
    }
    val Eyedropper = icon("Eyedropper") {
        stroke("M11.6 6.2L4.6 13.2C3.9 13.9 3.7 15.1 3 16.6L3.4 17C4.9 16.3 6.1 16.1 6.8 15.4L13.8 8.4", 1.4f)
        fill("M12.2 4.8L14.5 2.5C15.3 1.7 16.7 1.7 17.5 2.5C18.3 3.3 18.3 4.7 17.5 5.5L15.2 7.8L16 8.6L15 9.6L10.4 5L11.4 4Z")
    }
    val PlaceImage = icon("PlaceImage") {
        fill("M2.5 3.5H17.5V16.5H2.5Z M4 5V12.6L7.5 9.1L11 12.6L13 10.6L16 13.6V5Z", evenOdd = true)
        fill(circle(13f, 7.4f, 1.3f))
    }

    val Layers = icon("Layers") {
        fill("M10 2.8L17.6 7.1L10 11.4L2.4 7.1Z")
        fill("M4.4 9.9L2.4 11L10 15.3L17.6 11L15.6 9.9L10 13.1Z")
    }
    val LayerProperties = icon("LayerProperties") {
        stroke("M2.5 5H5.2M8.8 5H17.5"); stroke(circle(7f, 5f, 1.8f))
        stroke("M2.5 10H11.2M14.8 10H17.5"); stroke(circle(13f, 10f, 1.8f))
        stroke("M2.5 15H7.2M10.8 15H17.5"); stroke(circle(9f, 15f, 1.8f))
    }
    val Precision = icon("Precision") {
        stroke("M3 3H17V17H3Z")
        stroke("M7.7 3V17M12.3 3V17M3 7.7H17M3 12.3H17", 1.2f)
    }
    val AddLayer = icon("AddLayer") {
        stroke("M3 3H17V17H3Z")
        stroke("M10 6.4V13.6M6.4 10H13.6", 1.6f)
    }
    val Eye = icon("Eye") {
        fill(EYE + circle(10f, 10f, 3.3f) + circle(10f, 10f, 1.7f), evenOdd = true)
    }
    val EyeOff = icon("EyeOff") {
        fill(EYE + circle(10f, 10f, 3.3f) + circle(10f, 10f, 1.7f), evenOdd = true)
        stroke("M3 2.6L17 17.4", 1.6f)
    }
    val Mask = icon("Mask") {
        stroke("M8.5 3.5H16.5V13.5H12.5")
        stroke("M10.5 7.5H7V13.5")
        fill("M4.4 13.2H9.6L7 16.6Z")
    }
    val Adjustments = icon("Adjustments") {
        stroke(circle(10f, 7.2f, 4.4f), 1.3f)
        stroke(circle(7.3f, 12f, 4.4f), 1.3f)
        stroke(circle(12.7f, 12f, 4.4f), 1.3f)
    }
    val More = icon("More") {
        fill(circle(4.3f, 10f, 1.7f) + circle(10f, 10f, 1.7f) + circle(15.7f, 10f, 1.7f))
    }
    val Motion = icon("Motion") {
        stroke(circle(8f, 5.8f, 3.2f), 1.4f)
        stroke("M2.6 17C2.6 13.2 4.8 10.8 8.2 10.8", 1.4f)
        fill(circle(13.6f, 13.6f, 4.4f) + "M12.3 11.4L15.8 13.6L12.3 15.8Z", evenOdd = true)
    }
    val Play = icon("Play") { fill("M6 3.6L16.4 10L6 16.4Z") }
    val Pause = icon("Pause") { fill("M5.8 4H8.4V16H5.8ZM11.6 4H14.2V16H11.6Z") }
    val Ruler = icon("Ruler") {
        stroke("M2.6 13.6L13.6 2.6L17.4 6.4L6.4 17.4Z", 1.4f)
        stroke("M5.6 10.6L7.2 12.2M8.1 8.1L9.2 9.2M10.6 5.6L12.2 7.2", 1.2f)
    }
    val PaintInside = icon("PaintInside") {
        stroke("M15.6 6.2A7 7 0 0 1 6 16.4M4.4 13.8A7 7 0 0 1 14 3.6", 1.5f)
        stroke("M5.6 12.8L8.8 8.4L11.2 12.2L14.4 7.4", 1.6f)
    }
    val BrushSettings = icon("BrushSettings") {
        stroke("M2.5 5.5H6.2M9.8 5.5H15"); stroke(circle(8f, 5.5f, 1.8f))
        stroke("M2.5 10.5H3.2M6.8 10.5H11"); stroke(circle(5f, 10.5f, 1.8f))
        fill("M17.4 8.4L18.6 9.6L14.3 14.6L13 13.3Z")
        fill("M12.5 13.8L13.8 15.1C13.4 16.7 12 17.6 10 17.6C11 16.7 11.2 15.1 12.5 13.8Z")
    }
    val Smoothing = icon("Smoothing") { stroke("M3 11.6C5 7 7.5 7 10 10C12.5 13 15 13 17 8.4", 2f) }
    val Size = icon("Size") {
        stroke(circle(10f, 10f, 6.6f))
        fill(circle(10f, 10f, 2.6f))
    }
    val Flow = icon("Flow") {
        stroke(circle(10f, 10f, 7f))
        fill("M10 3A7 7 0 0 0 10 17Z")
    }
    val Lock = icon("Lock") {
        fill("M4.5 9H15.5V17.5H4.5Z")
        stroke("M6.8 9V6.4A3.2 3.2 0 0 1 13.2 6.4V9", 1.6f)
    }
    val Trash = icon("Trash") {
        fill("M3 4.4H17V6H3Z M8 2.4H12V4.4H8Z")
        fill("M4.5 7H15.5L14.6 17.6H5.4Z M7.5 9V15.6H8.7V9Z M11.3 9V15.6H12.5V9Z", evenOdd = true)
    }
    val Duplicate = icon("Duplicate") {
        stroke("M6.6 6.4V3.4H16.6V13.4H13.6", 1.4f)
        fill("M3.4 6.6H13.4V16.6H3.4Z M7.8 8.6V11H5.4V12.2H7.8V14.6H9V12.2H11.4V11H9V8.6Z", evenOdd = true)
    }
    val Copy = icon("Copy") {
        fill("M3.4 7.6H12.4V16.6H3.4Z")
        stroke("M7.6 5.4V3.4H9.4M11.6 3.4H13M15 3.4H16.6V5M16.6 7V8.6M16.6 10.6V12.6H14.6", 1.3f)
    }
    val Cut = icon("Cut") {
        stroke(circle(5.4f, 5.8f, 2.4f), 1.4f)
        stroke(circle(5.4f, 14.2f, 2.4f), 1.4f)
        stroke("M7.4 7.2L17 14.2M7.4 12.8L17 5.8", 1.4f)
    }
    val Paste = icon("Paste") {
        fill("M4 4H7V3H13V4H16V18H4Z M8 4.6V6H12V4.6Z", evenOdd = true)
    }
    val SelectMultiple = icon("SelectMultiple") {
        fill("M3 3H13V5H5V13H3Z")
        fill("M6.4 6.4H15V9.6A5.4 5.4 0 0 0 9.6 15H6.4Z")
        stroke(circle(14.8f, 14.8f, 3.4f), 1.3f)
        stroke("M13.2 14.8L14.4 16L16.4 13.6", 1.3f)
    }
    val HideOthers = icon("HideOthers") {
        stroke("M7 11.5H3V3H11.5V7", 1.4f)
        stroke("M7.6 13.4C9 11.2 11.2 10 13.4 10C15.6 10 17.8 11.2 19.2 13.4C17.8 15.6 15.6 16.8 13.4 16.8C11.2 16.8 9 15.6 7.6 13.4Z", 1.3f)
        fill(circle(13.4f, 13.4f, 1.6f))
    }
    val ConvertPixel = icon("ConvertPixel") {
        val cells = listOf(1 to 0, 3 to 0, 0 to 1, 2 to 1, 4 to 1, 1 to 2, 3 to 2, 0 to 3, 2 to 3, 4 to 3, 1 to 4, 3 to 4)
        for ((c, r) in cells) fill("M${f(2.5f + c * 3f)} ${f(2.5f + r * 3f)}h2.6v2.6h-2.6Z")
    }
    val MergeDown = icon("MergeDown") {
        stroke("M10 2.6L16.4 6L10 9.4L3.6 6Z", 1.4f)
        stroke("M10 9.6V15.4M7.2 12.8L10 15.6L12.8 12.8", 1.4f)
        stroke("M4 17.6H16", 1.4f)
    }
    val Star = icon("Star") { stroke(star(10f, 10.6f, 8f, 3.6f), 1.3f) }
    val StarFilled = icon("StarFilled") { fill(star(10f, 10.6f, 8f, 3.6f)) }
    val Recent = icon("Recent") {
        stroke(circle(10f, 10f, 7f))
        stroke("M10 6V10L12.8 11.8")
    }
    val Chevron = icon("Chevron") { stroke("M7.5 4L13.5 10L7.5 16", 1.6f) }
    val ChevronDown = icon("ChevronDown") { stroke("M4 7.5L10 13.5L16 7.5", 1.6f) }
    val Close = icon("Close") { stroke("M5 5L15 15M15 5L5 15", 1.6f) }
    val Plus = icon("Plus") { stroke("M10 4V16M4 10H16", 1.6f) }
    val Minus = icon("Minus") { stroke("M4 10H16", 1.6f) }
    val Reset = icon("Reset") {
        stroke("M4.6 10A5.6 5.6 0 1 0 6.2 6", 1.6f)
        fill("M3.4 3.4V8.4H8.4Z")
    }
    val Check = icon("Check") { stroke("M4 10.5L8 14.5L16 5.5", 1.8f) }
    val SelectRectangle = icon("SelectRectangle") { stroke("M3.5 5H6M8.5 5H11.5M14 5H16.5V7.5M16.5 10V12.5M16.5 15H14M11.5 15H8.5M6 15H3.5V12.5M3.5 10V7.5", 1.4f) }
    val SelectEllipse = icon("SelectEllipse") { stroke(dashedEllipse(10f, 10f, 7f, 5.2f, 10, 0.0, 2 * PI), 1.4f) }
    val SelectPolygon = icon("SelectPolygon") {
        stroke("M10 3L17 8.5L14.3 16.5H5.7L3 8.5Z", 1.3f)
        fill(circle(10f, 3f, 1.4f))
    }
    val MagicWand = icon("MagicWand") {
        stroke("M3.5 16.5L12 8", 1.8f)
        fill("M14.5 2.5L15.3 4.7L17.5 5.5L15.3 6.3L14.5 8.5L13.7 6.3L11.5 5.5L13.7 4.7Z")
        fill(circle(17f, 11f, 1f))
        fill(circle(9f, 3.5f, 0.9f))
    }
    val Feather = icon("Feather") {
        stroke("M5 15C5 9 9 4 16 3C15 10 11 14 5 15Z", 1.3f)
        stroke("M3 17L11 9", 1.3f)
    }
    val SelectAll = icon("SelectAll") {
        stroke("M3 3H6M8.5 3H11.5M14 3H17V6M17 8.5V11.5M17 14V17H14M11.5 17H8.5M6 17H3V14M3 11.5V8.5M3 6V3", 1.3f)
        fill("M6.5 6.5H13.5V13.5H6.5Z")
    }
    val InvertSelection = icon("InvertSelection") {
        stroke("M3 3H17V17H3Z", 1.3f)
        fill("M3 3H10V17H3Z")
    }
    val FlipHorizontal = icon("FlipHorizontal") {
        stroke("M10 2.5V4.5M10 7V9M10 11.5V13.5M10 16V17.5", 1.4f)
        fill("M8 5L8 15L2.5 15Z")
        stroke("M12 5L12 15L17.5 15Z", 1.3f)
    }
    val FlipVertical = icon("FlipVertical") {
        stroke("M2.5 10H4.5M7 10H9M11.5 10H13.5M16 10H17.5", 1.4f)
        fill("M5 8L15 8L15 2.5Z")
        stroke("M5 12L15 12L15 17.5Z", 1.3f)
    }
    val TouchShortcut = icon("TouchShortcut") {
        stroke(circle(10f, 10f, 7.4f))
        fill(circle(10f, 10f, 3f))
    }
    val Gestures = icon("Gestures") {
        stroke("M8 17.4V8.4A1.5 1.5 0 0 1 11 8.4V12M11 9.8A1.5 1.5 0 0 1 14 9.8V13.4C14 16 12.6 17.6 10.2 17.6", 1.4f)
        stroke("M5.4 6.4A4.2 4.2 0 0 1 13.6 6.4", 1.3f)
    }
    val Keyboard = icon("Keyboard") {
        stroke("M2 5H18V15H2Z", 1.4f)
        for (c in 0..4) fill("M${f(4.2f + c * 2.5f)} 7.2h1.4v1.4h-1.4Z")
        for (c in 0..3) fill("M${f(5.4f + c * 2.5f)} 9.6h1.4v1.4h-1.4Z")
        stroke("M6.5 12.8H13.5", 1.3f)
    }
    val Tutorials = icon("Tutorials") {
        stroke("M2.5 4H17.5V16H2.5Z", 1.4f)
        fill("M8.2 7.2L13 10L8.2 12.8Z")
    }

    /** Every icon with its name, in declaration order (used by the icon sheet). */
    val all: List<Pair<String, ImageVector>> = listOf(
        "Back" to Back, "Undo" to Undo, "Redo" to Redo, "Help" to Help, "Share" to Share,
        "Settings" to Settings, "FullScreen" to FullScreen, "PixelBrush" to PixelBrush, "LiveBrush" to LiveBrush,
        "VectorBrush" to VectorBrush, "Eraser" to Eraser, "Smudge" to Smudge, "MoveTransform" to MoveTransform,
        "Lasso" to Lasso, "Fill" to Fill, "Shapes" to Shapes, "Type" to Type, "Eyedropper" to Eyedropper,
        "PlaceImage" to PlaceImage, "Layers" to Layers, "LayerProperties" to LayerProperties, "Precision" to Precision,
        "AddLayer" to AddLayer, "Eye" to Eye, "EyeOff" to EyeOff, "Mask" to Mask, "Adjustments" to Adjustments,
        "More" to More, "Motion" to Motion, "Ruler" to Ruler, "PaintInside" to PaintInside,
        "BrushSettings" to BrushSettings, "Smoothing" to Smoothing, "Size" to Size, "Flow" to Flow, "Lock" to Lock,
        "Trash" to Trash, "Duplicate" to Duplicate, "Copy" to Copy, "Cut" to Cut, "Paste" to Paste,
        "SelectMultiple" to SelectMultiple, "HideOthers" to HideOthers, "ConvertPixel" to ConvertPixel,
        "MergeDown" to MergeDown, "Star" to Star, "StarFilled" to StarFilled, "Recent" to Recent,
        "Chevron" to Chevron, "ChevronDown" to ChevronDown, "Close" to Close, "Plus" to Plus, "Minus" to Minus,
        "Reset" to Reset, "Check" to Check, "TouchShortcut" to TouchShortcut, "Gestures" to Gestures,
        "Keyboard" to Keyboard, "Tutorials" to Tutorials,
    )
}
