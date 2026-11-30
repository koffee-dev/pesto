package pesto.ui.editor

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import pesto.input.ViewTransform
import pesto.state.EditorState
import pesto.state.SelectionKind
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.IconButton
import pesto.ui.kit.frescoSurface
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned

private fun path(points: List<Pair<Float, Float>>, view: ViewTransform, close: Boolean): Path? {
    if (points.size < 2) return null
    return Path().apply {
        points.forEachIndexed { i, (x, y) ->
            val (sx, sy) = view.canvasToScreen(x, y)
            if (i == 0) moveTo(sx, sy) else lineTo(sx, sy)
        }
        if (close) close()
    }
}

/** Black-and-white dashes (marching ants when `phase` moves). */
private fun DrawScope.ants(p: Path, phase: Float) {
    val dash = 5.dp.toPx()
    drawPath(p, Color.White, style = Stroke(1.dp.toPx()))
    drawPath(p, Color.Black, style = Stroke(1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(dash, dash), phase * dash * 2)))
}

/** Marching ants around the selection, and the shape being drawn with the Selection tool. */
@Composable
fun SelectionOverlay(state: EditorState, modifier: Modifier = Modifier) {
    // While the selected part is being transformed, the box shows where it goes instead.
    val outline = if (state.transform != null) emptyList() else state.selectionOutline
    val draft = state.selectionDraft
    if (outline.isEmpty() && draft == null) return
    @Suppress("UNUSED_VARIABLE") val version = state.selectionDraftVersion
    val view = state.view
    val phase by rememberInfiniteTransition().animateFloat(0f, 1f, infiniteRepeatable(tween(600, easing = LinearEasing), RepeatMode.Restart))
    Canvas(modifier.testTag("selection-overlay")) {
        for (line in outline) path(line, view, close = true)?.let { ants(it, phase) }
        if (draft != null) {
            val closed = draft.kind == SelectionKind.Rectangle || draft.kind == SelectionKind.Ellipse
            path(draft.preview(), view, closed)?.let { ants(it, 0f) }
            // Polygon corners so the first one (tap it to close) is easy to find.
            if (draft.kind == SelectionKind.Polygon) {
                draft.points.forEachIndexed { i, (x, y) ->
                    val (sx, sy) = view.canvasToScreen(x, y)
                    val r = if (i == 0) 6.dp.toPx() else 3.dp.toPx()
                    drawCircle(Color.White, r, Offset(sx, sy))
                    drawCircle(Color.Black, r, Offset(sx, sy), style = Stroke(1.dp.toPx()))
                }
            }
        }
    }
}

/** Fresco's selection action bar: shown while something is selected. */
@Composable
fun SelectionBar(state: EditorState, ui: UiState, modifier: Modifier = Modifier) {
    if (!state.hasSelection || state.transform != null) return
    var featherAnchor by remember { mutableStateOf(Rect.Zero) }
    Row(
        modifier.frescoSurface().padding(horizontal = 8.dp, vertical = 4.dp).testTag("selection-bar"),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(FrescoIcons.Close, "Deselect", { state.deselect() }, size = 38.dp)
        IconButton(FrescoIcons.InvertSelection, "Invert selection", { state.invertSelection() }, size = 38.dp)
        IconButton(FrescoIcons.Trash, "Clear selection", { state.selectionAction("Clear") }, size = 38.dp)
        IconButton(FrescoIcons.Fill, "Fill selection", { state.selectionAction("Fill") }, size = 38.dp)
        IconButton(FrescoIcons.Copy, "Copy to new layer", { state.selectionAction("Copy") }, size = 38.dp)
        IconButton(FrescoIcons.Cut, "Cut to new layer", { state.selectionAction("Cut") }, size = 38.dp)
        IconButton(FrescoIcons.Mask, "Mask selection", { state.selectionAction("Mask") }, size = 38.dp)
        IconButton(FrescoIcons.Feather, "Feather selection", { ui.toggle(Popover.Feather, featherAnchor) }, size = 38.dp,
            modifier = Modifier.onGloballyPositioned { featherAnchor = it.boundsInWindow() })
        IconButton(FrescoIcons.MoveTransform, "Transform selection", { state.transformSelection() }, size = 38.dp)
    }
}
