package pesto.ui.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import pesto.state.EditorState
import pesto.state.FrescoTool
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.FloatingPanel
import pesto.ui.kit.IconButton
import pesto.ui.kit.ToastStyle
import pesto.ui.kit.Well
import pesto.ui.theme.FrescoMetrics
import kotlin.math.roundToInt

/** Offset of the strip inside the workspace (window x 58, 9 dp below the top bar in the capture). */
val OptionsStripDefault = DpOffset(10.dp, 9.dp)

/**
 * Fresco's floating tool-options strip. For brushes: colour, size, flow, smoothing wells, Paint
 * Inside and Brush settings. Placed inside the full workspace area; draggable by its handle.
 */
@Composable
fun OptionsStrip(state: EditorState, ui: UiState) {
    val anchors = remember { HashMap<String, Rect>() }
    fun Modifier.anchor(key: String) = onGloballyPositioned { anchors[key] = it.boundsInWindow() }
    FloatingPanel(
        "options-strip", title = null, defaultOffset = OptionsStripDefault, positions = ui.positions,
        modifier = Modifier.width(FrescoMetrics.strip).testTag("options-strip"), handleWidth = 20.dp,
    ) {
        Column(
            Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 8.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            val tool = state.frescoTool
            if (tool != FrescoTool.Eraser && tool != FrescoTool.MoveTransform && tool != FrescoTool.Selection) {
                ColorChip(state.color, 30.dp, Modifier.anchor("color"), "Brush color") {
                    ui.toggle(Popover.Color, anchors["color"] ?: Rect.Zero)
                }
            }
            if (tool == FrescoTool.PixelBrush || tool == FrescoTool.Eraser || tool == FrescoTool.VectorBrush) {
                val s = state.current
                Well("${s.size.roundToInt()}", null, s.size, 1f..1000f, state::setSize,
                    onOpen = { ui.toggle(Popover.SizeWell, anchors["size"] ?: Rect.Zero) },
                    modifier = Modifier.anchor("size"), dpPerUnit = 1f)
                // Flow is a pixel-stamp control; vector strokes are solid ribbons with opacity.
                if (tool != FrescoTool.VectorBrush) {
                    Well("", null, s.flow * 100f, 1f..100f, { state.setFlow(it / 100f) },
                        onOpen = { ui.toggle(Popover.FlowWell, anchors["flow"] ?: Rect.Zero) },
                        modifier = Modifier.anchor("flow").semanticsLabel("Flow"),
                        preview = { FlowPreview() })
                }
                Well("", FrescoIcons.Smoothing, s.smoothing, 0f..100f, state::setSmoothing,
                    onOpen = { ui.toggle(Popover.SmoothingWell, anchors["smoothing"] ?: Rect.Zero) },
                    modifier = Modifier.anchor("smoothing"))
                // Paint Inside and the pixel Brush settings panel don't apply to vector strokes.
                if (tool != FrescoTool.VectorBrush) {
                    IconButton(FrescoIcons.PaintInside, "Paint inside", {
                        val on = state.togglePaintInside()
                        ui.toasts.show(if (on) "Paint inside on" else "Paint inside off", ToastStyle.Blue)
                    }, selected = state.paintInside, size = 32.dp)
                    IconButton(FrescoIcons.BrushSettings, "Brush settings", { ui.close(); ui.brushSettingsOpen = !ui.brushSettingsOpen },
                        selected = ui.brushSettingsOpen, size = 32.dp)
                }
            }
            if (tool == FrescoTool.Selection) {
                // Shape, then how it combines (the Touch Shortcut overrides this while held).
                for (k in pesto.state.SelectionKind.entries) {
                    val icon = when (k) {
                        pesto.state.SelectionKind.Lasso -> FrescoIcons.Lasso
                        pesto.state.SelectionKind.Rectangle -> FrescoIcons.SelectRectangle
                        pesto.state.SelectionKind.Ellipse -> FrescoIcons.SelectEllipse
                        pesto.state.SelectionKind.Polygon -> FrescoIcons.SelectPolygon
                        pesto.state.SelectionKind.MagicWand -> FrescoIcons.MagicWand
                    }
                    IconButton(icon, k.label, { state.cancelSelectionDraft(); state.selectionKind = k }, selected = state.selectionKind == k, size = 32.dp)
                }
                Box(Modifier.width(24.dp).height(1.dp).background(Color(0xFF4A4A4A)))
                for (c in pesto.state.SelectionCombine.entries) {
                    val (icon, label) = when (c) {
                        pesto.state.SelectionCombine.Replace -> FrescoIcons.SelectRectangle to "New selection"
                        pesto.state.SelectionCombine.Add -> FrescoIcons.Plus to "Add to selection"
                        pesto.state.SelectionCombine.Subtract -> FrescoIcons.Minus to "Subtract from selection"
                    }
                    IconButton(icon, label, { state.selectionCombine = c }, selected = state.selectionCombine == c, size = 32.dp)
                }
                Box(Modifier.width(24.dp).height(1.dp).background(Color(0xFF4A4A4A)))
                if (state.selectionKind == pesto.state.SelectionKind.MagicWand) {
                    Well("${state.wandTolerance.roundToInt()}", null, state.wandTolerance, 0f..100f, { state.wandTolerance = it },
                        onOpen = { ui.toggle(Popover.WandTolerance, anchors["tolerance"] ?: Rect.Zero) },
                        modifier = Modifier.anchor("tolerance").semanticsLabel("Tolerance"))
                    IconButton(FrescoIcons.Layers, "Sample all layers", { state.wandAllLayers = !state.wandAllLayers },
                        selected = state.wandAllLayers, size = 32.dp)
                    Box(Modifier.width(24.dp).height(1.dp).background(Color(0xFF4A4A4A)))
                }
                IconButton(FrescoIcons.SelectAll, "Select all", { state.selectAll() }, size = 32.dp)
            }
        }
    }
}

/** Fresco's flow well: a white-framed checkerboard square, as captured. */
@Composable
private fun FlowPreview() {
    Canvas(Modifier.size(30.dp)) {
        val inset = 3.dp.toPx()
        val cell = (size.width - inset * 2) / 4
        for (y in 0 until 4) for (x in 0 until 4) {
            drawRect(if ((x + y) % 2 == 0) Color(0xFF4A4A4A) else Color(0xFF5A5A5A), Offset(inset + x * cell, inset + y * cell), Size(cell, cell))
        }
        drawRoundRect(Color(0xFFEDEDED), style = Stroke(3.dp.toPx()), cornerRadius = CornerRadius(3.dp.toPx()))
    }
}
