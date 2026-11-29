package pesto.ui.kit

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import pesto.ui.theme.Fresco
import pesto.ui.theme.FrescoMetrics

enum class PopoverSide { Left, Right, Top, Bottom }

private val Margin = 8.dp
private val Arrow = 8.dp

/**
 * Places a popover of size `content` next to [anchor] (window pixels) on [side], flipping to the
 * opposite side when it does not fit, then clamping it [marginPx] inside the window.
 */
internal class PopoverPositionProvider(
    private val anchor: Rect,
    private val side: PopoverSide,
    private val gapPx: Int,
    private val marginPx: Int,
) : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
        val w = popupContentSize.width
        val h = popupContentSize.height
        val right = anchor.right.toInt() + gapPx
        val left = anchor.left.toInt() - gapPx - w
        val below = anchor.bottom.toInt() + gapPx
        val above = anchor.top.toInt() - gapPx - h
        val cx = anchor.center.x.toInt() - w / 2
        val cy = anchor.center.y.toInt() - h / 2
        val fitsRight = right + w <= windowSize.width - marginPx
        val fitsLeft = left >= marginPx
        val fitsBelow = below + h <= windowSize.height - marginPx
        val fitsAbove = above >= marginPx
        val (x, y) = when (side) {
            PopoverSide.Right -> (if (fitsRight || !fitsLeft) right else left) to cy
            PopoverSide.Left -> (if (fitsLeft || !fitsRight) left else right) to cy
            PopoverSide.Bottom -> cx to (if (fitsBelow || !fitsAbove) below else above)
            PopoverSide.Top -> cx to (if (fitsAbove || !fitsBelow) above else below)
        }
        return IntOffset(
            x.coerceIn(marginPx, (windowSize.width - w - marginPx).coerceAtLeast(marginPx)),
            y.coerceIn(marginPx, (windowSize.height - h - marginPx).coerceAtLeast(marginPx)),
        )
    }
}

/**
 * Fresco popover: panel surface with an arrow pointing at [anchor] (window pixels). Stays inside
 * the window (flips side, then clamps) and re-points the arrow at the anchor after clamping.
 * Dismissed by a tap outside.
 */
@Composable
fun Popover(
    anchor: Rect,
    side: PopoverSide,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    focusable: Boolean = true,
    content: @Composable () -> Unit,
) {
    val density = LocalDensity.current
    val provider = remember(anchor, side, density) {
        with(density) { PopoverPositionProvider(anchor, side, (Arrow + 2.dp).roundToPx(), Margin.roundToPx()) }
    }
    var bounds by remember { mutableStateOf<Rect?>(null) }
    val c = Fresco.colors
    Popup(provider, onDismissRequest = onDismiss, properties = PopupProperties(focusable = focusable)) {
        Box(modifier.testTag("popover").onGloballyPositioned { bounds = it.boundsInWindow() }) {
            Box(Modifier.frescoSurface()) { content() }
            val b = bounds
            if (b != null) {
                Canvas(Modifier.matchParentSize()) {
                    val a = Arrow.toPx()
                    val p = Path()
                    val ax = (anchor.center.x - b.left).coerceIn(a * 2, size.width - a * 2)
                    val ay = (anchor.center.y - b.top).coerceIn(a * 2, size.height - a * 2)
                    when {
                        anchor.right <= b.left -> { p.moveTo(0f, ay - a); p.lineTo(-a, ay); p.lineTo(0f, ay + a) }
                        anchor.left >= b.right -> { p.moveTo(size.width, ay - a); p.lineTo(size.width + a, ay); p.lineTo(size.width, ay + a) }
                        anchor.bottom <= b.top -> { p.moveTo(ax - a, 0f); p.lineTo(ax, -a); p.lineTo(ax + a, 0f) }
                        anchor.top >= b.bottom -> { p.moveTo(ax - a, size.height); p.lineTo(ax, size.height + a); p.lineTo(ax + a, size.height) }
                        else -> return@Canvas
                    }
                    drawPath(p, c.panel)
                    drawPath(p, c.panelBorder, style = Stroke(1.dp.toPx()))
                }
            }
        }
    }
}

/** Collects the rows of a [Menu]. */
class MenuScope internal constructor() {
    internal sealed interface Entry
    internal class Item(val icon: ImageVector?, val label: String, val enabled: Boolean, val onClick: () -> Unit) : Entry
    internal object Divider : Entry

    internal val entries = mutableListOf<Entry>()

    fun item(icon: ImageVector?, label: String, enabled: Boolean = true, onClick: () -> Unit) {
        entries += Item(icon, label, enabled, onClick)
    }

    fun divider() {
        entries += Divider
    }
}

/** Fresco menu (as in "Layer actions"): optional bold title, 40 dp icon rows, divider lines. */
@Composable
fun Menu(title: String?, modifier: Modifier = Modifier, content: MenuScope.() -> Unit) {
    val c = Fresco.colors
    val scope = MenuScope().apply(content)
    Column(modifier.width(IntrinsicSize.Max).widthIn(min = 200.dp).padding(vertical = 8.dp)) {
        if (title != null) {
            FrescoText(title, Modifier.padding(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 8.dp),
                style = Fresco.type.row.copy(fontWeight = FontWeight.SemiBold))
        }
        scope.entries.forEach { e ->
            when (e) {
                is MenuScope.Item -> Row(
                    Modifier.fillMaxWidth().height(FrescoMetrics.menuRow)
                        .clickable(enabled = e.enabled, interactionSource = null, indication = null, role = Role.Button, onClick = e.onClick)
                        .padding(horizontal = 16.dp).alpha(if (e.enabled) 1f else 0.4f),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (e.icon != null) {
                        FrescoIcon(e.icon, null, size = 16.dp)
                        Spacer(Modifier.width(14.dp))
                    }
                    FrescoText(e.label)
                }
                MenuScope.Divider -> Box(Modifier.padding(horizontal = 16.dp, vertical = 4.dp).fillMaxWidth().height(1.dp).background(c.panelBorder))
            }
        }
    }
}
