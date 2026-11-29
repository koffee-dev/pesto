package pesto.ui.panels

import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import pesto.engine.BrushInfo
import pesto.engine.EngineEvent
import pesto.platform.MemorySettingsStore
import pesto.state.EditorState
import pesto.state.RecordingEngine
import pesto.ui.theme.FrescoTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class BrushesPanelTest {
    private val engine = RecordingEngine()
    private val store = MemorySettingsStore()
    private fun b(id: String, name: String, cat: String) = BrushInfo(id, name, cat, 10f, 1f, 1f, 20f)
    private val library = listOf(
        b("p.basic.hard", "Hard round", "Basic"), b("p.basic.soft", "Soft round", "Basic"), b("p.basic.air", "Airbrush", "Basic"),
        b("p.ink.pen", "Ink pen", "Ink"), b("p.ink.brush", "Brush pen", "Ink"),
        b("p.sketch.pencil", "Pencil", "Sketching"),
        b("p.eraser.hard", "Hard eraser", "Erasers"),
    )
    private fun newState() = EditorState(engine, store = store).apply { onEvent(EngineEvent.Brushes(library)) }
    private var state = newState()
    private var closed = 0
    private var addRequests = 0

    private fun panel(block: DesktopComposeUiTest.() -> Unit) = runDesktopComposeUiTest(900, 900) {
        setContent { FrescoTheme { BrushesPanel(state, onSelected = { closed++ }, onAddBrushes = { addRequests++ }) } }
        block()
    }

    @Test fun showsCurrentBrushCardWithStar() = panel {
        onNodeWithTag("current-brush").assert(hasAnyDescendant(hasText("Hard round")))
        onNodeWithContentDescription("Add to favorites").assertExists()
    }

    @Test fun typeDropdownFiltersPixelBrushes() = panel {
        onNodeWithText("Pixel brushes").performClick()
        onNodeWithText("Live brushes").performClick() // disabled until live brushes exist
        waitForIdle()
        onAllNodesWithText("Pixel brushes", useUnmergedTree = true).onFirst().assertExists()
        onNodeWithText("PIXEL BRUSHES").assertExists()
    }

    @Test fun categorySelectionListsItsBrushesWithCount() = panel {
        onNodeWithText("Ink").performClick()
        onNodeWithText("INK").assertExists()
        onNodeWithTag("section-count").assertTextEquals("2")
        onNodeWithText("Brush pen").assertExists()
        onNodeWithText("Soft round").assertDoesNotExist()
    }

    @Test fun erasersAreNotListedForThePixelBrushTool() = panel {
        onAllNodesWithText("Erasers").assertCountEquals(0)
    }

    @Test fun tappingBrushSelectsAndClosesPanel() = panel {
        onNodeWithText("Ink").performClick()
        onNodeWithText("Brush pen").performClick()
        assertEquals("p.ink.brush", state.activeBrushId)
        assertEquals(1, closed)
    }

    @Test fun starTogglesFavouriteAndFavouritesSectionCount() = panel {
        onNodeWithContentDescription("Add to favorites").performClick()
        assertTrue("p.basic.hard" in state.favoriteBrushes)
        onNodeWithTag("count-Favorites", useUnmergedTree = true).assertTextEquals("1")
        onNodeWithText("Favorites").performClick()
        onNodeWithTag("brush-card-p.basic.hard").assertExists()
        onNodeWithContentDescription("Remove from favorites").performClick()
        onNodeWithTag("count-Favorites", useUnmergedTree = true).assertTextEquals("0")
    }

    @Test fun favouritesAndRecentsPersist() {
        state.toggleFavorite("p.ink.pen")
        state.selectBrush("p.sketch.pencil")
        val again = newState()
        assertEquals(setOf("p.ink.pen"), again.favoriteBrushes)
        assertEquals("p.sketch.pencil", again.recentBrushes.first())
    }

    @Test fun recentListsLastUsedFirst() = panel {
        state.selectBrush("p.ink.pen")
        state.selectBrush("p.sketch.pencil")
        state.selectBrush("p.ink.pen")
        onNodeWithText("Recent").performClick()
        val tops = listOf("p.ink.pen", "p.sketch.pencil").map { onNodeWithTag("brush-card-$it").fetchSemanticsNode().boundsInRoot.top }
        assertTrue(tops[0] < tops[1], "most recent first")
        onNodeWithTag("count-Recent", useUnmergedTree = true).assertTextEquals("2")
    }

    @Test fun recentKeepsTen() {
        repeat(12) { i -> state.selectBrush(library[i % 6].id) }
        assertTrue(state.recentBrushes.size <= 10)
        assertEquals(state.recentBrushes.toSet().size, state.recentBrushes.size)
    }

    @Test fun manageBrushesHidesCategoryButKeepsOne() = panel {
        onNodeWithContentDescription("Manage brushes").performClick()
        onNodeWithTag("show-Ink").performClick()
        onNodeWithTag("show-Sketching").performClick()
        onNodeWithTag("show-Basic").performClick() // the last visible category stays
        assertEquals(setOf("Ink", "Sketching"), state.hiddenCategories)
        onNodeWithContentDescription("Done managing brushes").performClick()
        onAllNodesWithText("Ink").assertCountEquals(0)
    }

    @Test fun addBrushesImportsPbrush() = panel {
        onNodeWithText("Add brushes").performClick()
        assertEquals(1, addRequests)
    }

    @Test fun visibleCardsRequestPreviews() = panel {
        waitForIdle()
        assertTrue(engine.commands.any { "RenderBrushPreview" in it && "p.basic.soft" in it }, engine.commands.joinToString("\n"))
    }
}
