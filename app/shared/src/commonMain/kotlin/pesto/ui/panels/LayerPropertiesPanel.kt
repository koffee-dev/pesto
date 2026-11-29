package pesto.ui.panels

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import pesto.state.EditorState
import pesto.ui.kit.Dropdown
import pesto.ui.kit.FrescoText
import pesto.ui.kit.SidePanel
import pesto.ui.kit.SliderRow
import pesto.ui.theme.Fresco
import kotlin.math.roundToInt

/** Fresco's blend modes in menu order; only Normal is available until the blend-mode project. */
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
            FrescoText(layer.name, style = Fresco.type.row)
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                FrescoText("Blend mode", style = Fresco.type.label)
                Dropdown(FrescoBlendModes, FrescoBlendModes.indexOf(layer.blend).coerceAtLeast(0), {}, enabled = { it == 0 })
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
