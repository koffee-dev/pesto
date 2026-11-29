package pesto.ui.editor

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import pesto.state.EditorState
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.FrescoText
import pesto.ui.kit.Menu
import pesto.ui.kit.Popover as PopoverBox
import pesto.ui.kit.PopoverSide
import pesto.ui.kit.SliderRow
import pesto.ui.panels.BrushesPanel
import pesto.ui.panels.ColorPanel
import pesto.ui.theme.Fresco
import kotlin.math.roundToInt

/** Renders whichever transient popover [ui] has open, anchored to its control. */
@Composable
fun EditorPopovers(state: EditorState, ui: UiState, onAddBrushes: () -> Unit) {
    val p = ui.popover ?: return
    val side = when (p) {
        Popover.LayerActions, Popover.AddLayer -> PopoverSide.Left
        else -> PopoverSide.Right
    }
    PopoverBox(ui.popoverAnchor, side, onDismiss = ui::close) {
        when (p) {
            Popover.Brushes -> BrushesPanel(state, onSelected = ui::close, onAddBrushes = { ui.close(); onAddBrushes() })
            Popover.Color -> ColorPanel(state)
            Popover.SizeWell -> WellSlider("Brush size", state.current.size, 1f..1000f, 1f, { "${it.roundToInt()} px" }, state::setSize)
            Popover.FlowWell -> WellSlider("Flow", state.current.flow * 100f, 1f..100f, 1f, { "${it.roundToInt()}%" }) { state.setFlow(it / 100f) }
            Popover.SmoothingWell -> WellSlider("Smoothing", state.current.smoothing, 0f..100f, 1f, { "${it.roundToInt()}" }, state::setSmoothing)
            Popover.LayerActions -> LayerActionsMenu(state, ui)
            else -> {}
        }
    }
}

@Composable
private fun WellSlider(title: String, value: Float, range: ClosedFloatingPointRange<Float>, step: Float, format: (Float) -> String, onChange: (Float) -> Unit) {
    Column(Modifier.width(240.dp).padding(16.dp)) {
        SliderRow(title, value, range, step, default = value, format = format, onChange = onChange)
    }
}

/**
 * Fresco's Layer actions menu, in Fresco's order. Clipboard, multi-select and layer-type entries
 * are disabled until their features exist.
 */
@Composable
private fun LayerActionsMenu(state: EditorState, ui: UiState) {
    val active = state.layers.firstOrNull { it.id == state.activeLayer }
    fun act(f: () -> Unit) = { f(); ui.close() }
    Menu("Layer actions") {
        item(FrescoIcons.AddLayer, "Add layer", onClick = act(state::addLayer))
        item(if (active?.visible == false) FrescoIcons.Eye else FrescoIcons.EyeOff,
            if (active?.visible == false) "Show layer" else "Hide layer", active != null,
            act { active?.let { state.toggleVisible(it.id) } })
        item(FrescoIcons.HideOthers, "Hide all other layers", active != null && state.layers.size > 1, act { active?.let { state.hideOthers(it.id) } })
        item(FrescoIcons.Trash, "Delete layer", state.layers.size > 1, act { active?.let { state.deleteLayer(it.id) } })
        divider()
        item(FrescoIcons.Paste, "Paste from clipboard", enabled = false) {}
        item(FrescoIcons.SelectMultiple, "Select multiple", enabled = false) {}
        item(FrescoIcons.Duplicate, "Duplicate layer", active != null, act { active?.let { state.duplicateLayer(it.id) } })
        item(FrescoIcons.Copy, "Copy layer", enabled = false) {}
        item(FrescoIcons.Cut, "Cut layer", enabled = false) {}
        divider()
        item(FrescoIcons.Lock, if (active?.locked == true) "Unlock layer" else "Lock layer", active != null,
            act { active?.let { state.toggleLock(it.id) } })
        item(FrescoIcons.Trash, "Clear layer", active != null, act { active?.let { state.clearLayer(it.id) } })
        divider()
        item(FrescoIcons.ConvertPixel, "Convert to pixel layer", enabled = false) {}
        // Engine order is bottom to top: the bottom layer has nothing to merge into.
        item(FrescoIcons.MergeDown, "Merge down", active != null && state.layers.firstOrNull()?.id != active.id,
            act { active?.let { state.mergeDown(it.id) } })
    }
}
