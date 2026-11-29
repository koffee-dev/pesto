package pesto.ui.editor

import androidx.compose.foundation.layout.Box
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import pesto.engine.EngineEvent
import pesto.engine.LayerInfo
import pesto.engine.MotionInfo
import pesto.state.EditorState
import pesto.state.RecordingEngine
import pesto.ui.theme.FrescoTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The Motion taskbar button, frame strip and Motion settings, matching the captures. */
@OptIn(ExperimentalTestApi::class)
class MotionUiTest {
    private val engine = RecordingEngine()
    private val state = EditorState(engine, haptics = {})
    private val ui = UiState()

    private fun layer(id: Long, name: String) = LayerInfo(id, "Pixel", name, true, false, false, 1f, "Normal")

    private val motion = MotionInfo(
        enabled = true, frames = listOf(10L, 11L), current = 0, playing = false, fps = 12,
        playback = "Loop", onionSkin = false, onionFrames = 3, onionOpacity = 0.4f, timeline = false,
    )

    private fun editor(m: MotionInfo? = motion, block: DesktopComposeUiTest.() -> Unit) = runDesktopComposeUiTest(1920, 1080) {
        state.onEvent(EngineEvent.LayersChanged(listOf(layer(1, "Layer 1"), layer(2, "Layer 2")), active = 2))
        state.onEvent(EngineEvent.DocumentOpened(1600, 1200, 132f, "/d.pesto"))
        if (m != null) state.onEvent(EngineEvent.Motion(m))
        setContent { FrescoTheme { EditorScreen(state, ui, "Doc", {}, {}) { k -> Box(k.testTag("canvas")) } } }
        block()
    }

    @Test fun motionButtonEnablesAndShowsTheBar() = editor(null) {
        onNodeWithTag("frame-thumb-0").assertDoesNotExist()
        onNodeWithContentDescription("Motion").performClick()
        assertEquals("""{"Motion":"Enable"}""", engine.commands.last())
        state.onEvent(EngineEvent.Motion(motion))
        waitForIdle()
        onNodeWithTag("frame-thumb-0").assertExists()
        onNodeWithTag("frame-thumb-1").assertExists()
        onNodeWithContentDescription("Motion").assertIsSelected()
        onNodeWithText("1/2").assertExists()
    }

    @Test fun addFrameAndSelectFrame() = editor {
        onNodeWithContentDescription("Add frame").performClick()
        assertEquals("""{"Motion":"AddFrame"}""", engine.commands.last())
        onNodeWithTag("frame-thumb-1").performClick()
        assertEquals("""{"Motion":{"SelectFrame":{"index":1}}}""", engine.commands.last())
    }

    @Test fun playAllSendsPlay() = editor {
        onNodeWithText("Play all").performClick()
        assertEquals("""{"Motion":"Play"}""", engine.commands.last())
    }

    @Test fun settingsPopoverHasTheCapturedControls() = editor {
        onNodeWithText("Settings").performClick()
        onNodeWithText("Motion settings").assertExists()
        for (label in listOf("Frames/second", "Playback", "Loop", "Onion skin", "Frames", "Opacity")) {
            onNodeWithText(label).assertExists()
        }
        onNodeWithTag("onion-skin").performClick()
        assertTrue("\"onion_skin\":true" in engine.commands.last(), engine.commands.last())
    }

    @Test fun longPressFrameOffersDuplicateAndDelete() = editor {
        onNodeWithTag("frame-thumb-1").performTouchInput { longClick() }
        waitForIdle()
        onNodeWithText("Duplicate frame").assertExists()
        onNodeWithText("Duplicate frame").performClick()
        assertEquals("""{"Motion":"DuplicateFrame"}""", engine.commands.last())
        onNodeWithTag("frame-thumb-1").performTouchInput { longClick() }
        waitForIdle()
        onNodeWithText("Delete frame").performClick()
        assertEquals("""{"Motion":{"DeleteFrame":{"index":1}}}""", engine.commands.last())
    }
}
