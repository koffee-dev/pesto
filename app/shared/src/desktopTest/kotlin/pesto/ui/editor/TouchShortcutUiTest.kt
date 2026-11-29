package pesto.ui.editor

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import pesto.state.ShortcutMode
import pesto.state.TouchShortcutState
import pesto.ui.kit.PanelPositions
import pesto.ui.theme.FrescoTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull

@OptIn(ExperimentalTestApi::class)
class TouchShortcutUiTest {
    @Test
    fun holdSlideDoubleTapAndMove() = runDesktopComposeUiTest(800, 600) {
        val state = TouchShortcutState {}
        val positions = PanelPositions()
        setContent { FrescoTheme { TouchShortcut(state, positions, DpOffset(40.dp, 400.dp)) } }
        val node = onNodeWithTag("touch-shortcut")
        node.performTouchInput { down(center) }
        assertEquals(ShortcutMode.Primary, state.mode)
        node.performTouchInput { moveBy(Offset(34f, 0f)) }
        assertEquals(ShortcutMode.Secondary, state.mode)
        node.performTouchInput { up() }
        assertEquals(ShortcutMode.Idle, state.mode)

        node.performTouchInput { down(center); up() }
        mainClock.advanceTimeBy(100)
        node.performTouchInput { down(center); up() }
        assertEquals(ShortcutMode.Locked, state.mode)

        mainClock.advanceTimeBy(1000)
        node.performTouchInput { down(center); moveBy(Offset(100f, -100f)); up() }
        assertEquals(ShortcutMode.Locked, state.mode, "moving the circle keeps the lock")
        assertNotNull(positions.get(TOUCH_SHORTCUT_ID))
        assertEquals(140f, positions.get(TOUCH_SHORTCUT_ID)!!.x.value, 1f)
    }
}
