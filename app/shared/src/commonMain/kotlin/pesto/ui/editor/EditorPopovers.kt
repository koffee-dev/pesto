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
import pesto.state.Tool
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.FrescoText
import pesto.ui.kit.Menu
import pesto.ui.kit.Popover as PopoverBox
import pesto.ui.kit.PopoverSide
import pesto.ui.kit.SliderRow
import pesto.ui.theme.Fresco
import kotlin.math.roundToInt

/** Renders whichever transient popover [ui] has open, anchored to its control. */
@Composable
fun EditorPopovers(state: EditorState, ui: UiState) {
    val p = ui.popover ?: return
    val side = when (p) {
        Popover.LayerActions, Popover.AddLayer -> PopoverSide.Left
        else -> PopoverSide.Right
    }
    PopoverBox(ui.popoverAnchor, side, onDismiss = ui::close) {
        when (p) {
            Popover.Brushes -> BrushList(state, ui)
            Popover.Color -> ColorSliders(state)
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
 * Brush list for the brush and eraser tools, grouped by category. Stage-2 Task 8 replaces it with
 * Fresco's full Brushes panel (cards, previews, favourites).
 */
@Composable
private fun BrushList(state: EditorState, ui: UiState) {
    val erasing = state.tool == Tool.Eraser
    val brushes = state.brushes.filter { (it.category == "Erasers") == erasing }
    Column(Modifier.width(280.dp).heightIn(max = 560.dp).verticalScroll(rememberScrollState()).padding(vertical = 12.dp)) {
        FrescoText("Brushes", Modifier.padding(horizontal = 16.dp, vertical = 4.dp), style = Fresco.type.title)
        for ((category, list) in brushes.groupBy { it.category }) {
            FrescoText(category.uppercase(), Modifier.padding(start = 16.dp, top = 12.dp, bottom = 4.dp), style = Fresco.type.secondary)
            for (b in list) {
                val selected = b.id == state.activeBrushId
                Box(
                    Modifier.fillMaxWidth().height(36.dp)
                        .clickable(interactionSource = null, indication = null, role = Role.Button) { state.selectBrush(b.id); ui.close() }
                        .padding(horizontal = 16.dp),
                    contentAlignment = Alignment.CenterStart,
                ) { FrescoText(b.name, color = if (selected) Fresco.colors.accent else Fresco.colors.text) }
            }
        }
    }
}

/** HSB and opacity sliders; stage-2 Task 10 replaces them with Fresco's Color panel. */
@Composable
private fun ColorSliders(state: EditorState) {
    val c = state.color
    Column(Modifier.width(260.dp).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            FrescoText("Color", Modifier.weight(1f), style = Fresco.type.title)
            Box(Modifier.size(28.dp).background(c.toColor(), CircleShape))
        }
        SliderRow("Hue", c.h, 0f..360f, 1f, 0f, { "${it.roundToInt()}°" }, { state.setColor(c.copy(h = it)) })
        SliderRow("Saturation", c.s * 100f, 0f..100f, 1f, 0f, { "${it.roundToInt()}%" }, { state.setColor(c.copy(s = it / 100f)) })
        SliderRow("Brightness", c.v * 100f, 0f..100f, 1f, 0f, { "${it.roundToInt()}%" }, { state.setColor(c.copy(v = it / 100f)) })
        SliderRow("Opacity", c.a * 100f, 0f..100f, 1f, 100f, { "${it.roundToInt()}%" }, { state.setColor(c.copy(a = it / 100f)) })
    }
}

/**
 * Fresco's Layer actions menu, in Fresco's order. Entries without engine support are disabled
 * until their task lands (Duplicate/Merge down: stage-2 Task 11).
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
        item(FrescoIcons.HideOthers, "Hide all other layers", enabled = false) {}
        item(FrescoIcons.Trash, "Delete layer", state.layers.size > 1, act { active?.let { state.deleteLayer(it.id) } })
        divider()
        item(FrescoIcons.Paste, "Paste from clipboard", enabled = false) {}
        item(FrescoIcons.SelectMultiple, "Select multiple", enabled = false) {}
        item(FrescoIcons.Duplicate, "Duplicate layer", enabled = false) {}
        item(FrescoIcons.Copy, "Copy layer", enabled = false) {}
        item(FrescoIcons.Cut, "Cut layer", enabled = false) {}
        divider()
        item(FrescoIcons.Lock, if (active?.locked == true) "Unlock layer" else "Lock layer", active != null,
            act { active?.let { state.toggleLock(it.id) } })
        item(FrescoIcons.Trash, "Clear layer", active != null, act { active?.let { state.clearLayer(it.id) } })
        divider()
        item(FrescoIcons.ConvertPixel, "Convert to pixel layer", enabled = false) {}
        item(FrescoIcons.MergeDown, "Merge down", enabled = false) {}
    }
}
