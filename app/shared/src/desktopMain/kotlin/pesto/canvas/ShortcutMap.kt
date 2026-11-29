package pesto.canvas

import androidx.compose.ui.input.key.Key

/** Fresco's Windows keyboard shortcuts (see docs/research/fresco-feature-inventory.md section 4). */
enum class Shortcut {
    Undo, Redo, Fit, ZoomIn, ZoomOut, FlipHorizontal, FlipVertical, FullScreen,
    PixelBrush, LiveBrush, VectorBrush, LastBrush, Eraser, Transform, Lasso, Eyedropper, Fill, ColorPanel,
    NewLayer, ClearLayer, ToggleLayerVisibility, ToggleLayerLock, PreviousLayer, NextLayer,
    Home, Export, QuickExport, Deselect, InvertSelection,
}

/** What a primary-button mouse drag does while modifier keys are held. */
enum class DragMode { Draw, Pan, Rotate }

fun dragModeFor(spaceHeld: Boolean, rHeld: Boolean) = when {
    spaceHeld -> DragMode.Pan
    rHeld -> DragMode.Rotate
    else -> DragMode.Draw
}

fun shortcutFor(key: Key, ctrl: Boolean, shift: Boolean, alt: Boolean): Shortcut? = when {
    ctrl && shift -> when (key) {
        Key.Z -> Shortcut.Redo
        Key.H -> Shortcut.Home
        Key.S -> Shortcut.QuickExport
        Key.I -> Shortcut.InvertSelection
        Key.Delete, Key.Backspace -> Shortcut.ClearLayer
        else -> null
    }
    ctrl -> when (key) {
        Key.Z -> Shortcut.Undo
        Key.Zero -> Shortcut.Fit
        Key.Equals, Key.Plus, Key.NumPadAdd -> Shortcut.ZoomIn
        Key.Minus, Key.NumPadSubtract -> Shortcut.ZoomOut
        Key.N -> Shortcut.NewLayer
        Key.Comma -> Shortcut.ToggleLayerVisibility
        Key.L -> Shortcut.ToggleLayerLock
        Key.T -> Shortcut.Transform
        Key.D -> Shortcut.Deselect
        else -> null
    }
    alt && shift -> if (key == Key.S) Shortcut.Export else null
    alt -> when (key) {
        Key.LeftBracket -> Shortcut.PreviousLayer
        Key.RightBracket -> Shortcut.NextLayer
        else -> null
    }
    shift -> when (key) {
        Key.H -> Shortcut.FlipHorizontal
        Key.V -> Shortcut.FlipVertical
        Key.F -> Shortcut.FullScreen
        else -> null
    }
    else -> when (key) {
        Key.P -> Shortcut.PixelBrush
        Key.H -> Shortcut.LiveBrush
        Key.V -> Shortcut.VectorBrush
        Key.B -> Shortcut.LastBrush
        Key.E -> Shortcut.Eraser
        Key.L -> Shortcut.Lasso
        Key.I -> Shortcut.Eyedropper
        Key.G -> Shortcut.Fill
        Key.F6 -> Shortcut.ColorPanel
        else -> null
    }
}
