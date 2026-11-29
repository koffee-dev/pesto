package pesto.ui.editor

import androidx.compose.foundation.layout.Box
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import pesto.engine.EngineEvent
import pesto.engine.LayerInfo
import pesto.state.EditorState
import pesto.state.RecordingEngine
import pesto.ui.theme.FrescoTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class LayersUiTest {
    private val engine = RecordingEngine()
    private var ticks = 0
    private val state = EditorState(engine, haptics = { ticks++ })
    private val ui = UiState()

    private fun layer(id: Long, name: String, visible: Boolean = true) = LayerInfo(id, "Pixel", name, visible, false, false, 1f, "Normal")

    /** Engine order is bottom to top. */
    private fun layers(vararg l: LayerInfo, active: Long) =
        state.onEvent(EngineEvent.LayersChanged(l.mapIndexed { i, x -> x.copy(index = i) }, active))

    private fun editor(block: DesktopComposeUiTest.() -> Unit) = runDesktopComposeUiTest(1920, 1080) {
        layers(layer(1, "Layer 1"), layer(2, "Layer 2"), layer(3, "Layer 3"), active = 3)
        setContent { FrescoTheme { EditorScreen(state, ui, "Doc", {}, {}) { m -> Box(m.testTag("canvas")) } } }
        block()
    }

    private fun DesktopComposeUiTest.top(desc: String) = onNodeWithContentDescription(desc).fetchSemanticsNode().boundsInRoot.top

    @Test fun thumbnailsShowTopmostLayerFirst() = editor {
        assertTrue(top("Layer Layer 3") < top("Layer Layer 2") && top("Layer Layer 2") < top("Layer Layer 1"))
        assertTrue(top("Layer Layer 1") < top("Background"), "paper below all layers")
    }

    @Test fun thumbnailLongPressDragReorders() = editor {
        // Drag the bottom layer (Layer 1) into the gap above Layer 2: engine index 0 -> 1.
        onNodeWithContentDescription("Layer Layer 1").performTouchInput {
            down(center)
            advanceEventTime(800)
            moveBy(Offset(0f, -20f)); moveBy(Offset(0f, -20f))
            up()
        }
        waitForIdle()
        assertEquals("""{"Layer":{"Move":{"id":1,"to":1}}}""", engine.commands.last())
        assertTrue(ticks >= 1, "haptic tick on drop")
    }

    @Test fun shortDragWithoutLongPressDoesNotReorder() = editor {
        val before = engine.commands.size
        onNodeWithContentDescription("Layer Layer 1").performTouchInput { down(center); moveBy(Offset(0f, -80f)); up() }
        assertTrue(engine.commands.drop(before).none { "Move" in it })
    }

    @Test fun hiddenLayerShowsEyeOffBadge() = editor {
        layers(layer(1, "Layer 1"), layer(2, "Layer 2", visible = false), layer(3, "Layer 3"), active = 3)
        onNodeWithTag("hidden-badge-2", useUnmergedTree = true).assertExists()
        onNodeWithTag("hidden-badge-1", useUnmergedTree = true).assertDoesNotExist()
    }

    @Test fun propertiesNameEditRenames() = editor {
        onNodeWithContentDescription("Layer properties").performClick()
        onNodeWithTag("layer-name").performTextReplacement("Sky")
        onNodeWithTag("layer-name").performImeAction()
        assertTrue(engine.commands.last().contains("\"name\":\"Sky\""), engine.commands.last())
    }

    @Test fun opacitySliderSendsPropsOnRelease() = editor {
        onNodeWithContentDescription("Layer properties").performClick()
        val before = engine.commands.size
        onNodeWithTag("slider-track").performTouchInput { click(Offset(width * 0.05f, centerY)) }
        mainClock.advanceTimeBy(1000)
        val sent = engine.commands.drop(before).filter { "SetProps" in it }
        assertEquals(1, sent.size, sent.joinToString())
        assertTrue("\"opacity\":0.99" in sent.single(), sent.single())
    }


    @Test fun layerActionsMenuMatchesFrescoOrder() = editor {
        onNodeWithContentDescription("More").performClick()
        val labels = listOf("Add layer", "Hide layer", "Hide all other layers", "Delete layer", "Paste from clipboard", "Select multiple",
            "Duplicate layer", "Copy layer", "Cut layer", "Create empty mask", "Mask layer contents", "Create clipping mask",
            "Lock layer", "Clear layer", "Group layer", "Convert to pixel layer", "Merge down")
        val tops = labels.map { top -> onNodeWithText(top).fetchSemanticsNode().boundsInRoot.top }
        assertEquals(tops.sorted(), tops)
        for (enabled in listOf("Duplicate layer", "Merge down", "Hide all other layers", "Select multiple", "Copy layer", "Cut layer", "Group layer"))
            onNodeWithText(enabled).assertIsEnabled()
        for (disabled in listOf("Paste from clipboard", "Convert to pixel layer")) onNodeWithText(disabled).assertIsNotEnabled()
    }

    @Test fun layerActionsShowMaskEntriesForMaskState() = editor {
        layers(layer(1, "Layer 1"), layer(2, "Layer 2"), LayerInfo(3, "Pixel", "Layer 3", true, false, false, 1f, "Normal", hasMask = true), active = 3)
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Create empty mask").assertDoesNotExist()
        onNodeWithText("Apply mask").performClick()
        assertEquals("""{"Layer":{"ApplyMask":{"id":3}}}""", engine.commands.last())
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Disable mask").performClick()
        assertTrue("\"mask_enabled\":false" in engine.commands.last(), engine.commands.last())
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Delete mask").performClick()
        assertEquals("""{"Layer":{"DeleteMask":{"id":3}}}""", engine.commands.last())
    }

    @Test fun createMaskEntries() = editor {
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Mask layer contents").performClick()
        assertEquals("""{"Layer":{"CreateMask":{"id":3,"from_contents":true}}}""", engine.commands.last())
    }

    @Test fun clippingToggleSendsProps() = editor {
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Create clipping mask").performClick()
        val cmd = engine.commands.last()
        assertTrue("\"clipped\":true" in cmd && "\"mask_enabled\":true" in cmd, cmd)
    }

    @Test fun copyCutPasteSendCommands() = editor {
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Copy layer").performClick()
        assertEquals("""{"Layer":{"Copy":{"id":3}}}""", engine.commands.last())
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Paste from clipboard").performClick()
        assertEquals("""{"Layer":"Paste"}""", engine.commands.last())
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Cut layer").performClick()
        assertEquals("""{"Layer":{"Cut":{"id":3}}}""", engine.commands.last())
    }

    @Test fun blendDropdownAllModesEnabled() = editor {
        onNodeWithContentDescription("Layer properties").performClick()
        onNodeWithText("Normal").performClick()
        onNodeWithText("Color burn").performClick()
        assertTrue("\"blend\":\"ColorBurn\"" in engine.commands.last(), engine.commands.last())
    }

    @Test fun backgroundTapOpensPaperColor() = editor {
        onNodeWithContentDescription("Background").performClick()
        waitForIdle()
        assertEquals(Popover.Color, ui.popover)
        assertTrue(ui.paperColor)
    }

    @Test fun duplicateMergeHideOthersSendCommands() = editor {
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Duplicate layer").performClick()
        assertEquals("""{"Layer":{"Duplicate":{"id":3}}}""", engine.commands.last())
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Merge down").performClick()
        assertEquals("""{"Layer":{"MergeDown":{"id":3}}}""", engine.commands.last())
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Hide all other layers").performClick()
        assertEquals("""{"Layer":{"HideOthers":{"id":3}}}""", engine.commands.last())
    }

    @Test fun mergeDownDisabledOnBottomLayer() = editor {
        layers(layer(1, "Layer 1"), layer(2, "Layer 2"), active = 1)
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Merge down").assertIsNotEnabled()
    }
}
