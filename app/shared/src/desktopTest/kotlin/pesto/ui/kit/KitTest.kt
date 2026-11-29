package pesto.ui.kit

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import pesto.ui.icons.FrescoIcons
import pesto.ui.theme.FrescoTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class KitTest {
    private fun kit(w: Int = 1280, h: Int = 800, block: DesktopComposeUiTest.() -> Unit) =
        androidx.compose.ui.test.v2.runDesktopComposeUiTest(w, h) { block() }

    private fun DesktopComposeUiTest.slider(value: () -> Float, set: (Float) -> Unit) = setContent {
        FrescoTheme {
            Box(Modifier.size(255.dp, 80.dp)) {
                SliderRow("Layer opacity", value(), 0f..100f, step = 1f, default = 100f,
                    format = { "${it.toInt()}" }, onChange = set)
            }
        }
    }

    @Test fun sliderTapRightOfThumbStepsUp() = kit {
        var v by mutableFloatStateOf(50f)
        slider({ v }) { v = it }
        onNodeWithTag("slider-track").performTouchInput { click(Offset(width * 0.9f, centerY)) }
        mainClock.advanceTimeBy(1000)
        assertEquals(51f, v)
    }

    @Test fun sliderDoubleTapThumbResets() = kit {
        var v by mutableFloatStateOf(30f)
        slider({ v }) { v = it }
        onNodeWithTag("slider-thumb").performTouchInput { doubleClick(center) }
        mainClock.advanceTimeBy(1000)
        assertEquals(100f, v)
    }

    @Test fun sliderTapValueOpensKeypad() = kit {
        var v by mutableFloatStateOf(30f)
        slider({ v }) { v = it }
        onNodeWithTag("slider-value").performClick()
        onNodeWithTag("keypad").assertExists()
        onNodeWithText("Done").assertExists()
    }

    @Test fun wellVerticalDragChangesValue() = kit {
        var v by mutableFloatStateOf(10f)
        setContent {
            FrescoTheme {
                Well("${v.toInt()}", FrescoIcons.Size, v, 1f..100f, onChange = { v = it }, onOpen = {}, dpPerUnit = 2f,
                    modifier = Modifier.testTag("well"))
            }
        }
        onNodeWithTag("well").performTouchInput {
            down(center); moveBy(Offset(0f, -20f)); moveBy(Offset(0f, -20f)); up()
        }
        assertEquals(30f, v, 0.6f)
    }

    @Test fun wellTapOpensPopover() = kit {
        var opened = false
        setContent { FrescoTheme { Well("6", null, 6f, 1f..100f, onChange = {}, onOpen = { opened = true }, modifier = Modifier.testTag("well")) } }
        onNodeWithTag("well").performClick()
        mainClock.advanceTimeBy(1000)
        assertTrue(opened)
    }

    @Test fun toggleFlips() = kit {
        var on by mutableStateOf(false)
        setContent { FrescoTheme { Toggle(on, { on = it }, Modifier.testTag("toggle")) } }
        onNodeWithTag("toggle").performClick()
        assertTrue(on)
        onNodeWithTag("toggle").assertIsOn()
    }

    @Test fun dropdownSelects() = kit {
        var sel by mutableIntStateOf(0)
        setContent { FrescoTheme { Dropdown(listOf("Normal", "Multiply", "Screen"), sel, { sel = it }, Modifier.testTag("dd")) } }
        onNodeWithTag("dd").performClick()
        onNodeWithText("Multiply").performClick()
        assertEquals(1, sel)
        onAllNodesWithText("Screen").assertCountEquals(0)
    }

    @Test fun popoverDismissesOnOutsideTap() = kit {
        var open by mutableStateOf(true)
        setContent {
            FrescoTheme {
                Box(Modifier.fillMaxSize().testTag("bg"))
                if (open) Popover(Rect(100f, 100f, 140f, 140f), PopoverSide.Right, onDismiss = { open = false }) {
                    Box(Modifier.size(200.dp, 120.dp)) { BasicText("inside") }
                }
            }
        }
        onNodeWithText("inside").assertExists()
        onNodeWithTag("bg").performTouchInput { click(Offset(1000f, 700f)) }
        waitForIdle()
        assertEquals(false, open)
    }

    @Test fun popoverClampsInsideWindow() = kit(1280, 800) {
        setContent {
            FrescoTheme {
                Popover(Rect(1270f, 780f, 1278f, 798f), PopoverSide.Right, onDismiss = {}) {
                    Box(Modifier.size(300.dp, 400.dp))
                }
            }
        }
        val b = onNodeWithTag("popover").fetchSemanticsNode().boundsInWindow
        assertTrue(b.left >= 8f && b.top >= 8f && b.right <= 1272f && b.bottom <= 792f, "popover at $b")
    }

    @Test fun floatingPanelRemembersPosition() = kit {
        val positions = PanelPositions()
        var show by mutableStateOf(true)
        setContent {
            FrescoTheme {
                if (show) FloatingPanel("brush", "Brush settings", DpOffset(200.dp, 100.dp), positions) {
                    Box(Modifier.size(200.dp, 200.dp))
                }
            }
        }
        onNodeWithTag("panel-handle").performTouchInput { down(center); moveBy(Offset(50f, 0f)); moveBy(Offset(50f, 0f)); up() }
        waitForIdle()
        val after = onNodeWithTag("floating-panel").fetchSemanticsNode().boundsInWindow
        show = false; waitForIdle(); show = true; waitForIdle()
        val recreated = onNodeWithTag("floating-panel").fetchSemanticsNode().boundsInWindow
        assertEquals(after.left, recreated.left)
        assertEquals(300f, positions.get("brush")!!.x.value, 1f)
    }

    @Test fun toastAutoHidesAfter2500ms() = kit {
        val toasts = ToastState()
        setContent { FrescoTheme { ToastHost(toasts) } }
        mainClock.autoAdvance = false
        toasts.show("Paint inside on", ToastStyle.Blue)
        mainClock.advanceTimeBy(100)
        onNodeWithText("Paint inside on").assertExists()
        mainClock.advanceTimeBy(2600)
        onNodeWithText("Paint inside on").assertDoesNotExist()
    }

    @Test fun keypadRejectsOutOfRange() = kit {
        var result: Float? = -1f
        setContent { FrescoTheme { NumericKeypad(50f, 1f..100f, onDone = { result = it }) } }
        onNodeWithText("⌫").performClick(); onNodeWithText("⌫").performClick()
        onNodeWithText("5").performClick(); onNodeWithText("0").performClick(); onNodeWithText("0").performClick()
        onNodeWithTag("keypad-display").assertTextEquals("500")
        onNodeWithText("Done").assertIsNotEnabled()
        onNodeWithText("⌫").performClick()
        onNodeWithText("Done").performClick()
        assertEquals(50f, result)
    }
}
