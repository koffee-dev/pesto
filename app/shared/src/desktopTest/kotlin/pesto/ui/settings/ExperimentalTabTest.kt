package pesto.ui.settings

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import pesto.input.GestureConfig
import pesto.state.EditorState
import pesto.state.RecordingEngine
import pesto.state.clockMs
import pesto.ui.editor.LatencyOverlay
import pesto.ui.editor.UiState
import pesto.ui.theme.FrescoTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class ExperimentalTabTest {
    private val engine = RecordingEngine()
    private val ui = UiState()
    private var exported = 0
    private val host = ExperimentalHost(recordingPath = { "/rec/session-1.pinput" }, exportReport = { exported++; "/reports/pesto-report.zip" })
    private var gestures = GestureConfig()

    private fun tab(block: androidx.compose.ui.test.DesktopComposeUiTest.() -> Unit) = runDesktopComposeUiTest(900, 700) {
        setContent { FrescoTheme { ExperimentalTab(engine, ui, gestures, { gestures = it }, host) } }
        block()
    }

    @Test
    fun latencyOverlayShowsP50AndP95() = runDesktopComposeUiTest(600, 200) {
        val state = EditorState(engine)
        val now = clockMs()
        listOf(10f, 12f, 14f, 30f).forEach { state.frameStats.add(now, it, 8f) }
        setContent { FrescoTheme { LatencyOverlay(state) } }
        onNodeWithText("p50 12 ms", substring = true).assertExists()
        onNodeWithText("p95 14 ms", substring = true).assertExists()
    }

    @Test
    fun latencyToggleTurnsOverlayOn() = tab {
        onNodeWithText("Latency overlay").performClick()
        assertTrue(ui.experimental.latencyOverlay)
    }

    @Test
    fun recordingToggleSendsStartThenStopWithPath() = tab {
        onNodeWithText("Start recording").performClick()
        assertTrue("StartRecording" in engine.commands.last(), engine.commands.last())
        onNodeWithText("Stop recording").performClick()
        assertEquals("""{"StopRecording":"/rec/session-1.pinput"}""", engine.commands.last())
        onNodeWithText("Start recording").assertExists()
    }

    @Test
    fun exportReportCallsHostWithZip() = tab {
        onNodeWithText("Export report").performClick()
        assertEquals(1, exported)
        onNodeWithText("/reports/pesto-report.zip", substring = true).assertExists()
    }

    @Test
    fun drawWithFingerUpdatesGestures() = tab {
        onNodeWithText("Draw with finger").performClick()
        assertTrue(gestures.fingerDrawing)
    }

    @Test
    fun pressurePresetSendsCurve() = tab {
        onNodeWithText("Firm").performClick()
        assertTrue(engine.commands.last().startsWith("""{"SetPressureCurve":[[0.0,0.0],[0.6,0.4]"""), engine.commands.last())
    }
}
