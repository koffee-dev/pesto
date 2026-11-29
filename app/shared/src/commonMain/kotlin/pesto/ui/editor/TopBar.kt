package pesto.ui.editor

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import pesto.state.EditorState
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.FrescoIcon
import pesto.ui.kit.FrescoText
import pesto.ui.kit.IconButton
import pesto.ui.theme.Fresco
import pesto.ui.theme.FrescoMetrics

/** Right-hand buttons: 40 dp targets at Fresco's ~47.5 dp pitch, the last centred 23 dp from the edge. */
private val RightPitchGap = 7.5.dp
private const val RIGHT_BUTTONS = 6
private val RightGroupWidth = 40.dp * RIGHT_BUTTONS + RightPitchGap * (RIGHT_BUTTONS - 1) + 3.dp

/**
 * Fresco's top bar: back to home; centred title (with `*` when unsaved), document-settings chevron
 * and zoom chip; Undo, Redo, Help, Share, Settings, Full screen on the right.
 */
@Composable
fun TopBar(
    state: EditorState,
    ui: UiState,
    documentName: String,
    onHome: () -> Unit,
    onSettings: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = Fresco.colors
    Box(modifier.fillMaxWidth().height(FrescoMetrics.topBar).background(c.chrome)) {
        IconButton(FrescoIcons.Back, "Back", onHome, Modifier.align(Alignment.CenterStart).padding(start = 2.dp))

        // Centred on the window like Fresco; symmetric insets keep it clear of both button groups.
        Box(
            Modifier.fillMaxSize().padding(horizontal = RightGroupWidth + 12.dp),
            contentAlignment = Alignment.Center,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                FrescoText(
                    documentName + if (state.unsaved) "*" else "",
                    Modifier.weight(1f, fill = false).testTag("doc-title"),
                    style = Fresco.type.row.copy(fontSize = 15.sp),
                )
                Box(
                    Modifier.padding(start = 10.dp).size(24.dp)
                        .clickable(interactionSource = null, indication = null, role = Role.Button, onClickLabel = "Document settings") {
                            ui.notBuilt("Document settings")
                        },
                    contentAlignment = Alignment.Center,
                ) { FrescoIcon(FrescoIcons.ChevronDown, "Document settings", size = 14.dp) }
                Box(
                    Modifier.padding(start = 12.dp).height(24.dp).widthIn(min = 52.dp)
                        .background(c.chip, RoundedCornerShape(2.dp)).padding(horizontal = 8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    FrescoText("${state.zoomPercent}%", style = Fresco.type.value.copy(fontSize = 12.sp), color = c.text)
                }
            }
        }

        Row(
            Modifier.align(Alignment.CenterEnd).padding(end = 3.dp),
            horizontalArrangement = Arrangement.spacedBy(RightPitchGap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(FrescoIcons.Undo, "Undo", state::undo, enabled = state.canUndo)
            IconButton(FrescoIcons.Redo, "Redo", state::redo, enabled = state.canRedo)
            IconButton(FrescoIcons.Help, "Help", { ui.notBuilt("Help") })
            IconButton(FrescoIcons.Share, "Share", { ui.notBuilt("Share and export") })
            IconButton(FrescoIcons.Settings, "Settings", onSettings)
            IconButton(FrescoIcons.FullScreen, "Full screen", { ui.close(); ui.fullScreen = true })
        }
    }
}

/** Small button shown in full screen to bring the chrome back (Fresco keeps one in the top-right). */
@Composable
fun ExitFullScreenButton(ui: UiState, modifier: Modifier = Modifier) {
    IconButton(FrescoIcons.FullScreen, "Exit full screen", { ui.fullScreen = false },
        modifier.background(Fresco.colors.chrome.copy(alpha = 0.85f), RoundedCornerShape(4.dp)))
}
