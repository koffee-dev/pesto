package pesto.state

import pesto.engine.BrushInfo
import pesto.engine.EngineEvent
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class TouchShortcutStateTest {
    private var ticks = 0
    private val s = TouchShortcutState { ticks++ }

    @Test fun pressEntersPrimary() {
        s.press()
        assertEquals(ShortcutMode.Primary, s.mode)
    }

    @Test fun dragBeyondInnerRadiusEntersSecondary() {
        s.press()
        s.dragTo(20f)
        assertEquals(ShortcutMode.Primary, s.mode)
        s.dragTo(TouchShortcutState.INNER_RADIUS_DP + 1f)
        assertEquals(ShortcutMode.Secondary, s.mode)
        s.dragTo(10f)
        assertEquals(ShortcutMode.Primary, s.mode)
    }

    @Test fun releaseReturnsToIdle() {
        s.press(); s.dragTo(40f); s.release()
        assertEquals(ShortcutMode.Idle, s.mode)
    }

    @Test fun doubleTapLocksAndDoubleTapUnlocks() {
        s.press(); s.release(); s.press(); s.release(); s.doubleTap()
        assertEquals(ShortcutMode.Locked, s.mode)
        s.press(); s.release()
        assertEquals(ShortcutMode.Locked, s.mode, "a single tap keeps the lock")
        s.press(); s.release(); s.doubleTap()
        assertEquals(ShortcutMode.Idle, s.mode)
    }

    @Test fun everyModeChangeTicksHaptics() {
        s.press()          // Idle -> Primary
        s.dragTo(40f)      // -> Secondary
        s.dragTo(40f)      // no change
        s.release()        // -> Idle
        assertEquals(3, ticks)
    }

    @Test fun pixelBrushPrimaryErases() {
        assertEquals(ShortcutAction.EraseWithBrush, shortcutAction(FrescoTool.PixelBrush, ShortcutMode.Primary))
        assertEquals(ShortcutAction.EraseWithBrush, shortcutAction(FrescoTool.PixelBrush, ShortcutMode.Locked))
        assertEquals(ShortcutAction.None, shortcutAction(FrescoTool.PixelBrush, ShortcutMode.Secondary))
        assertEquals(ShortcutAction.None, shortcutAction(FrescoTool.PixelBrush, ShortcutMode.Idle))
        assertEquals(ShortcutAction.PaintClearColor, shortcutAction(FrescoTool.LiveBrush, ShortcutMode.Primary))
    }

    @Test fun vectorSecondaryTrims() {
        assertEquals(ShortcutAction.TrimStrokes, shortcutAction(FrescoTool.VectorBrush, ShortcutMode.Secondary))
        assertEquals(ShortcutAction.EraseWithBrush, shortcutAction(FrescoTool.VectorBrush, ShortcutMode.Primary))
    }

    @Test fun heldShortcutPersistsAcrossStrokes() {
        val engine = RecordingEngine()
        val st = EditorState(engine)
        st.onEvent(EngineEvent.Brushes(listOf(
            BrushInfo("pesto.sketch.pencil", "Pencil", "Sketching", 5f, 1f, 1f, 25f),
            BrushInfo("pesto.eraser.hard", "Hard Eraser", "Erasers", 30f, 1f, 1f, 20f),
        )))
        st.shortcut.press()
        st.beginStroke()                       // stroke A
        assertEquals(true, engine.lastEraser())
        assertTrue(engine.commands.last { "SetBrush" in it }.contains("pesto.sketch.pencil"), "erases with the same brush")
        st.endStroke()
        st.beginStroke()                       // stroke B
        assertEquals(true, engine.lastEraser())
        val before = engine.eraserCommands()
        st.shortcut.release()                  // finger lifts mid-stroke B
        assertEquals(before, engine.eraserCommands(), "nothing changes during stroke B")
        assertEquals(true, engine.lastEraser())
        st.endStroke()
        st.beginStroke()                       // stroke C paints
        assertEquals(false, engine.lastEraser())
        assertTrue(st.strokeActive)
    }
}
