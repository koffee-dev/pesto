package pesto.state

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

enum class ShortcutMode { Idle, Primary, Secondary, Locked }

enum class ShortcutAction { None, EraseWithBrush, PaintClearColor, TrimStrokes, Constrain, Nudge10px, AddToSelection, SubtractFromSelection }

/**
 * Fresco's Touch Shortcut: hold = primary, drag past the inner ring = secondary, double-tap =
 * lock the primary action until the next double-tap. Every mode change calls [haptics].
 */
class TouchShortcutState(private val haptics: () -> Unit) {
    var mode by mutableStateOf(ShortcutMode.Idle)
        private set

    private fun set(m: ShortcutMode) {
        if (m != mode) {
            mode = m
            haptics()
        }
    }

    fun press() {
        if (mode == ShortcutMode.Idle) set(ShortcutMode.Primary)
    }

    /** Finger moved while held; [distanceFromCentreDp] from the circle's centre. */
    fun dragTo(distanceFromCentreDp: Float) {
        if (mode == ShortcutMode.Primary || mode == ShortcutMode.Secondary) {
            set(if (distanceFromCentreDp > INNER_RADIUS_DP) ShortcutMode.Secondary else ShortcutMode.Primary)
        }
    }

    fun release() {
        if (mode != ShortcutMode.Locked) set(ShortcutMode.Idle)
    }

    fun doubleTap() = set(if (mode == ShortcutMode.Locked) ShortcutMode.Idle else ShortcutMode.Locked)

    companion object {
        const val INNER_RADIUS_DP = 28f
    }
}

/** Fresco's Touch Shortcut map (Help > Touch Shortcut): what each tool does in each mode. */
fun shortcutAction(tool: FrescoTool, mode: ShortcutMode): ShortcutAction {
    val secondary = mode == ShortcutMode.Secondary
    if (mode == ShortcutMode.Idle) return ShortcutAction.None
    return when (tool) {
        FrescoTool.PixelBrush -> if (secondary) ShortcutAction.None else ShortcutAction.EraseWithBrush
        FrescoTool.LiveBrush -> if (secondary) ShortcutAction.None else ShortcutAction.PaintClearColor
        FrescoTool.VectorBrush -> if (secondary) ShortcutAction.TrimStrokes else ShortcutAction.EraseWithBrush
        FrescoTool.MoveTransform -> if (secondary) ShortcutAction.Nudge10px else ShortcutAction.Constrain
        FrescoTool.Selection -> if (secondary) ShortcutAction.SubtractFromSelection else ShortcutAction.AddToSelection
        FrescoTool.Shapes -> if (secondary) ShortcutAction.None else ShortcutAction.Constrain
        else -> ShortcutAction.None
    }
}
