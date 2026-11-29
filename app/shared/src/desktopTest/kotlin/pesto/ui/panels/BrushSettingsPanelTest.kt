package pesto.ui.panels

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import pesto.engine.BrushInfo
import pesto.engine.EngineEvent
import pesto.state.EditorState
import pesto.state.RecordingEngine
import pesto.ui.theme.FrescoTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class BrushSettingsPanelTest {
    private val engine = RecordingEngine()
    private val presetJson = """
        {"id":"p.wash","name":"Watercolor wash soft","category":"Painting","tip":{"kind":"Round","hardness":0.4},
         "roundness":1.0,"angle_deg":0.0,"flip_x":false,"flip_y":false,"spacing":0.08,
         "size_jitter":{"amount":0.0,"control":{"kind":"Off"},"minimum":0.0},
         "angle_jitter":{"amount":0.0,"control":{"kind":"Off"},"minimum":0.0},
         "roundness_jitter":{"amount":0.0,"control":{"kind":"Off"},"minimum":0.0},
         "scatter":null,"texture":null,
         "transfer":{"opacity_jitter":{"amount":0.0,"control":{"kind":"Off"},"minimum":0.0},"flow_jitter":{"amount":0.0,"control":{"kind":"Off"},"minimum":0.0}},
         "color_dynamics":null,"dab_blend":"Normal",
         "defaults":{"size_px":180.0,"flow":1.0,"opacity":1.0,"smoothing":20.0},
         "size_pressure_range":[0.3,1.0],"flow_pressure_range":null}
    """.trimIndent()
    private val state = EditorState(engine).apply {
        onEvent(EngineEvent.Brushes(listOf(BrushInfo("p.wash", "Watercolor wash soft", "Painting", 180f, 1f, 1f, 20f))))
        onEvent(EngineEvent.BrushPreset(Json.parseToJsonElement(presetJson).jsonObject))
    }

    private fun panel(block: DesktopComposeUiTest.() -> Unit) = runDesktopComposeUiTest(600, 1000) {
        setContent { FrescoTheme { BrushSettingsContent(state) } }
        block()
    }

    private fun lastUpsert(): String = engine.commands.last { "UpsertBrush" in it }

    @Test fun requestsThePresetOfTheActiveBrush() = panel {
        assertTrue(engine.commands.any { it == """{"RequestBrushPreset":"p.wash"}""" }, engine.commands.joinToString())
    }

    @Test fun headerShowsNameAndSize() = panel {
        onNodeWithText("Brush settings").assertExists()
        onNodeWithText("Try this brush").assertExists()
        onNodeWithText("Watercolor wash soft").assertExists()
        onNodeWithText("180 px").assertExists()
    }

    @Test fun angleSpacingScatterSlidersEditPreset() = panel {
        onNodeWithText("8%").assertExists()
        onAllNodesWithTag("slider-track")[1].performTouchInput { click(Offset(width * 0.95f, centerY)) }
        mainClock.advanceTimeBy(1000)
        assertTrue("\"spacing\":0.09" in lastUpsert(), lastUpsert())
        onNodeWithText("9%").assertExists()
        onNodeWithText("Angle").assertExists()
        onNodeWithText("Scatter").assertExists()
    }

    @Test fun subPageShapeDynamicsEditsJitterControls() = panel {
        onNodeWithText("Shape dynamics").performClick()
        onNodeWithText("Size jitter").assertExists()
        onAllNodesWithTag("slider-track")[0].performTouchInput { click(Offset(width * 0.95f, centerY)) }
        mainClock.advanceTimeBy(1000)
        assertTrue(Regex("\"size_jitter\":\\{\"amount\":0\\.01").containsMatchIn(lastUpsert()), lastUpsert())
        onNodeWithContentDescription("Back").performClick()
        onNodeWithText("Spacing").assertExists()
    }

    @Test fun pressureDynamicsTogglesSizeRange() = panel {
        onNodeWithText("Pressure dynamics").performClick()
        onNodeWithText("Minimum size").assertExists()
        onNodeWithTag("toggle-Size").performClick()
        assertTrue("\"size_pressure_range\":null" in lastUpsert(), lastUpsert())
    }

    @Test fun tryThisBrushPadPaints() = panel {
        onNodeWithTag("try-pad").performTouchInput { down(Offset(20f, 40f)); moveBy(Offset(60f, 10f)); moveBy(Offset(60f, 10f)); up() }
        val cmd = engine.commands.last { "PadStroke" in it }
        assertTrue("\"samples\":[" in cmd && "\"pos\":[" in cmd, cmd)
    }

    @Test fun resetRestoresLibraryPreset() = panel {
        onAllNodesWithTag("slider-track")[1].performTouchInput { click(Offset(width * 0.95f, centerY)) }
        mainClock.advanceTimeBy(1000)
        onNodeWithContentDescription("Reset brush").performClick()
        assertTrue("\"spacing\":0.08" in lastUpsert(), lastUpsert())
        assertTrue(engine.commands.last() == """"PadClear"""" || engine.commands.any { "PadClear" in it })
    }

    @Test fun stylusPressureOpensCurveEditor() = panel {
        onNodeWithText("Stylus pressure").performClick()
        onNodeWithTag("pressure-curve").assertExists()
        onNodeWithText("Firm").performClick()
        assertTrue(engine.commands.last().startsWith("""{"SetPressureCurve":"""), engine.commands.last())
        assertEquals(3, state.pressureCurve.size)
    }
}
