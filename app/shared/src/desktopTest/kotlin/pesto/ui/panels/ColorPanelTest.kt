package pesto.ui.panels

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import pesto.state.EditorState
import pesto.state.Hsva
import pesto.state.RecordingEngine
import pesto.ui.theme.FrescoTheme
import kotlin.math.cos
import kotlin.math.sin
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class ColorPanelTest {
    private val engine = RecordingEngine()
    private val state = EditorState(engine).apply { setColor(Hsva(0f, 1f, 1f, 1f)) }

    private fun panel(block: DesktopComposeUiTest.() -> Unit) = runDesktopComposeUiTest(500, 1100) {
        setContent { FrescoTheme { ColorPanel(state) } }
        block()
    }

    @Test fun wheelHueDragChangesHue() = panel {
        onNodeWithTag("hue-ring").performTouchInput {
            val r = width * 0.45f
            // 120° counter-clockwise from 3 o'clock (green), as on Fresco's wheel.
            val a = Math.toRadians(120.0)
            val p = Offset(centerX + r * cos(a).toFloat(), centerY - r * sin(a).toFloat())
            down(p); up()
        }
        assertEquals(120f, state.color.h, 3f)
    }

    @Test fun squareDragChangesSaturationAndBrightness() = panel {
        onNodeWithTag("sb-square").performTouchInput { down(Offset(width * 0.25f, height * 0.75f)); moveBy(Offset(1f, 0f)); up() }
        assertEquals(0.25f, state.color.s, 0.03f)
        assertEquals(0.25f, state.color.v, 0.03f)
        assertEquals(0f, state.color.h, 0.5f, "hue kept")
    }

    @Test fun opacityBarSetsAlpha() = panel {
        onNodeWithTag("opacity-bar").performTouchInput { down(Offset(width * 0.5f, centerY)); up() }
        assertEquals(0.5f, state.color.a, 0.04f)
        onNodeWithText("50%").assertExists()
    }

    @Test fun hsbSlidersAndFieldsRoundTrip() = panel {
        onNodeWithText("HSB Sliders").performClick()
        onNodeWithTag("field-Hue").performTextReplacement("200")
        onNodeWithTag("field-Hue").performImeAction()
        assertEquals(200f, state.color.h, 0.5f)
        onNodeWithTag("field-Saturation").assertTextEquals("100")
        onNodeWithTag("track-Brightness").performTouchInput { down(Offset(width * 0.5f, centerY)); up() }
        assertEquals(0.5f, state.color.v, 0.03f)
        onNodeWithTag("field-Brightness").assertTextEquals("50")
    }

    @Test fun moreMenuSwitchesToRgbAndHex() = panel {
        onNodeWithText("HSB Sliders").performClick()
        onNodeWithContentDescription("Color model").performClick()
        onNodeWithText("Hex").performClick()
        onNodeWithTag("field-Hex").performTextReplacement("#1473E6")
        onNodeWithTag("field-Hex").performImeAction()
        val (r, g, b) = state.color.rgb()
        assertEquals(0x14 / 255f, r, 0.01f); assertEquals(0x73 / 255f, g, 0.01f); assertEquals(0xE6 / 255f, b, 0.01f)
        onNodeWithContentDescription("Color model").performClick()
        onNodeWithText("RGB").performClick()
        onNodeWithTag("field-Red").assertTextEquals("20")
    }

    @Test fun plusAddsCurrentColourToRecent() = panel {
        onNodeWithText("Recent").performClick()
        onNodeWithContentDescription("Add current color").performClick()
        assertEquals(1, state.recentColors.size)
        state.setColor(Hsva(240f, 1f, 1f, 1f))
        onNodeWithContentDescription("Recent color 1").performClick()
        assertEquals(0f, state.color.h, 0.5f)
    }

    @Test fun accordionKeepsOneOrMoreSectionsOpen() = panel {
        onNodeWithTag("hue-ring").assertExists()
        onNodeWithText("Color Wheel").performClick() // the only open section stays open
        onNodeWithTag("hue-ring").assertExists()
        onNodeWithText("HSB Sliders").performClick()
        onNodeWithText("Color Wheel").performClick()
        onNodeWithTag("hue-ring").assertDoesNotExist()
        onNodeWithTag("field-Hue").assertExists()
    }

    @Test fun editsSendColorToEngine() = panel {
        onNodeWithTag("opacity-bar").performTouchInput { down(Offset(width * 0.25f, centerY)); up() }
        assertTrue(engine.commands.last().startsWith("""{"SetColor":"""), engine.commands.last())
    }
}
