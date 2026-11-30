package pesto.ui.editor

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Rect
import pesto.ui.kit.PanelPositions
import pesto.ui.kit.ToastState

/** Transient popovers: at most one is open, and touching the canvas closes it. */
enum class Popover { Brushes, BrushSettings, Color, SizeWell, FlowWell, SmoothingWell, LayerActions, AddLayer, FrameActions, MotionSettings, WandTolerance, Feather, Help, Share, DocumentSettings }

/** Panels docked on the right; they stay open while drawing. */
enum class SidePanel { LayerProperties, Precision }

/** Settings > Experimental (debug tools for device checkpoints). */
class ExperimentalSettings {
    var latencyOverlay by mutableStateOf(false)
    var recording by mutableStateOf(false)
    /** 0 Light, 1 Medium, 2 Firm. */
    var pressurePreset by mutableStateOf(1)
    var lastReport by mutableStateOf<String?>(null)
}

/** Editor UI state that the engine never sees. */
class UiState {
    var popover by mutableStateOf<Popover?>(null)
        private set
    /** Window-pixel bounds of the control the open popover points at. */
    var popoverAnchor by mutableStateOf(Rect.Zero)
        private set
    var sidePanel by mutableStateOf<SidePanel?>(null)
    var fullScreen by mutableStateOf(false)
    var thumbnailsVisible by mutableStateOf(true)
    var dark by mutableStateOf(true)
    val toasts = ToastState()
    val positions = PanelPositions()
    val experimental = ExperimentalSettings()
    var settingsOpen by mutableStateOf(false)
    /** Frame the Frame actions menu was opened from (long-press on the Motion strip). */
    var frameMenuIndex by mutableStateOf(0)
    /** Brush settings floats beside the strip and stays open while drawing. */
    var brushSettingsOpen by mutableStateOf(false)

    /** The Color popover edits the paper colour (opened from the Background thumbnail). */
    var paperColor by mutableStateOf(false)
        private set

    /** Opens [p] pointing at [anchor], or closes it when it is already open. */
    fun toggle(p: Popover, anchor: Rect) {
        if (popover == p) close() else {
            paperColor = false
            popoverAnchor = anchor
            popover = p
        }
    }

    /** Opens [p] pointing at [anchor] (stays open if it already is). */
    fun open(p: Popover, anchor: Rect) {
        paperColor = false
        popoverAnchor = anchor
        popover = p
    }

    /** The Color popover for the paper colour. */
    fun openPaperColor(anchor: Rect) {
        popoverAnchor = anchor
        popover = Popover.Color
        paperColor = true
    }

    fun close() {
        popover = null
    }

    fun toggleSide(p: SidePanel) {
        sidePanel = if (sidePanel == p) null else p
    }

    /** Fresco's toast for features Pesto has not built yet. */
    fun notBuilt(name: String) = toasts.show("$name arrives in a later Pesto update")
}
