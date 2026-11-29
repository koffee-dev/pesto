package pesto.ui.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import pesto.engine.LayerInfo
import pesto.state.EditorState
import pesto.ui.decodeImage
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.FrescoIcon
import pesto.ui.kit.FrescoText
import pesto.ui.kit.instantTaps
import pesto.ui.theme.Fresco
import pesto.ui.theme.FrescoMetrics
import kotlin.math.abs
import kotlin.math.roundToInt

/** Thumbnail pitch: 62 dp tile + 11 dp gap, as captured. */
private val Pitch = 73.dp
private val Gap = 11.dp
/** A drop this close (in slots) to a thumbnail's centre lands on it (group / into group). */
private const val ONTO = 0.3f

/**
 * Fresco's floating layer strip beside the taskbar, topmost layer first.
 *
 * - Tap a layer to select it; tap the selected layer again, or double-tap any layer, for Layer
 *   actions. Tapping a selected group opens it: the strip then shows only its layers, with a back
 *   button.
 * - Long-press and drag: drop between thumbnails to reorder, onto a layer to group the two, onto a
 *   group to move the layer inside.
 * - The strip grows upward from its captured position when there are many layers, then scrolls.
 */
@Composable
fun LayerThumbnails(state: EditorState, ui: UiState, preferredTop: Dp, areaHeight: Dp, modifier: Modifier = Modifier) {
    LaunchedEffect(state.layers, state.canUndo, state.canRedo) { state.requestThumbnails(124) }
    var openGroup by remember { mutableStateOf<Long?>(null) }
    if (openGroup != null && state.layers.none { it.id == openGroup && it.isGroup }) openGroup = null
    val shown = state.layers.filter { it.parent == openGroup }.asReversed()
    var dragId by remember { mutableStateOf<Long?>(null) }
    var dragDy by remember { mutableStateOf(0f) }
    val pitchPx = with(LocalDensity.current) { Pitch.toPx() }
    val anchors = remember { HashMap<Long, Rect>() }

    val tiles = shown.size + if (openGroup == null) 1 else 0
    val header = if (openGroup != null) 40.dp else 0.dp
    val content = Pitch * tiles - Gap + 18.dp + header
    val margin = 12.dp
    val top = preferredTop.coerceAtMost((areaHeight - margin - content).coerceAtLeast(margin))
    Column(
        modifier.padding(top = top).width(80.dp).heightIn(max = (areaHeight - top - margin).coerceAtLeast(Pitch))
            .background(Fresco.colors.panel, RoundedCornerShape(2.dp)).testTag("layer-strip"),
    ) {
        val group = state.layers.firstOrNull { it.id == openGroup }
        if (group != null) {
            Row(
                Modifier.fillMaxWidth().height(40.dp).clickable(interactionSource = null, indication = null, role = Role.Button) { openGroup = group.parent }
                    .padding(horizontal = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                FrescoIcon(FrescoIcons.Back, "Back to all layers", size = 16.dp)
                FrescoText(group.name, style = Fresco.type.secondary.copy(fontSize = 11.sp), color = Fresco.colors.text)
            }
        }
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(9.dp),
            verticalArrangement = Arrangement.spacedBy(Gap),
        ) {
            for ((uiIndex, layer) in shown.withIndex()) {
                val dragging = dragId == layer.id
                val selected = layer.id == state.activeLayer
                Thumbnail(
                    state, layer, selected,
                    Modifier.zIndex(if (dragging) 1f else 0f).offset { IntOffset(0, if (dragging) dragDy.roundToInt() else 0) }
                        .onGloballyPositioned { anchors[layer.id] = it.boundsInWindow() }
                        // Tap selects; tapping the selected layer (or a double tap) opens Layer actions;
                        // tapping the selected group opens it.
                        .instantTaps(layer.id) { double ->
                            val isActive = layer.id == state.activeLayer
                            when {
                                double -> ui.open(Popover.LayerActions, anchors[layer.id] ?: Rect.Zero)
                                !isActive -> state.selectLayer(layer.id)
                                layer.isGroup -> openGroup = layer.id
                                else -> ui.toggle(Popover.LayerActions, anchors[layer.id] ?: Rect.Zero)
                            }
                        }
                        .pointerInput(layer.id, shown.size) {
                            detectDragGesturesAfterLongPress(
                                onDragStart = { dragId = layer.id; dragDy = 0f; state.hapticTick() },
                                onDrag = { ch, d -> ch.consume(); dragDy += d.y },
                                onDragEnd = {
                                    drop(state, shown, uiIndex, dragDy / pitchPx)
                                    dragId = null; dragDy = 0f
                                },
                                onDragCancel = { dragId = null; dragDy = 0f },
                            )
                        },
                )
            }
            if (openGroup == null) {
                var paperAnchor by remember { mutableStateOf(Rect.Zero) }
                PaperThumbnail(state, Modifier.onGloballyPositioned { paperAnchor = it.boundsInWindow() }) { ui.openPaperColor(paperAnchor) }
            }
        }
    }
}

/** Ends a thumbnail drag of `slots` thumbnails (negative = up) from `from`. */
private fun drop(state: EditorState, shown: List<LayerInfo>, from: Int, slots: Float) {
    val k = slots.roundToInt()
    val target = (from + k).coerceIn(0, shown.lastIndex)
    if (k == 0 || target == from) return
    val moved = shown[from]
    val onto = shown[target]
    if (abs(slots - k) < ONTO && (from + k) in shown.indices) {
        if (onto.isGroup) state.moveInto(moved.id, onto.id, state.layers.count { it.parent == onto.id })
        else state.groupWith(moved.id, onto.id)
    } else {
        state.moveLayer(moved.id, state.layers.indexOfFirst { it.id == onto.id })
    }
    state.hapticTick()
}

@Composable
private fun Thumbnail(state: EditorState, layer: LayerInfo, selected: Boolean, modifier: Modifier) {
    Box(modifier.size(FrescoMetrics.thumb).semanticsLabel("Layer ${layer.name}"), contentAlignment = Alignment.Center) {
        LayerThumbImage(state, layer, selected, FrescoMetrics.thumb)
        if (!layer.visible) Badge(FrescoIcons.EyeOff, Modifier.align(Alignment.TopEnd).testTag("hidden-badge-${layer.id}"))
        if (layer.hasMask) Badge(FrescoIcons.Mask, Modifier.align(Alignment.BottomEnd))
        if (layer.clipped) Badge(FrescoIcons.ChevronDown, Modifier.align(Alignment.BottomStart))
    }
}

/**
 * A layer's thumbnail in a `tile`-sized box: the canvas area in document proportions with a fine,
 * light checkerboard for transparency and a thin outline (blue when selected); groups show a
 * folder tile with their layer count.
 */
@Composable
fun LayerThumbImage(state: EditorState, layer: LayerInfo, selected: Boolean, tile: Dp) {
    val bitmap = remember(state.thumbnails[layer.id]) { state.thumbnails[layer.id]?.let(::decodeImage) }
    val (dw, dh) = state.documentSize
    val aspect = if (dw > 0 && dh > 0) dw.toFloat() / dh else 1f
    val canvasW = if (aspect >= 1f) tile else tile * aspect
    val canvasH = if (aspect >= 1f) tile / aspect else tile
    Box(Modifier.size(tile), contentAlignment = Alignment.Center) {
        if (layer.isGroup) {
            Box(
                Modifier.matchParentSize().clip(RoundedCornerShape(4.dp)).background(Fresco.colors.chip)
                    .border(if (selected) 2.dp else 1.dp, if (selected) Fresco.colors.accent else Color(0xFF5A5A5A), RoundedCornerShape(4.dp)),
                contentAlignment = Alignment.Center,
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    FrescoIcon(FrescoIcons.Layers, null, size = (tile.value * 0.38f).dp)
                    FrescoText("${state.layers.count { it.parent == layer.id }}", style = Fresco.type.secondary.copy(fontSize = 11.sp))
                }
            }
        } else {
            // Only the canvas area (document proportions) shows transparency; no checker around it.
            Box(
                Modifier.size(canvasW, canvasH).testTag("thumb-canvas-${layer.id}").clipToBounds()
                    .border(if (selected) 2.dp else 1.dp, if (selected) Fresco.colors.accent else Color(0xFF5A5A5A)),
            ) {
                Canvas(Modifier.matchParentSize()) {
                    drawRect(Color.White)
                    val cell = 4.dp.toPx()
                    var y = 0
                    while (y * cell < size.height) {
                        var x = y % 2
                        while (x * cell < size.width) {
                            drawRect(Color(0xFFEFEFEF), Offset(x * cell, y * cell), Size(cell, cell))
                            x += 2
                        }
                        y++
                    }
                }
                if (bitmap != null) Image(bitmap, null, Modifier.matchParentSize(), contentScale = ContentScale.FillBounds)
            }
        }
    }
}

@Composable
private fun Badge(icon: androidx.compose.ui.graphics.vector.ImageVector, modifier: Modifier) {
    Box(modifier.padding(2.dp).size(16.dp).background(Fresco.colors.chrome, CircleShape), contentAlignment = Alignment.Center) {
        FrescoIcon(icon, null, size = 11.dp)
    }
}

/** The document's paper below the layers with Fresco's background badge; tap to recolour. */
@Composable
private fun PaperThumbnail(state: EditorState, modifier: Modifier, onClick: () -> Unit) {
    val (dw, dh) = state.documentSize
    val aspect = if (dw > 0 && dh > 0) dw.toFloat() / dh else 1f
    val tile = FrescoMetrics.thumb
    Box(
        modifier.size(tile).semanticsLabel("Background")
            .clickable(interactionSource = null, indication = null, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier.size(if (aspect >= 1f) tile else tile * aspect, if (aspect >= 1f) tile / aspect else tile)
                .background(state.paperColor.toColor()).border(1.dp, Color(0xFF5A5A5A)),
        )
        Box(
            Modifier.align(Alignment.CenterStart).offset(x = (-6).dp).size(13.dp)
                .clip(CircleShape).background(Fresco.colors.chrome).border(1.dp, Fresco.colors.icon, CircleShape),
            contentAlignment = Alignment.Center,
        ) { FrescoIcon(FrescoIcons.PlaceImage, null, size = 8.dp) }
    }
}
