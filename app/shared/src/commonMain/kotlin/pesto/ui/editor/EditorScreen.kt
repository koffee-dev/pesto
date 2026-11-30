package pesto.ui.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.shape.RoundedCornerShape
import pesto.state.EditorState
import pesto.state.clockMs
import pesto.ui.kit.FrescoText
import kotlin.math.roundToInt
import pesto.ui.kit.ToastHost
import pesto.ui.panels.LayerPropertiesPanel
import pesto.ui.theme.Fresco
import pesto.ui.theme.FrescoMetrics

/**
 * Fresco 5.7's Windows editor: top bar, left tool column, floating options strip, right taskbar,
 * layer thumbnails and docked side panels around the canvas. [canvas] draws the engine's surface
 * into the modifier it is given.
 */
@Composable
fun EditorScreen(
    state: EditorState,
    ui: UiState,
    documentName: String,
    onHome: () -> Unit,
    onSettings: () -> Unit,
    onAddBrushes: () -> Unit = {},
    canvas: @Composable (Modifier) -> Unit,
) {
    val c = Fresco.colors
    LaunchedEffect(state.toast) {
        state.toast?.let { ui.toasts.show(it); state.toast = null }
    }
    val full = ui.fullScreen
    val top = if (full) 0.dp else FrescoMetrics.topBar
    val left = if (full) 0.dp else FrescoMetrics.column
    val right = if (full) 0.dp else FrescoMetrics.taskbar
    val side = if (full) null else ui.sidePanel

    BoxWithConstraints(Modifier.fillMaxSize().background(c.workspace)) {
        val height = maxHeight
        val workspace = Modifier.fillMaxSize().padding(top = top, start = left, end = right)
        Box(workspace) {
            canvas(Modifier.fillMaxSize())
            HoverCursor(state, Modifier.fillMaxSize())
            SelectionOverlay(state, Modifier.fillMaxSize())
            TransformOverlay(state, Modifier.fillMaxSize())
            state.loupe?.let { LoupeView(it) }
        }
        // Floating elements over the workspace.
        Box(workspace) {
            TouchShortcut(state.shortcut, ui.positions, DpOffset(40.dp, height - top - 40.dp - 76.dp))
            OptionsStrip(state, ui)
            if (ui.brushSettingsOpen && (state.frescoTool == pesto.state.FrescoTool.PixelBrush || state.frescoTool == pesto.state.FrescoTool.Eraser)) {
                pesto.ui.panels.BrushSettingsPanel(state, ui.positions)
            }
            if (state.motionEnabled) MotionBar(state, ui, Modifier.align(Alignment.BottomCenter).padding(bottom = 16.dp))
            SelectionBar(state, ui, Modifier.align(Alignment.BottomCenter).padding(bottom = if (state.motionEnabled) 150.dp else 16.dp))
            // Above the Motion bar when both are shown.
            TransformBar(state, Modifier.align(Alignment.BottomCenter).padding(bottom = if (state.motionEnabled) 150.dp else 16.dp))
        }
        if (!full) {
            TopBar(state, ui, documentName, onHome, onSettings)
            ToolColumn(state, ui, Modifier.padding(top = top))
            Row(Modifier.align(Alignment.TopEnd).padding(top = top).fillMaxHeight()) {
                // The floating layer strip is Fresco's whole layers UI; the Layers taskbar button
                // toggles it.
                if (ui.thumbnailsVisible) {
                    // Top edge sits 30 dp below the top of the taskbar's middle group, as captured.
                    val groupTop = (height - top - TaskbarMiddleGroupHeight) / 2
                    LayerThumbnails(state, ui, preferredTop = groupTop + 30.dp, areaHeight = height - top, modifier = Modifier.padding(end = 18.dp))
                }
                when (side) {
                    SidePanel.LayerProperties -> LayerPropertiesPanel(state)
                    else -> {}
                }
                Taskbar(state, ui)
            }
        } else {
            ExitFullScreenButton(ui, Modifier.align(Alignment.TopEnd).padding(8.dp))
        }
        if (ui.experimental.latencyOverlay) {
            LatencyOverlay(state, Modifier.align(Alignment.TopEnd).padding(top = top + 8.dp, end = right + 120.dp))
        }
        ToastHost(ui.toasts, Modifier.align(Alignment.TopCenter).padding(top = top + 16.dp))
        EditorPopovers(state, ui, onAddBrushes)
    }
}

/** Fresco's brush-outline hover cursor: a 1 dp white circle over a black one at the brush size. */
@Composable
private fun HoverCursor(state: EditorState, modifier: Modifier) {
    val h = state.hover ?: return
    val diameterPx = state.current.size * state.zoomPercent / 100f
    Canvas(modifier) {
        val r = (diameterPx / 2).coerceAtLeast(2f)
        val at = Offset(h.first, h.second)
        drawCircle(Color.Black.copy(alpha = 0.6f), r + 1.dp.toPx(), at, style = Stroke(1.dp.toPx()))
        drawCircle(Color.White, r, at, style = Stroke(1.dp.toPx()))
    }
}

/** Settings > Experimental latency overlay: input-to-present and frame time over the last 2 s. */
@Composable
fun LatencyOverlay(state: EditorState, modifier: Modifier = Modifier) {
    state.lastFrameStats // read so the overlay recomposes with every frame's stats
    val s = state.frameStats.summary(clockMs())
    Box(modifier.background(Color.Black.copy(alpha = 0.6f), RoundedCornerShape(4.dp)).padding(horizontal = 10.dp, vertical = 6.dp)) {
        FrescoText(
            "Latency p50 ${s.latencyP50.roundToInt()} ms · p95 ${s.latencyP95.roundToInt()} ms   Frame p95 ${s.frameP95.roundToInt()} ms",
            style = Fresco.type.value, color = Color.White,
        )
    }
}
