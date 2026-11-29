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

/** The floating layer strip: scrolling, tap/double-tap menu, drag to group, opening groups. */
@OptIn(ExperimentalTestApi::class)
class LayerStripTest {
    private val engine = RecordingEngine()
    private val state = EditorState(engine, haptics = {})
    private val ui = UiState()

    private fun layer(id: Long, name: String, parent: Long? = null, kind: String = "Pixel", hasMask: Boolean = false) =
        LayerInfo(id, kind, name, true, false, false, 1f, "Normal", parent = parent, hasMask = hasMask)

    private fun editor(layers: List<LayerInfo>, active: Long, h: Int = 1080, block: DesktopComposeUiTest.() -> Unit) = runDesktopComposeUiTest(1920, h) {
        state.onEvent(EngineEvent.LayersChanged(layers.mapIndexed { i, l -> l.copy(index = i) }, active))
        state.onEvent(EngineEvent.DocumentOpened(1600, 1200, 132f, "/d.pesto"))
        setContent { FrescoTheme { EditorScreen(state, ui, "Doc", {}, {}) { m -> Box(m.testTag("canvas")) } } }
        block()
    }

    private val flat = listOf(layer(1, "Layer 1"), layer(2, "Layer 2"), layer(3, "Layer 3"))
    /** A and B in group G, C on top. */
    private val grouped = listOf(layer(1, "A", parent = 3), layer(2, "B", parent = 3), layer(3, "G", kind = "Group"), layer(4, "C"))

    @Test fun stripScrollsInsteadOfRunningOffScreen() = editor((1L..20L).map { layer(it, "Layer $it") }, active = 20, h = 900) {
        val strip = onNodeWithTag("layer-strip").fetchSemanticsNode().boundsInRoot
        assertTrue(strip.bottom <= 900f, "strip ends on screen: $strip")
        onNodeWithTag("layer-strip").performScrollToNode(hasContentDescription("Layer Layer 1"))
        val bottomThumb = onNodeWithContentDescription("Layer Layer 1").fetchSemanticsNode().boundsInRoot
        assertTrue(bottomThumb.bottom <= 900f, "the bottom layer is reachable: $bottomThumb")
    }

    @Test fun tappingUnselectedSelectsThenTappingSelectedOpensLayerMenu() = editor(flat, active = 3) {
        onNodeWithContentDescription("Layer Layer 2").performClick()
        mainClock.advanceTimeBy(1000)
        assertTrue(engine.commands.contains("""{"Layer":{"SetActive":{"id":2}}}"""), engine.commands.joinToString())
        assertEquals(null, ui.popover, "first tap only selects")
        state.onEvent(EngineEvent.LayersChanged(flat, 2))
        mainClock.advanceTimeBy(1000)
        onNodeWithContentDescription("Layer Layer 2").performClick()
        mainClock.advanceTimeBy(1000)
        assertEquals(Popover.LayerActions, ui.popover)
    }

    @Test fun doubleTapOpensLayerMenu() = editor(flat, active = 3) {
        onNodeWithContentDescription("Layer Layer 1").performTouchInput { doubleClick() }
        mainClock.advanceTimeBy(1000)
        assertEquals(Popover.LayerActions, ui.popover)
        assertTrue(engine.commands.any { it == """{"Layer":{"SetActive":{"id":1}}}""" }, "double tap also selects")
    }

    @Test fun dragThumbnailOntoAnotherGroupsThem() = editor(flat, active = 3) {
        // Layer 1 held over the middle of Layer 2 (one full slot up).
        onNodeWithContentDescription("Layer Layer 1").performTouchInput {
            down(center); advanceEventTime(800)
            moveBy(Offset(0f, -40f)); moveBy(Offset(0f, -33f))
            up()
        }
        waitForIdle()
        assertEquals("""{"Layer":{"Group":{"ids":[1,2]}}}""", engine.commands.last())
    }

    @Test fun dragThumbnailOntoGroupMovesItInside() = editor(grouped, active = 4) {
        onNodeWithContentDescription("Layer C").performTouchInput {
            down(center); advanceEventTime(800)
            moveBy(Offset(0f, 40f)); moveBy(Offset(0f, 33f))
            up()
        }
        waitForIdle()
        assertEquals("""{"Layer":{"MoveInto":{"id":4,"group":3,"index":2}}}""", engine.commands.last())
    }

    @Test fun tappingSelectedGroupOpensItAndBackReturns() = editor(grouped, active = 3) {
        onNodeWithContentDescription("Layer A").assertDoesNotExist()
        onNodeWithContentDescription("Layer G").performClick()
        mainClock.advanceTimeBy(1000)
        onNodeWithContentDescription("Layer A").assertExists()
        onNodeWithContentDescription("Layer B").assertExists()
        onNodeWithContentDescription("Layer C").assertDoesNotExist()
        onNodeWithContentDescription("Back to all layers").performClick()
        onNodeWithContentDescription("Layer C").assertExists()
        onNodeWithContentDescription("Layer A").assertDoesNotExist()
    }

    @Test fun thumbnailsHaveNoCheckerOutsideTheCanvas() = editor(flat, active = 3) {
        // 1600x1200 document in a 62 dp tile: the canvas rect is 62 x 46.5, centred.
        val b = onNodeWithTag("thumb-canvas-1", useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
        assertEquals(62f, b.width, 1f)
        assertEquals(46.5f, b.height, 1f)
    }

    @Test fun layersButtonTogglesTheStrip() = editor(flat, active = 3) {
        onNodeWithTag("layer-strip").assertExists()
        onNodeWithContentDescription("Layers").performClick()
        onNodeWithTag("layer-strip").assertDoesNotExist()
        onNodeWithContentDescription("Layers").performClick()
        onNodeWithTag("layer-strip").assertExists()
    }

    @Test fun layersButtonIsSelectedWhileTheStripIsShown() = editor(flat, active = 3) {
        onNodeWithContentDescription("Layers").assertIsSelected()
        onNodeWithContentDescription("Layers").performClick()
        onNodeWithContentDescription("Layers").assertIsNotSelected()
    }

    @Test fun selectMultipleChecksThumbnailsAndGroupsThem() = editor(flat, active = 3) {
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Select multiple").performClick()
        onNodeWithTag("layer-multi-bar").assertExists()
        onNodeWithTag("layer-check-1", useUnmergedTree = true).assertExists()
        onNodeWithContentDescription("Layer Layer 1").performClick()
        onNodeWithContentDescription("Layer Layer 2").performClick()
        onNodeWithContentDescription("Group selected layers").performClick()
        assertEquals("""{"Layer":{"Group":{"ids":[1,2]}}}""", engine.commands.last())
        onNodeWithTag("layer-multi-bar").assertDoesNotExist()
    }

    @Test fun selectMultipleDeleteAndDone() = editor(flat, active = 3) {
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Select multiple").performClick()
        onNodeWithContentDescription("Layer Layer 2").performClick()
        onNodeWithContentDescription("Delete selected layers").performClick()
        assertEquals("""{"Layer":{"DeleteMany":{"ids":[2]}}}""", engine.commands.last())
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Select multiple").performClick()
        onNodeWithContentDescription("Done selecting").performClick()
        onNodeWithTag("layer-multi-bar").assertDoesNotExist()
    }

    @Test fun groupCanBeDeletedWhenAnotherLayerRemains() = editor(grouped, active = 3) {
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Delete layer").assertIsEnabled().performClick()
        assertEquals("""{"Layer":{"Delete":{"id":3}}}""", engine.commands.last())
    }

    @Test fun groupThatHoldsEveryLayerCannotBeDeleted() = editor(grouped.dropLast(1), active = 3) {
        onNodeWithContentDescription("More").performClick()
        onNodeWithText("Delete layer").assertIsNotEnabled()
    }

    @Test fun maskBadgeSwitchesToPaintingTheMask() = editor(
        listOf(layer(1, "A", hasMask = true), layer(2, "B")), active = 2,
    ) {
        onNodeWithContentDescription("Mask A").performClick()
        assertEquals("""{"Layer":{"SetEditTarget":"Mask"}}""", engine.commands.last())
    }
}
