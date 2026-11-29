package pesto.ui.panels

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import pesto.engine.LayerInfo
import pesto.state.EditorState
import pesto.ui.decodeImage
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.*
import pesto.ui.theme.Fresco
import kotlin.math.roundToInt

private val RowHeight = 56.dp

/** One visible row: the layer, its nesting depth. */
private data class Row(val layer: LayerInfo, val depth: Int)

/** Rows top layer first, children indented under their group, collapsed groups' contents hidden. */
private fun rows(layers: List<LayerInfo>): List<Row> {
    val byId = layers.associateBy { it.id }
    fun depth(l: LayerInfo): Int = generateSequence(l.parent) { byId[it]?.parent }.count()
    fun hidden(l: LayerInfo): Boolean = generateSequence(l.parent) { byId[it]?.parent }.any { byId[it]?.collapsed == true }
    return layers.asReversed().filter { !hidden(it) }.map { Row(it, depth(it)) }
}

/**
 * Fresco's expanded Layers panel (docked right, 255 dp): rows with thumbnail, mask thumbnail,
 * name, visibility; groups indent and collapse; long-press drag reorders (dropping on a group puts
 * the layer inside it); "Select multiple" mode with Group / Merge / Hide / Delete.
 */
@Composable
fun LayersPanel(state: EditorState, modifier: Modifier = Modifier) {
    LaunchedEffect(state.layers, state.canUndo, state.canRedo) { state.requestThumbnails(124) }
    val visibleRows = rows(state.layers)
    var dragId by remember { mutableStateOf<Long?>(null) }
    var dragDy by remember { mutableStateOf(0f) }
    val rowPx = with(LocalDensity.current) { RowHeight.toPx() }
    SidePanel("Layers", modifier.testTag("layers-panel")) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), horizontalArrangement = Arrangement.End) {
            IconButton(FrescoIcons.AddLayer, "Add layer", state::addLayer, size = 36.dp, iconSize = 20.dp)
            IconButton(FrescoIcons.SelectMultiple, "Select multiple",
                { if (state.selectMultiple) state.endSelectMultiple() else state.startSelectMultiple() },
                selected = state.selectMultiple, size = 36.dp, iconSize = 20.dp)
        }
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            for ((index, row) in visibleRows.withIndex()) {
                val l = row.layer
                val dragging = dragId == l.id
                LayerRow(
                    state, row,
                    Modifier.zIndex(if (dragging) 1f else 0f).offset { IntOffset(0, if (dragging) dragDy.roundToInt() else 0) }
                        .pointerInput(l.id, visibleRows.size) {
                            detectDragGesturesAfterLongPress(
                                onDragStart = { dragId = l.id; dragDy = 0f; state.hapticTick() },
                                onDrag = { ch, d -> ch.consume(); dragDy += d.y },
                                onDragEnd = {
                                    val target = (index + (dragDy / rowPx).roundToInt()).coerceIn(0, visibleRows.size - 1)
                                    if (target != index) {
                                        drop(state, l, visibleRows[target].layer, movingUp = target < index)
                                        state.hapticTick()
                                    }
                                    dragId = null; dragDy = 0f
                                },
                                onDragCancel = { dragId = null; dragDy = 0f },
                            )
                        },
                )
            }
        }
        if (state.selectMultiple) {
            Row(
                Modifier.fillMaxWidth().background(Fresco.colors.chrome).padding(8.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                PillButton("Group", enabled = state.selectedLayers.isNotEmpty()) { state.groupSelection() }
                PillButton("Merge", enabled = state.selectedLayers.size >= 2) { state.mergeSelection() }
                PillButton("Hide", enabled = state.selectedLayers.isNotEmpty()) { state.hideSelection() }
                PillButton("Delete", enabled = state.selectedLayers.isNotEmpty()) { state.deleteSelection() }
            }
        }
    }
}

/** Drops `moved` onto the row of `onto`: into a group (on top of its contents), else beside it. */
private fun drop(state: EditorState, moved: LayerInfo, onto: LayerInfo, movingUp: Boolean) {
    if (onto.id == moved.id) return
    if (onto.isGroup) {
        val children = state.layers.count { it.parent == onto.id && it.id != moved.id }
        state.moveInto(moved.id, onto.id, children)
        return
    }
    val siblings = state.layers.filter { it.parent == onto.parent && it.id != moved.id }
    val at = siblings.indexOfFirst { it.id == onto.id }.coerceAtLeast(0)
    state.moveInto(moved.id, onto.parent, if (movingUp) at + 1 else at)
}

@Composable
private fun LayerRow(state: EditorState, row: Row, modifier: Modifier) {
    val c = Fresco.colors
    val l = row.layer
    val active = l.id == state.activeLayer
    val selected = l.id in state.selectedLayers
    Row(
        modifier.testTag("layer-row-${l.id}").fillMaxWidth().height(RowHeight)
            .background(if (active && !state.selectMultiple) c.selectedTile else Color.Transparent)
            .clickable(interactionSource = null, indication = null, role = Role.Button) {
                if (state.selectMultiple) state.toggleLayerSelection(l.id) else state.selectLayer(l.id)
            }
            .padding(start = 8.dp + 16.dp * row.depth, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (state.selectMultiple) {
            Box(
                Modifier.size(18.dp).clip(CircleShape).background(if (selected) c.accent else Color.Transparent).border(1.5.dp, c.icon, CircleShape),
                contentAlignment = Alignment.Center,
            ) { if (selected) FrescoIcon(FrescoIcons.Check, null, size = 12.dp, tint = Color.White) }
            Spacer(Modifier.width(6.dp))
        }
        if (l.isGroup) {
            IconButton(if (l.collapsed) FrescoIcons.Chevron else FrescoIcons.ChevronDown, if (l.collapsed) "Expand ${l.name}" else "Collapse ${l.name}",
                { state.setCollapsed(l.id, !l.collapsed) }, Modifier.testTag("collapse-${l.id}"), size = 28.dp, iconSize = 14.dp)
        } else {
            Spacer(Modifier.width(28.dp)) // aligns with group rows' collapse arrow
        }
        val editingMask = active && state.editTarget == "Mask"
        Thumb(
            state.thumbnails[l.id], l.isGroup, "Layer ${l.name}",
            outlined = active && !editingMask && l.hasMask,
        ) { state.selectLayer(l.id); state.setEditTarget(false) }
        if (l.hasMask) {
            Spacer(Modifier.width(4.dp))
            MaskThumb("Mask ${l.name}", outlined = editingMask, enabled = l.maskEnabled) { state.selectLayer(l.id); state.setEditTarget(true) }
        }
        Spacer(Modifier.width(8.dp))
        if (l.clipped) FrescoIcon(FrescoIcons.ChevronDown, "Clipped", size = 12.dp)
        FrescoText(l.name, Modifier.weight(1f).testTag("layer-name-${l.id}"), style = Fresco.type.label)
        if (l.locked) FrescoIcon(FrescoIcons.Lock, "Locked", size = 14.dp)
        IconButton(if (l.visible) FrescoIcons.Eye else FrescoIcons.EyeOff, "Visibility ${l.name}", { state.toggleVisible(l.id) }, size = 32.dp, iconSize = 18.dp)
    }
}

@Composable
private fun Thumb(png: ByteArray?, group: Boolean, description: String, outlined: Boolean, onClick: () -> Unit) {
    val bitmap = remember(png) { png?.let(::decodeImage) }
    Box(
        Modifier.size(44.dp).semantics { contentDescription = description }
            .border(if (outlined) 2.dp else 1.dp, if (outlined) Fresco.colors.accent else Fresco.colors.panelBorder)
            .clickable(interactionSource = null, indication = null, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        if (group) {
            FrescoIcon(FrescoIcons.Layers, null, size = 22.dp)
        } else {
            Canvas(Modifier.matchParentSize()) {
                drawRect(Color.White)
                val cell = 5.dp.toPx()
                var y = 0
                while (y * cell < size.height) {
                    var x = y % 2
                    while (x * cell < size.width) { drawRect(Color(0xFFE6E6E6), Offset(x * cell, y * cell), Size(cell, cell)); x += 2 }
                    y++
                }
            }
            if (bitmap != null) Image(bitmap, null, Modifier.matchParentSize(), contentScale = ContentScale.Fit)
        }
    }
}

@Composable
private fun MaskThumb(description: String, outlined: Boolean, enabled: Boolean, onClick: () -> Unit) {
    Box(
        Modifier.size(44.dp).semantics { contentDescription = description }.background(Color.White)
            .border(if (outlined) 2.dp else 1.dp, if (outlined) Fresco.colors.accent else Fresco.colors.panelBorder)
            .clickable(interactionSource = null, indication = null, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        FrescoIcon(FrescoIcons.Mask, null, size = 20.dp, tint = Color(0xFF555555))
        if (!enabled) FrescoIcon(FrescoIcons.Close, "Mask disabled", size = 28.dp, tint = Color(0xFFE34850))
    }
}
