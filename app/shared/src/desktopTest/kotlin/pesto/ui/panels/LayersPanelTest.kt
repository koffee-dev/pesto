package pesto.ui.panels

import androidx.compose.foundation.layout.Box
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import pesto.engine.EngineEvent
import pesto.engine.LayerInfo
import pesto.state.EditorState
import pesto.state.RecordingEngine
import pesto.ui.editor.EditorScreen
import pesto.ui.editor.SidePanel
import pesto.ui.editor.UiState
import pesto.ui.theme.FrescoTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class LayersPanelTest {
    private val engine = RecordingEngine()
    private val state = EditorState(engine)
    private val ui = UiState()

    private fun layer(id: Long, name: String, parent: Long? = null, kind: String = "Pixel", hasMask: Boolean = false, collapsed: Boolean = false) =
        LayerInfo(id, kind, name, true, false, false, 1f, "Normal", parent = parent, hasMask = hasMask, collapsed = collapsed)

    /** Engine order (bottom to top): A, B inside group G, then C on top. */
    private fun structure(collapsed: Boolean = false, maskOnC: Boolean = false) = state.onEvent(EngineEvent.LayersChanged(listOf(
        layer(1, "A", parent = 3), layer(2, "B", parent = 3), layer(3, "G", kind = "Group", collapsed = collapsed), layer(4, "C", hasMask = maskOnC),
    ), active = 4))

    private fun editor(block: DesktopComposeUiTest.() -> Unit) = runDesktopComposeUiTest(1920, 1080) {
        structure()
        setContent { FrescoTheme { EditorScreen(state, ui, "Doc", {}, {}) { m -> Box(m.testTag("canvas")) } } }
        onNodeWithContentDescription("Layers").performClick()
        block()
    }

    private fun DesktopComposeUiTest.row(id: Long) = onNodeWithTag("layer-row-$id").fetchSemanticsNode().boundsInRoot

    @Test fun layersButtonOpensExpandedPanel() = editor {
        assertEquals(SidePanel.Layers, ui.sidePanel)
        onNodeWithTag("layers-panel").assertExists()
        onNodeWithContentDescription("Layers").performClick()
        onNodeWithTag("layers-panel").assertDoesNotExist()
    }

    @Test fun rowsShowTopFirstWithGroupIndentAndCollapse() = editor {
        val c = row(4); val g = row(3); val b = row(2); val a = row(1)
        assertTrue(c.top < g.top && g.top < b.top && b.top < a.top, "top layer first")
        val nameLeft = { id: Long -> onNodeWithTag("layer-name-$id", useUnmergedTree = true).fetchSemanticsNode().boundsInRoot.left }
        assertTrue(nameLeft(1) > nameLeft(3), "children indented")
        onNodeWithTag("collapse-3").performClick()
        assertTrue("\"collapsed\":true" in engine.commands.last(), engine.commands.last())
        structure(collapsed = true)
        waitForIdle()
        onNodeWithTag("layer-row-1").assertDoesNotExist()
        onNodeWithTag("layer-row-3").assertExists()
    }

    @Test fun maskThumbnailTapSetsEditTarget() = editor {
        structure(maskOnC = true)
        waitForIdle()
        onNodeWithContentDescription("Mask C").performClick()
        assertEquals("""{"Layer":{"SetEditTarget":"Mask"}}""", engine.commands.last())
        onNodeWithContentDescription("Layer C").performClick()
        assertEquals("""{"Layer":{"SetEditTarget":"Pixels"}}""", engine.commands.last())
    }

    @Test fun selectMultipleGroupsSelection() = editor {
        onNodeWithContentDescription("Select multiple").performClick()
        onNodeWithTag("layer-row-4").performClick()
        onNodeWithTag("layer-row-3").performClick()
        onNodeWithText("Group").performClick()
        assertEquals("""{"Layer":{"Group":{"ids":[3,4]}}}""", engine.commands.last())
    }

    @Test fun selectMultipleMergeAndDelete() = editor {
        onNodeWithContentDescription("Select multiple").performClick()
        onNodeWithTag("layer-row-1").performClick()
        onNodeWithTag("layer-row-2").performClick()
        onNodeWithText("Merge").performClick()
        assertEquals("""{"Layer":{"MergeMany":{"ids":[1,2]}}}""", engine.commands.last())
        onNodeWithContentDescription("Select multiple").performClick()
        onNodeWithTag("layer-row-4").performClick()
        onNodeWithText("Delete").performClick()
        assertEquals("""{"Layer":{"DeleteMany":{"ids":[4]}}}""", engine.commands.last())
    }

    @Test fun dragRowIntoGroupSendsMoveInto() = editor {
        val from = row(4); val to = row(3)
        onNodeWithTag("layer-row-4").performTouchInput {
            down(center)
            advanceEventTime(800)
            moveBy(Offset(0f, (to.center.y - from.center.y) / 2)); moveBy(Offset(0f, (to.center.y - from.center.y) / 2))
            up()
        }
        waitForIdle()
        assertEquals("""{"Layer":{"MoveInto":{"id":4,"group":3,"index":2}}}""", engine.commands.last())
    }

    @Test fun visibilityToggleInRow() = editor {
        onNodeWithContentDescription("Visibility C").performClick()
        assertTrue("\"visible\":false" in engine.commands.last(), engine.commands.last())
    }

    @Test fun tappingSelectedRowOpensLayerMenu() = editor {
        onNodeWithTag("layer-row-4").performClick() // already active
        mainClock.advanceTimeBy(1000)
        assertEquals(pesto.ui.editor.Popover.LayerActions, ui.popover)
    }

    @Test fun doubleTapRowOpensLayerMenu() = editor {
        onNodeWithTag("layer-row-2").performTouchInput { doubleClick() }
        mainClock.advanceTimeBy(1000)
        assertEquals(pesto.ui.editor.Popover.LayerActions, ui.popover)
        assertTrue(engine.commands.contains("""{"Layer":{"SetActive":{"id":2}}}"""))
    }

    @Test fun dragRowOntoLayerGroupsThem() = editor {
        // B dropped onto A (both inside G): a new group of the two.
        val from = row(2); val to = row(1)
        onNodeWithTag("layer-row-2").performTouchInput {
            down(center); advanceEventTime(800)
            moveBy(Offset(0f, (to.center.y - from.center.y) / 2)); moveBy(Offset(0f, (to.center.y - from.center.y) / 2))
            up()
        }
        waitForIdle()
        assertEquals("""{"Layer":{"Group":{"ids":[1,2]}}}""", engine.commands.last())
    }
}
