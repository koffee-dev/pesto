package pesto.canvas

import androidx.compose.ui.input.key.Key
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class ShortcutMapTest {
    @Test
    fun shortcutMapCoversFrescoKeys() {
        assertEquals(Shortcut.Undo, shortcutFor(Key.Z, ctrl = true, shift = false, alt = false))
        assertEquals(Shortcut.Redo, shortcutFor(Key.Z, ctrl = true, shift = true, alt = false))
        assertEquals(Shortcut.Fit, shortcutFor(Key.Zero, ctrl = true, shift = false, alt = false))
        assertEquals(Shortcut.ZoomIn, shortcutFor(Key.Equals, ctrl = true, shift = false, alt = false))
        assertEquals(Shortcut.ZoomOut, shortcutFor(Key.Minus, ctrl = true, shift = false, alt = false))
        assertEquals(Shortcut.FlipHorizontal, shortcutFor(Key.H, ctrl = false, shift = true, alt = false))
        assertEquals(Shortcut.Eraser, shortcutFor(Key.E, ctrl = false, shift = false, alt = false))
        assertEquals(Shortcut.PixelBrush, shortcutFor(Key.P, ctrl = false, shift = false, alt = false))
        assertEquals(Shortcut.LastBrush, shortcutFor(Key.B, ctrl = false, shift = false, alt = false))
        assertEquals(Shortcut.NewLayer, shortcutFor(Key.N, ctrl = true, shift = false, alt = false))
        assertEquals(Shortcut.ToggleLayerVisibility, shortcutFor(Key.Comma, ctrl = true, shift = false, alt = false))
        assertEquals(Shortcut.ToggleLayerLock, shortcutFor(Key.L, ctrl = true, shift = false, alt = false))
        assertEquals(Shortcut.ClearLayer, shortcutFor(Key.Delete, ctrl = true, shift = true, alt = false))
        assertEquals(Shortcut.PreviousLayer, shortcutFor(Key.LeftBracket, ctrl = false, shift = false, alt = true))
        assertEquals(Shortcut.NextLayer, shortcutFor(Key.RightBracket, ctrl = false, shift = false, alt = true))
        assertEquals(Shortcut.QuickExport, shortcutFor(Key.S, ctrl = true, shift = true, alt = false))
        assertEquals(Shortcut.Home, shortcutFor(Key.H, ctrl = true, shift = true, alt = false))
    }

    @Test
    fun unmappedKeysReturnNull() {
        assertNull(shortcutFor(Key.Q, ctrl = false, shift = false, alt = false))
    }

    @Test
    fun heldKeysSwitchMouseDragMode() {
        assertEquals(DragMode.Pan, dragModeFor(spaceHeld = true, rHeld = false))
        assertEquals(DragMode.Rotate, dragModeFor(spaceHeld = false, rHeld = true))
        assertEquals(DragMode.Draw, dragModeFor(spaceHeld = false, rHeld = false))
    }
}
