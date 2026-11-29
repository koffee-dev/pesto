package pesto.ui.editor

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import pesto.state.EditorState
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.IconButton
import pesto.ui.theme.Fresco
import pesto.ui.theme.FrescoMetrics

/** Taskbar buttons are 40 dp at a 44 dp pitch. */
private val Gap = 4.dp
private const val MIDDLE_BUTTONS = 5
val TaskbarMiddleGroupHeight: Dp = 40.dp * MIDDLE_BUTTONS + Gap * (MIDDLE_BUTTONS - 1)

/**
 * Fresco's right taskbar. Top group: Layers, Layer properties, Precision. Middle group (centred):
 * Add layer, Visibility, Mask, Adjustments, More. Bottom: Motion, Drawing aids.
 */
@Composable
fun Taskbar(state: EditorState, ui: UiState, modifier: Modifier = Modifier) {
    val anchors = remember { HashMap<String, Rect>() }
    fun Modifier.anchor(key: String) = onGloballyPositioned { anchors[key] = it.boundsInWindow() }
    val active = state.layers.firstOrNull { it.id == state.activeLayer }
    Row(modifier.width(FrescoMetrics.taskbar).fillMaxHeight()) {
        Box(Modifier.width(1.dp).fillMaxHeight().background(Color(0xFF2B2B2B)))
        Box(Modifier.weight(1f).fillMaxHeight().background(Fresco.colors.chrome)) {
            Column(Modifier.align(Alignment.TopCenter).padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(Gap)) {
                // Fresco's Layers button shows/hides the floating layer strip (the only layers UI
                // in Fresco 5.7 Windows); its selected state follows the strip, as captured.
                IconButton(FrescoIcons.Layers, "Layers", { ui.thumbnailsVisible = !ui.thumbnailsVisible },
                    selected = ui.thumbnailsVisible)
                IconButton(FrescoIcons.LayerProperties, "Layer properties", { ui.toggleSide(SidePanel.LayerProperties) },
                    selected = ui.sidePanel == SidePanel.LayerProperties)
                IconButton(FrescoIcons.Precision, "Precision", { ui.notBuilt("Precision") })
            }
            Column(Modifier.align(Alignment.Center), verticalArrangement = Arrangement.spacedBy(Gap)) {
                IconButton(FrescoIcons.AddLayer, "Add layer", state::addLayer, hasSubmenu = true,
                    onLongPress = { ui.toggle(Popover.AddLayer, anchors["add"] ?: Rect.Zero) },
                    modifier = Modifier.anchor("add"))
                IconButton(if (active?.visible == false) FrescoIcons.EyeOff else FrescoIcons.Eye, "Visibility",
                    { active?.let { state.toggleVisible(it.id) } })
                IconButton(FrescoIcons.Mask, "Mask", { ui.notBuilt("Layer masks") })
                IconButton(FrescoIcons.Adjustments, "Adjustments", { ui.notBuilt("Adjustments") })
                IconButton(FrescoIcons.More, "More", { ui.toggle(Popover.LayerActions, anchors["more"] ?: Rect.Zero) },
                    Modifier.anchor("more"))
            }
            Column(Modifier.align(Alignment.BottomCenter).padding(bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(Gap)) {
                IconButton(FrescoIcons.Motion, "Motion", { state.toggleMotion() }, selected = state.motionEnabled)
                IconButton(FrescoIcons.Ruler, "Drawing aids", { ui.notBuilt("Drawing aids") }, hasSubmenu = true)
            }
        }
    }
}
