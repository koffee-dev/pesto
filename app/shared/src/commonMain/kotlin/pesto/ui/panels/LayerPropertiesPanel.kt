package pesto.ui.panels

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.Alignment
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.ImeAction
import pesto.ui.kit.PanelShape
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import pesto.engine.EngineBlendModes
import pesto.state.EditorState
import pesto.ui.kit.Dropdown
import pesto.ui.kit.FrescoText
import pesto.ui.kit.SidePanel
import pesto.ui.kit.SliderRow
import pesto.ui.theme.Fresco
import kotlin.math.roundToInt

/** Fresco's blend modes in menu order (display names; engine names in [EngineBlendModes]). */
val FrescoBlendModes = listOf(
    "Normal", "Multiply", "Darken", "Color burn", "Linear burn", "Lighten", "Screen", "Color dodge",
    "Linear dodge (Add)", "Overlay", "Soft light", "Hard light", "Vivid light", "Linear light", "Pin light",
    "Hard mix", "Difference", "Exclusion", "Subtract", "Divide", "Hue", "Saturation", "Color", "Luminosity",
)

/** Fresco's Layer properties side panel: name, blend mode, layer opacity. */
@Composable
fun LayerPropertiesPanel(state: EditorState, modifier: Modifier = Modifier) {
    val layer = state.layers.firstOrNull { it.id == state.activeLayer }
    SidePanel("Layer properties", modifier) {
        if (layer == null) return@SidePanel
        Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            LayerNameField(layer.name) { state.renameLayer(layer.id, it) }
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                FrescoText("Blend mode", style = Fresco.type.label)
                Dropdown(FrescoBlendModes, EngineBlendModes.indexOf(layer.blend).coerceAtLeast(0), { state.setBlend(layer.id, EngineBlendModes[it]) })
            }
            var opacity by remember(layer.id, layer.opacity) { mutableFloatStateOf(layer.opacity * 100f) }
            SliderRow(
                "Layer opacity", opacity, 0f..100f, step = 1f, default = 100f,
                format = { "${it.roundToInt()}" },
                onChange = { opacity = it },
                onCommit = { state.setLayerOpacity(layer.id, it / 100f) },
            )
        }
    }
}

@Composable
private fun LayerNameField(name: String, onRename: (String) -> Unit) {
    var text by remember(name) { mutableStateOf(name) }
    val c = Fresco.colors
    BasicTextField(
        text, { text = it },
        Modifier.fillMaxWidth().testTag("layer-name").onFocusChanged { if (!it.isFocused && text != name) onRename(text) },
        textStyle = Fresco.type.row.copy(color = c.text),
        singleLine = true,
        cursorBrush = SolidColor(c.accent),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { onRename(text) }),
        decorationBox = { inner ->
            Box(Modifier.fillMaxWidth().height(32.dp).background(c.field, PanelShape).border(1.dp, c.panelBorder, PanelShape).padding(horizontal = 10.dp),
                contentAlignment = Alignment.CenterStart) { inner() }
        },
    )
}
