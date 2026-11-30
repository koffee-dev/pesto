package pesto.ui.editor

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import pesto.engine.BrushInfo
import pesto.engine.EngineEvent
import pesto.engine.LayerInfo
import pesto.state.EditorState
import pesto.state.FrescoTool
import pesto.state.RecordingEngine
import pesto.state.lastEraser
import pesto.state.eraserCommands
import pesto.ui.theme.FrescoTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class EditorChromeTest {
    private val engine = RecordingEngine()
    private val state = EditorState(engine).apply {
        onEvent(EngineEvent.Brushes(listOf(
            BrushInfo("pesto.sketch.pencil", "Pencil", "Sketching", 5f, 1f, 1f, 25f),
            BrushInfo("pesto.vector.round", "Round", "Vector", 10f, 1f, 1f, 40f, vector = true),
            BrushInfo("pesto.eraser.hard", "Hard Eraser", "Erasers", 30f, 1f, 1f, 20f),
        )))
        onEvent(EngineEvent.LayersChanged(listOf(layer(2, "Layer 2"), layer(1, "Background")), active = 2))
        onEvent(EngineEvent.DocumentOpened(1600, 1200, 132f, "/docs/Sketch.pesto"))
    }
    private val ui = UiState()

    private fun layer(id: Long, name: String, visible: Boolean = true) =
        LayerInfo(id, "Pixel", name, visible, locked = false, alphaLock = false, opacity = 1f, blend = "Normal")

    private fun chrome(w: Int = 1920, h: Int = 1080, name: String = "Sketch", block: DesktopComposeUiTest.() -> Unit) =
        runDesktopComposeUiTest(w, h) {
            setContent {
                FrescoTheme {
                    EditorScreen(state, ui, name, onHome = {}, onSettings = {}) { m ->
                        Box(m.testTag("canvas").background(Color.White))
                    }
                }
            }
            block()
        }

    @Test fun toolColumnShowsThirteenToolsInFrescoOrder() = chrome {
        val tops = FrescoTool.entries.map { t -> onNodeWithContentDescription(t.label).fetchSemanticsNode().boundsInRoot.top }
        assertEquals(13, tops.size)
        assertEquals(tops.sorted(), tops)
        assertEquals(48f, tops[1] - tops[0], 0.5f)
    }

    @Test fun unbuiltToolShowsToastAndKeepsTool() = chrome {
        onNodeWithContentDescription("Live brushes").performClick()
        onNodeWithText("Live brushes arrives in a later Pesto update").assertExists()
        assertEquals(FrescoTool.PixelBrush, state.frescoTool)
    }

    @Test fun tappingSelectedBrushToolOpensBrushesPopover() = chrome {
        onNodeWithContentDescription("Pixel brushes").performClick()
        waitForIdle()
        assertEquals(Popover.Brushes, ui.popover)
    }

    @Test fun vectorBrushToolStaysSelectedAndListsVectorBrushes() = chrome {
        onNodeWithContentDescription("Vector brushes").performClick()
        waitForIdle()
        assertEquals(FrescoTool.VectorBrush, state.frescoTool)
        assertTrue(state.activeBrush?.vector == true, "the tool selects a vector brush: ${state.activeBrush}")
        // Tapping the selected tool again opens its (vector-only) brush library.
        onNodeWithContentDescription("Vector brushes").performClick()
        waitForIdle()
        assertEquals(Popover.Brushes, ui.popover)
        onNodeWithText("Vector brushes").assertExists()
        onNodeWithTag("brush-card-pesto.vector.round").assertExists()
        onNodeWithTag("brush-card-pesto.sketch.pencil").assertDoesNotExist()
    }

    @Test fun switchingBackToPixelBrushesSelectsAPixelBrush() = chrome {
        onNodeWithContentDescription("Vector brushes").performClick()
        onNodeWithContentDescription("Pixel brushes").performClick()
        waitForIdle()
        assertEquals(FrescoTool.PixelBrush, state.frescoTool)
        assertTrue(state.activeBrush?.vector == false, "pixel tool must not keep a vector brush")
    }

    @Test fun pixelAndVectorToolsEachRememberTheirBrush() {
        state.onEvent(EngineEvent.Brushes(listOf(
            BrushInfo("pesto.sketch.pencil", "Pencil", "Sketching", 5f, 1f, 1f, 25f),
            BrushInfo("pesto.ink.pen", "Pen", "Inking", 5f, 1f, 1f, 25f),
            BrushInfo("pesto.vector.round", "Round", "Vector", 10f, 1f, 1f, 40f, vector = true),
            BrushInfo("pesto.vector.taper", "Taper", "Vector", 12f, 1f, 1f, 40f, vector = true),
        )))
        state.selectBrush("pesto.ink.pen")
        state.selectFrescoTool(FrescoTool.VectorBrush)
        state.selectBrush("pesto.vector.taper")
        state.selectFrescoTool(FrescoTool.PixelBrush)
        assertEquals("pesto.ink.pen", state.activeBrushId, "back on pixel brushes: the pixel brush used last")
        state.selectFrescoTool(FrescoTool.VectorBrush)
        assertEquals("pesto.vector.taper", state.activeBrushId, "back on vector brushes: the vector brush used last")
    }

    @Test fun moveAndTransformShowsTheBoxAndItsBar() = chrome {
        onNodeWithContentDescription("Move and transform").performClick()
        waitForIdle()
        assertEquals(FrescoTool.MoveTransform, state.frescoTool)
        assertTrue(engine.commands.last().contains("Begin"))
        state.onEvent(EngineEvent.Transform(true, listOf(100f, 100f, 300f, 250f)))
        waitForIdle()
        onNodeWithTag("transform-box").assertExists()
        onNodeWithTag("transform-bar").assertExists()
        onNodeWithContentDescription("Flip horizontal").performClick()
        waitForIdle()
        assertTrue(engine.commands.last().contains("Update"), engine.commands.last())
        onNodeWithText("Done").performClick()
        waitForIdle()
        assertTrue(engine.commands.last().contains("Commit"))
    }

    @Test fun selectionShowsAntsAndTheActionBar() = chrome {
        onNodeWithContentDescription("Selection tools").performClick()
        waitForIdle()
        assertEquals(FrescoTool.Selection, state.frescoTool)
        onNodeWithContentDescription("Rectangle").performClick()
        onNodeWithTag("selection-bar").assertDoesNotExist()
        state.onEvent(EngineEvent.Selection(true, listOf(listOf(10f to 10f, 90f to 10f, 90f to 90f, 10f to 90f, 10f to 10f))))
        waitForIdle()
        onNodeWithTag("selection-overlay").assertExists()
        onNodeWithContentDescription("Cut to new layer").performClick()
        waitForIdle()
        assertTrue(engine.commands.last().contains("Cut"), engine.commands.last())
        onNodeWithContentDescription("Feather selection").performClick()
        waitForIdle()
        onNodeWithText("Apply").performClick()
        waitForIdle()
        assertTrue(engine.commands.last().contains("Feather"), engine.commands.last())
        onNodeWithContentDescription("Transform selection").performClick()
        waitForIdle()
        assertEquals(FrescoTool.MoveTransform, state.frescoTool)
        assertTrue(engine.commands.last().contains("Begin"))
        onNodeWithContentDescription("Selection tools").performClick()
        waitForIdle()
        onNodeWithContentDescription("Deselect").performClick()
        waitForIdle()
        assertTrue(engine.commands.last().contains("Deselect"))
        state.onEvent(EngineEvent.Selection(false, emptyList()))
        waitForIdle()
        onNodeWithTag("selection-bar").assertDoesNotExist()
    }

    @Test fun undoDisabledWithoutHistory() = chrome {
        onNodeWithContentDescription("Undo").assertIsNotEnabled()
        state.onEvent(EngineEvent.UndoState(canUndo = true, canRedo = false))
        onNodeWithContentDescription("Undo").assertIsEnabled()
        onNodeWithContentDescription("Redo").assertIsNotEnabled()
    }

    @Test fun titleShowsAsteriskWhenUnsaved() = chrome {
        onNodeWithText("Sketch").assertExists()
        state.onEvent(EngineEvent.UndoState(canUndo = true, canRedo = false))
        onNodeWithText("Sketch*").assertExists()
        state.onEvent(EngineEvent.Saved("/docs/Sketch.pesto"))
        onNodeWithText("Sketch").assertExists()
    }

    @Test fun longTitleEllipsizesAndKeepsButtons() = chrome(name = "N".repeat(200)) {
        for (label in listOf("Undo", "Redo", "Help", "Share", "Settings", "Full screen")) {
            val b = onNodeWithContentDescription(label).fetchSemanticsNode().boundsInRoot
            assertTrue(b.width > 0f && b.left >= 0f && b.right <= 1920f, "$label at $b")
        }
        val title = onNodeWithTag("doc-title").fetchSemanticsNode().boundsInRoot
        val undo = onNodeWithContentDescription("Undo").fetchSemanticsNode().boundsInRoot
        assertTrue(title.right <= undo.left, "title $title overlaps undo $undo")
    }

    @Test fun toolChangeDuringStrokeAppliesToNextStroke() = chrome {
        state.beginStroke()
        val before = engine.eraserCommands()
        onNodeWithContentDescription("Eraser").performClick()
        waitForIdle()
        assertEquals(before, engine.eraserCommands(), "no SetEraser while the stroke is in progress")
        state.endStroke()
        state.beginStroke()
        assertEquals(true, engine.lastEraser())
    }

    @Test fun canvasTouchClosesPopoversNotDockedPanels() = chrome {
        ui.sidePanel = SidePanel.LayerProperties
        onNodeWithContentDescription("Pixel brushes").performClick()
        waitForIdle()
        assertEquals(Popover.Brushes, ui.popover)
        onNodeWithTag("canvas").performTouchInput { click(Offset(1000f, 700f)) }
        waitForIdle()
        assertNull(ui.popover)
        assertEquals(SidePanel.LayerProperties, ui.sidePanel)
    }

    @Test fun fullScreenHidesChromeButKeepsStrip() = chrome {
        onNodeWithContentDescription("Full screen").performClick()
        waitForIdle()
        onNodeWithContentDescription("Undo").assertDoesNotExist()
        onNodeWithContentDescription("Pixel brushes").assertDoesNotExist()
        onNodeWithTag("options-strip").assertExists()
        onNodeWithContentDescription("Exit full screen").performClick()
        onNodeWithContentDescription("Undo").assertExists()
    }

    @Test fun portraitLayoutKeepsAllChromeOnScreen() = chrome(1080, 1920) {
        for (label in listOf("Back", "Undo", "Full screen", "Layers", "More", "Drawing aids", "Color")) {
            val b = onNodeWithContentDescription(label).fetchSemanticsNode().boundsInRoot
            assertTrue(b.left >= 0f && b.right <= 1080f && b.top >= 0f && b.bottom <= 1920f, "$label at $b")
        }
    }

    @Test fun layerThumbnailTapSelectsLayer() = chrome {
        onNodeWithContentDescription("Layer Background").performClick()
        assertEquals("""{"Layer":{"SetActive":{"id":1}}}""", engine.commands.last())
    }

    @Test fun paintInsideToggleShowsBlueToast() = chrome {
        onNodeWithContentDescription("Paint inside").performClick()
        onNodeWithText("Paint inside on").assertExists()
        assertTrue(engine.commands.last().contains("\"alpha_lock\":true"), engine.commands.last())
        state.onEvent(EngineEvent.LayersChanged(listOf(layer(2, "Layer 2").copy(alphaLock = true), layer(1, "Background")), active = 2))
        onNodeWithContentDescription("Paint inside").performClick()
        onNodeWithText("Paint inside off").assertExists()
    }

    @Test fun strokeOnHiddenLayerShowsToastAndDoesNotPaint() = chrome {
        state.onEvent(EngineEvent.StrokeRejected("Hidden"))
        onNodeWithText("This layer is hidden").assertExists()
    }

    @Test fun strokeOnLockedLayerShowsToast() = chrome {
        state.onEvent(EngineEvent.StrokeRejected("Locked"))
        onNodeWithText("This layer is locked").assertExists()
    }

    @Test fun zoomChipShowsViewZoom() = chrome {
        state.zoomPercent = 39
        onNodeWithText("39%").assertExists()
    }
}
