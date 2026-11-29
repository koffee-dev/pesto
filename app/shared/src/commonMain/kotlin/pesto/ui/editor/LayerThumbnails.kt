package pesto.ui.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.zIndex
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import kotlin.math.roundToInt
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import pesto.engine.LayerInfo
import pesto.state.EditorState
import pesto.ui.decodeImage
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.FrescoIcon
import pesto.ui.theme.Fresco
import pesto.ui.theme.FrescoMetrics

private val SelectedInner = Color(0xFFB5D3F7)

/** Thumbnail pitch: 62 dp tile + 11 dp gap, as captured. */
private val Pitch = 73.dp

/**
 * Fresco's floating layer stack beside the taskbar: 62 dp thumbnails, topmost layer first (the
 * engine lists layers bottom to top). Long-press and drag a thumbnail to reorder.
 */
@Composable
fun LayerThumbnails(state: EditorState, ui: UiState, modifier: Modifier = Modifier) {
    LaunchedEffect(state.layers, state.canUndo, state.canRedo) { state.requestThumbnails(124) }
    // Top-level entries only: a group shows as one thumbnail (its contents live in the Layers panel).
    val top = state.layers.filter { it.parent == null }
    val shown = top.asReversed()
    var dragId by remember { mutableStateOf<Long?>(null) }
    var dragDy by remember { mutableStateOf(0f) }
    val pitchPx = with(LocalDensity.current) { Pitch.toPx() }
    Column(
        modifier.width(80.dp).background(Fresco.colors.panel, RoundedCornerShape(2.dp)).padding(9.dp),
        verticalArrangement = Arrangement.spacedBy(11.dp),
    ) {
        for ((uiIndex, layer) in shown.withIndex()) {
            val dragging = dragId == layer.id
            Thumbnail(
                layer, state.thumbnails[layer.id], layer.id == state.activeLayer,
                Modifier.zIndex(if (dragging) 1f else 0f).offset { IntOffset(0, if (dragging) dragDy.roundToInt() else 0) }
                    .pointerInput(layer.id, shown.size) {
                        detectDragGesturesAfterLongPress(
                            onDragStart = { dragId = layer.id; dragDy = 0f; state.hapticTick() },
                            onDrag = { ch, d -> ch.consume(); dragDy += d.y },
                            onDragEnd = {
                                val target = (uiIndex + (dragDy / pitchPx).roundToInt()).coerceIn(0, shown.size - 1)
                                if (target != uiIndex) {
                                    state.moveLayer(layer.id, state.layers.indexOfFirst { it.id == shown[target].id })
                                    state.hapticTick()
                                }
                                dragId = null; dragDy = 0f
                            },
                            onDragCancel = { dragId = null; dragDy = 0f },
                        )
                    },
            ) { state.selectLayer(layer.id) }
        }
        var paperAnchor by remember { mutableStateOf(androidx.compose.ui.geometry.Rect.Zero) }
        PaperThumbnail(state.paperColor, Modifier.onGloballyPositioned { paperAnchor = it.boundsInWindow() }) { ui.openPaperColor(paperAnchor) }
    }
}

@Composable
private fun Thumbnail(layer: LayerInfo, png: ByteArray?, selected: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val bitmap = remember(png) { png?.let(::decodeImage) }
    Box(modifier.size(FrescoMetrics.thumb)) {
        Box(
            Modifier.matchParentSize()
                .clickable(interactionSource = null, indication = null, role = Role.Button, onClickLabel = null, onClick = onClick)
                .then(if (selected) Modifier.border(2.dp, Fresco.colors.accent).padding(2.dp).border(1.dp, SelectedInner) else Modifier),
        ) {
            Checkerboard(Modifier.matchParentSize())
            if (layer.isGroup) {
                Box(Modifier.matchParentSize().background(Fresco.colors.chip).semanticsLabel("Layer ${layer.name}"), contentAlignment = Alignment.Center) {
                    FrescoIcon(FrescoIcons.Layers, null, size = 28.dp)
                }
            } else if (bitmap != null) Image(bitmap, "Layer ${layer.name}", Modifier.matchParentSize(), contentScale = ContentScale.Fit)
            else Box(Modifier.matchParentSize().semanticsLabel("Layer ${layer.name}"))
        }
        if (!layer.visible) {
            Box(Modifier.align(Alignment.TopEnd).padding(3.dp).size(18.dp).background(Fresco.colors.chrome, CircleShape).testTag("hidden-badge-${layer.id}"),
                contentAlignment = Alignment.Center) {
                FrescoIcon(FrescoIcons.EyeOff, null, size = 12.dp)
            }
        }
    }
}

/** The document's paper, shown below the layers with Fresco's background badge; tap to recolour. */
@Composable
private fun PaperThumbnail(color: pesto.state.Hsva, modifier: Modifier, onClick: () -> Unit) {
    Box(modifier.size(FrescoMetrics.thumb).semanticsLabel("Background")
        .clickable(interactionSource = null, indication = null, role = Role.Button, onClick = onClick)) {
        Box(Modifier.matchParentSize().background(color.toColor()))
        Box(
            Modifier.align(Alignment.CenterStart).offset(x = (-6).dp).size(13.dp)
                .clip(CircleShape).background(Fresco.colors.chrome).border(1.dp, Fresco.colors.icon, CircleShape),
            contentAlignment = Alignment.Center,
        ) { FrescoIcon(FrescoIcons.PlaceImage, null, size = 8.dp) }
    }
}

@Composable
private fun Checkerboard(modifier: Modifier) {
    Canvas(modifier) {
        drawRect(Color.White)
        val cell = 6.dp.toPx()
        val light = Color(0xFFE6E6E6)
        var y = 0
        while (y * cell < size.height) {
            var x = y % 2
            while (x * cell < size.width) {
                drawRect(light, Offset(x * cell, y * cell), Size(cell, cell))
                x += 2
            }
            y++
        }
    }
}
