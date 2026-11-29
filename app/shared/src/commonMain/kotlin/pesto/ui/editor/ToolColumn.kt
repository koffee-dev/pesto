package pesto.ui.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import pesto.state.EditorState
import pesto.state.FrescoTool
import pesto.state.Hsva
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.ToolButton
import pesto.ui.theme.Fresco
import pesto.ui.theme.FrescoMetrics

fun FrescoTool.icon(): ImageVector = when (this) {
    FrescoTool.PixelBrush -> FrescoIcons.PixelBrush
    FrescoTool.LiveBrush -> FrescoIcons.LiveBrush
    FrescoTool.VectorBrush -> FrescoIcons.VectorBrush
    FrescoTool.Eraser -> FrescoIcons.Eraser
    FrescoTool.Smudge -> FrescoIcons.Smudge
    FrescoTool.MoveTransform -> FrescoIcons.MoveTransform
    FrescoTool.Selection -> FrescoIcons.Lasso
    FrescoTool.Fill -> FrescoIcons.Fill
    FrescoTool.Shapes -> FrescoIcons.Shapes
    FrescoTool.Type -> FrescoIcons.Type
    FrescoTool.Eyedropper -> FrescoIcons.Eyedropper
    FrescoTool.PlaceImage -> FrescoIcons.PlaceImage
    FrescoTool.Color -> FrescoIcons.Size
}

fun Hsva.toColor(): Color {
    val (r, g, b) = rgb()
    return Color(r, g, b, a)
}

/** Popover a tool's sub-menu opens (tap on the selected tool, or long-press). */
private fun FrescoTool.submenu(): Popover? = when (this) {
    FrescoTool.PixelBrush, FrescoTool.Eraser, FrescoTool.VectorBrush -> Popover.Brushes
    else -> null
}

/**
 * Fresco's left tool column: 13 entries at 48 dp pitch, the first centred 32 dp below the top bar,
 * the colour chip last. Scrolls when the window is too short.
 */
@Composable
fun ToolColumn(state: EditorState, ui: UiState, modifier: Modifier = Modifier) {
    val bounds = remember { HashMap<FrescoTool, Rect>() }
    Column(
        modifier.width(FrescoMetrics.column).fillMaxHeight().background(Fresco.colors.chrome)
            .verticalScroll(rememberScrollState()).padding(top = 8.dp, bottom = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        for (t in FrescoTool.entries) {
            Box(
                Modifier.size(FrescoMetrics.column, FrescoMetrics.toolPitch).onGloballyPositioned { bounds[t] = it.boundsInWindow() },
                contentAlignment = Alignment.Center,
            ) {
                if (t == FrescoTool.Color) {
                    ColorChip(state.color, 32.dp, Modifier, "Color") { ui.toggle(Popover.Color, bounds[t] ?: Rect.Zero) }
                } else {
                    ToolButton(
                        t.icon(), t.label, selected = state.frescoTool == t, hasSubmenu = t.hasSubmenu,
                        onTap = {
                            val sub = t.submenu()
                            when {
                                !t.built -> ui.notBuilt(t.label)
                                state.frescoTool == t && sub != null -> ui.toggle(sub, bounds[t] ?: Rect.Zero)
                                else -> { state.selectFrescoTool(t); ui.close() }
                            }
                        },
                        onLongPress = {
                            val sub = t.submenu()
                            if (!t.built) ui.notBuilt(t.label)
                            else if (sub != null) { state.selectFrescoTool(t); ui.toggle(sub, bounds[t] ?: Rect.Zero) }
                        },
                    )
                }
            }
        }
    }
}

/** Fresco's colour chip: the current colour in a circle with a blue ring. */
@Composable
fun ColorChip(color: Hsva, diameter: Dp, modifier: Modifier, description: String, onClick: () -> Unit) {
    val fill = color.toColor()
    val ring = Color(0xFF378EF0)
    Canvas(
        modifier.size(diameter)
            .semantics { contentDescription = description }
            .combinedClickable(interactionSource = null, indication = null, role = Role.Button, onClick = onClick),
    ) {
        val r = size.minDimension / 2
        drawCircle(fill.copy(alpha = 1f), r - 2.dp.toPx())
        drawCircle(ring, r - 1.dp.toPx(), style = Stroke(2.dp.toPx()))
    }
}
