package pesto.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.FrescoText
import pesto.ui.kit.IconButton
import pesto.ui.kit.PanelShape
import pesto.ui.kit.frescoSurface
import pesto.ui.theme.Fresco

/** One settings tab: its name in the left list and its page. */
class SettingsTab(val title: String, val content: @Composable () -> Unit)

/** App settings dialog: tab list on the left, the selected tab on the right. */
@Composable
fun SettingsScreen(tabs: List<SettingsTab>, onClose: () -> Unit) {
    var selected by remember { mutableIntStateOf(0) }
    Box(
        Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.5f))
            .clickable(interactionSource = null, indication = null, onClick = onClose),
        contentAlignment = Alignment.Center,
    ) {
        Row(
            Modifier.widthIn(max = 880.dp).fillMaxWidth(0.9f).fillMaxHeight(0.85f).frescoSurface()
                .clickable(interactionSource = null, indication = null) {},
        ) {
            Column(Modifier.width(200.dp).fillMaxHeight().background(Fresco.colors.chrome, PanelShape).padding(vertical = 16.dp)) {
                FrescoText("Settings", Modifier.padding(horizontal = 16.dp, vertical = 8.dp), style = Fresco.type.title)
                tabs.forEachIndexed { i, t ->
                    Box(
                        Modifier.fillMaxWidth().height(40.dp)
                            .background(if (i == selected) Fresco.colors.selectedTile else Color.Transparent)
                            .clickable(interactionSource = null, indication = null, role = Role.Tab) { selected = i }
                            .padding(horizontal = 16.dp),
                        contentAlignment = Alignment.CenterStart,
                    ) { FrescoText(t.title, color = if (i == selected) Fresco.colors.text else Fresco.colors.textDim) }
                }
            }
            Box(Modifier.weight(1f).fillMaxHeight()) {
                tabs.getOrNull(selected)?.content?.invoke()
                IconButton(FrescoIcons.Close, "Close settings", onClose, Modifier.align(Alignment.TopEnd).padding(8.dp))
            }
        }
    }
}
