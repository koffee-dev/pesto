package pesto.ui.editor

import androidx.compose.foundation.layout.Box
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import pesto.canvas.PickPhase
import pesto.engine.EngineEvent
import pesto.state.EditorState
import pesto.state.FrescoTool
import pesto.state.RecordingEngine
import pesto.ui.theme.FrescoTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class EyedropperTest {
    private val engine = RecordingEngine()
    private val state = EditorState(engine)
    private val ui = UiState()

    private fun editor(block: androidx.compose.ui.test.DesktopComposeUiTest.() -> Unit) = runDesktopComposeUiTest(1920, 1080) {
        setContent { FrescoTheme { EditorScreen(state, ui, "Doc", {}, {}) { m -> Box(m.testTag("canvas")) } } }
        block()
    }

    @Test
    fun longPressPicksColorAndShowsLoupe() = editor {
        state.pick(PickPhase.Start, 400f, 300f)
        onNodeWithTag("loupe").assertExists()
        state.onEvent(EngineEvent.ColorPicked(listOf(1f, 0f, 0f, 1f)))
        val (r, g, b) = state.color.rgb()
        assertEquals(1f, r, 0.01f); assertEquals(0f, g, 0.01f); assertEquals(0f, b, 0.01f)
        state.pick(PickPhase.End, 400f, 300f)
        waitForIdle()
        onNodeWithTag("loupe").assertDoesNotExist()
        assertEquals(1, state.recentColors.size)
    }

    @Test
    fun eyedropperToolTapPicks() = editor {
        onNodeWithContentDescription("Eyedropper").performClick()
        assertEquals(FrescoTool.Eyedropper, state.frescoTool)
        assertTrue(state.pickMode)
        state.pick(PickPhase.Start, 10f, 10f)
        state.onEvent(EngineEvent.ColorPicked(listOf(0f, 0f, 1f, 1f)))
        state.pick(PickPhase.End, 10f, 10f)
        assertEquals(240f, state.color.h, 0.5f)
    }

    @Test
    fun transparentPickKeepsColour() = editor {
        val before = state.color
        state.pick(PickPhase.Start, 10f, 10f)
        state.onEvent(EngineEvent.ColorPicked(listOf(0f, 0f, 0f, 0f)))
        state.pick(PickPhase.End, 10f, 10f)
        assertEquals(before, state.color)
        assertEquals(0, state.recentColors.size)
    }
}
