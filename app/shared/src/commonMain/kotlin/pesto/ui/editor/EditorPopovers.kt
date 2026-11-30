package pesto.ui.editor

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import pesto.state.EditorState
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.FrescoText
import pesto.ui.kit.Menu
import pesto.ui.kit.PillButton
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
        Popover.FrameActions, Popover.MotionSettings, Popover.Feather -> PopoverSide.Top
        else -> PopoverSide.Right
    }
    PopoverBox(ui.popoverAnchor, side, onDismiss = ui::close) {
        when (p) {
            Popover.Brushes -> BrushesPanel(state, onSelected = ui::close, onAddBrushes = { ui.close(); onAddBrushes() })
            Popover.Color -> ColorPanel(state, paper = ui.paperColor)
            Popover.SizeWell -> WellSlider("Brush size", state.current.size, 1f..1000f, 1f, { "${it.roundToInt()} px" }, state::setSize)
            Popover.FlowWell -> WellSlider("Flow", state.current.flow * 100f, 1f..100f, 1f, { "${it.roundToInt()}%" }) { state.setFlow(it / 100f) }
            Popover.SmoothingWell -> WellSlider("Smoothing", state.current.smoothing, 0f..100f, 1f, { "${it.roundToInt()}" }, state::setSmoothing)
            Popover.LayerActions -> LayerActionsMenu(state, ui)
            Popover.AddLayer -> AddLayerMenu(state, ui)
            Popover.FrameActions -> FrameActionsMenu(state, ui)
            Popover.WandTolerance -> WellSlider("Tolerance", state.wandTolerance, 0f..100f, 1f, { "${it.roundToInt()}%" }) { state.wandTolerance = it }
            Popover.Feather -> FeatherContent(state, ui)
            Popover.MotionSettings -> MotionSettingsContent(state)
            else -> {}
        }
    }
}

/** Selection bar Feather: radius slider and Apply. */
@Composable
private fun FeatherContent(state: EditorState, ui: UiState) {
    var radius by remember { mutableStateOf(10f) }
    Column(Modifier.width(260.dp).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        SliderRow("Feather", radius, 1f..100f, 1f, default = 10f, format = { "${it.roundToInt()} px" }, onChange = { radius = it })
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            PillButton("Apply", primary = true) {
                state.featherSelection(radius)
                ui.close()
            }
        }
    }
}

/** Add layer's sub-menu: Fresco's layer kinds the engine can create. */
@Composable
private fun AddLayerMenu(state: EditorState, ui: UiState) {
    fun act(f: () -> Unit) = { f(); ui.close() }
    Menu("Add layer") {
        item(FrescoIcons.AddLayer, "Pixel layer", onClick = act(state::addLayer))
        item(FrescoIcons.VectorBrush, "Vector layer", onClick = act(state::addVectorLayer))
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
        item(FrescoIcons.Trash, "Delete layer", active != null && state.canDeleteLayer(active.id),
            act { active?.let { state.deleteLayer(it.id) } })
        divider()
        item(FrescoIcons.Paste, "Paste from clipboard", state.hasLayerClipboard, act(state::pasteLayer))
        item(FrescoIcons.SelectMultiple, "Select multiple", state.layers.size > 1, act {
            ui.thumbnailsVisible = true
            state.startSelectMultiple()
        })
        item(FrescoIcons.Duplicate, "Duplicate layer", active?.isGroup == false, act { active?.let { state.duplicateLayer(it.id) } })
        item(FrescoIcons.Copy, "Copy layer", active?.isGroup == false, act { active?.let { state.copyLayer(it.id) } })
        item(FrescoIcons.Cut, "Cut layer", active?.isGroup == false, act { active?.let { state.cutLayer(it.id) } })
        divider()
        if (active?.hasMask == true) {
            item(FrescoIcons.Mask, if (active.maskEnabled) "Disable mask" else "Enable mask", onClick = act { state.setMaskEnabled(active.id, !active.maskEnabled) })
            item(FrescoIcons.Mask, "Apply mask", onClick = act { state.applyMask(active.id) })
            item(FrescoIcons.Trash, "Delete mask", onClick = act { state.deleteMask(active.id) })
        } else {
            item(FrescoIcons.Mask, "Create empty mask", active?.isGroup == false, act { active?.let { state.createMask(it.id, fromContents = false) } })
            item(FrescoIcons.Mask, "Mask layer contents", active?.isGroup == false, act { active?.let { state.createMask(it.id, fromContents = true) } })
        }
        item(FrescoIcons.ChevronDown, if (active?.clipped == true) "Release clipping mask" else "Create clipping mask", active != null,
            act { active?.let { state.setClipped(it.id, !it.clipped) } })
        item(FrescoIcons.Lock, if (active?.locked == true) "Unlock layer" else "Lock layer", active != null,
            act { active?.let { state.toggleLock(it.id) } })
        item(FrescoIcons.Trash, "Clear layer", active?.isGroup == false, act { active?.let { state.clearLayer(it.id) } })
        divider()
        if (active?.isGroup == true) item(FrescoIcons.Layers, "Ungroup", onClick = act { state.ungroup(active.id) })
        else item(FrescoIcons.Layers, "Group layer", active != null, act { active?.let { state.group(listOf(it.id)) } })
        item(FrescoIcons.ConvertPixel, "Convert to pixel layer", active?.kind == "Vector",
            act { active?.let { state.convertToPixel(it.id) } })
        // Merge down needs a pixel layer directly below in the same group.
        val idx = state.layers.indexOfFirst { it.id == active?.id }
        val below = state.layers.getOrNull(idx - 1)
        item(FrescoIcons.MergeDown, "Merge down",
            active != null && !active.isGroup && below != null && !below.isGroup && below.parent == active.parent,
            act { active?.let { state.mergeDown(it.id) } })
    }
}
