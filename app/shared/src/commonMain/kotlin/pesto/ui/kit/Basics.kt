package pesto.ui.kit

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import pesto.ui.theme.Fresco
import pesto.ui.theme.FrescoMetrics

val PanelShape = RoundedCornerShape(FrescoMetrics.radius)

/** Fresco's floating surface: panel colour, 1 dp border, 4 dp radius, soft shadow. */
@Composable
fun Modifier.frescoSurface(elevation: Dp = 8.dp): Modifier {
    val c = Fresco.colors
    return this.shadow(elevation, PanelShape, clip = false)
        .background(c.panel, PanelShape)
        .border(1.dp, c.panelBorder, PanelShape)
}

@Composable
fun FrescoText(
    text: String,
    modifier: Modifier = Modifier,
    style: TextStyle = Fresco.type.row,
    color: Color = Color.Unspecified,
    maxLines: Int = 1,
) {
    BasicText(
        text, modifier,
        style = if (color != Color.Unspecified) style.copy(color = color) else style,
        maxLines = maxLines, overflow = TextOverflow.Ellipsis,
    )
}

@Composable
fun FrescoIcon(
    icon: ImageVector,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    tint: Color = Fresco.colors.icon,
    size: Dp = FrescoMetrics.icon,
) {
    Image(icon, contentDescription, modifier.size(size), colorFilter = ColorFilter.tint(tint))
}

/** Square icon button without ripple; [selected] gives the raised tile used by the taskbar. */
@Composable
fun IconButton(
    icon: ImageVector,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    selected: Boolean = false,
    hasSubmenu: Boolean = false,
    onLongPress: (() -> Unit)? = null,
    size: Dp = 40.dp,
    iconSize: Dp = 24.dp,
) {
    val c = Fresco.colors
    Box(
        modifier.size(size).clip(PanelShape)
            .background(if (selected) c.selectedTile else Color.Transparent)
            .semantics { this.selected = selected }
            .combinedClickable(
                interactionSource = null, indication = null, enabled = enabled, role = Role.Button,
                onLongClick = onLongPress, onClick = onClick,
            )
            .alpha(if (enabled) 1f else 0.35f),
        contentAlignment = Alignment.Center,
    ) {
        FrescoIcon(icon, contentDescription, tint = if (selected) c.iconSelected else c.icon, size = iconSize)
        if (hasSubmenu) SubmenuTriangle(Modifier.align(Alignment.BottomEnd), if (selected) c.iconSelected else c.icon)
    }
}

/** Left-column tool: blue tile when selected, triangle when the tool has a sub-menu. */
@Composable
fun ToolButton(
    icon: ImageVector,
    contentDescription: String,
    selected: Boolean,
    hasSubmenu: Boolean,
    onTap: () -> Unit,
    onLongPress: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val c = Fresco.colors
    Box(
        modifier.size(40.dp).clip(PanelShape)
            .background(if (selected) c.accent else Color.Transparent)
            .combinedClickable(
                interactionSource = null, indication = null, role = Role.Button,
                onLongClick = onLongPress, onClick = onTap,
            ),
        contentAlignment = Alignment.Center,
    ) {
        FrescoIcon(icon, contentDescription, tint = if (selected) c.iconSelected else c.icon, size = 24.dp)
        if (hasSubmenu) SubmenuTriangle(Modifier.align(Alignment.BottomEnd), if (selected) c.iconSelected else c.icon)
    }
}

@Composable
private fun SubmenuTriangle(modifier: Modifier, color: Color) {
    Canvas(modifier.size(9.dp)) {
        val p = Path().apply {
            moveTo(size.width - 2.dp.toPx(), size.height - 7.dp.toPx())
            lineTo(size.width - 2.dp.toPx(), size.height - 2.dp.toPx())
            lineTo(size.width - 7.dp.toPx(), size.height - 2.dp.toPx())
            close()
        }
        drawPath(p, color)
    }
}
