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
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import pesto.engine.LayerInfo
import pesto.ui.editor.LayerThumbImage
import pesto.ui.editor.Popover
import pesto.ui.editor.UiState
import kotlin.math.abs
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
fun LayersPanel(state: EditorState, ui: UiState, modifier: Modifier = Modifier) {
    LaunchedEffect(state.layers, state.canUndo, state.canRedo) { state.requestThumbnails(124) }
    val visibleRows = rows(state.layers)
    var dragId by remember { mutableStateOf<Long?>(null) }
    var dragDy by remember { mutableStateOf(0f) }
    val rowPx = with(LocalDensity.current) { RowHeight.toPx() }
    val anchors = remember { HashMap<Long, Rect>() }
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
                val menu = { ui.open(Popover.LayerActions, anchors[l.id] ?: Rect.Zero) }
                LayerRow(
                    state, row, menu,
                    Modifier.onGloballyPositioned { anchors[l.id] = it.boundsInWindow() }.zIndex(if (dragging) 1f else 0f).offset { IntOffset(0, if (dragging) dragDy.roundToInt() else 0) }
                        .pointerInput(l.id, visibleRows.size) {
                            detectDragGesturesAfterLongPress(
                                onDragStart = { dragId = l.id; dragDy = 0f; state.hapticTick() },
                                onDrag = { ch, d -> ch.consume(); dragDy += d.y },
                                onDragEnd = {
                                    val slots = dragDy / rowPx
                                    val k = slots.roundToInt()
                                    val target = (index + k).coerceIn(0, visibleRows.size - 1)
                                    if (target != index) {
                                        drop(state, l, visibleRows[target].layer, movingUp = target < index, onto = abs(slots - k) < ONTO_ROW)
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

/** A drop this close (in rows) to a row's centre lands on it. */
private const val ONTO_ROW = 0.3f

/**
 * Ends a row drag on the row of `target`: on a group it moves inside (on top of its contents), on
 * a layer it groups the two (`onto`), otherwise it takes that row's place.
 */
private fun drop(state: EditorState, moved: LayerInfo, target: LayerInfo, movingUp: Boolean, onto: Boolean) {
    if (target.id == moved.id || state.layers.any { it.id == target.id && isInside(state, target.id, moved.id) }) return
    if (onto && target.isGroup) {
        val children = state.layers.count { it.parent == target.id && it.id != moved.id }
        state.moveInto(moved.id, target.id, children)
        return
    }
    if (onto) {
        state.groupWith(moved.id, target.id)
        return
    }
    val onto = target
    val siblings = state.layers.filter { it.parent == onto.parent && it.id != moved.id }
    val at = siblings.indexOfFirst { it.id == onto.id }.coerceAtLeast(0)
    state.moveInto(moved.id, onto.parent, if (movingUp) at + 1 else at)
}

/** Whether `id` is inside group `ancestor` (a group cannot be dropped into its own contents). */
private fun isInside(state: EditorState, id: Long, ancestor: Long): Boolean {
    var p = state.layers.firstOrNull { it.id == id }?.parent
    while (p != null) {
        if (p == ancestor) return true
        p = state.layers.firstOrNull { it.id == p }?.parent
    }
    return false
}

@Composable
private fun LayerRow(state: EditorState, row: Row, openMenu: () -> Unit, modifier: Modifier) {
    val c = Fresco.colors
    val l = row.layer
    val active = l.id == state.activeLayer
    val selected = l.id in state.selectedLayers
    Row(
        modifier.testTag("layer-row-${l.id}").fillMaxWidth().height(RowHeight)
            .background(if (active && !state.selectMultiple) c.selectedTile else Color.Transparent)
            // Tap: select (or toggle in Select multiple); tap the selected row or double-tap: Layer actions.
            .instantTaps(l.id) { double ->
                when {
                    state.selectMultiple -> state.toggleLayerSelection(l.id)
                    double -> openMenu()
                    l.id != state.activeLayer -> state.selectLayer(l.id)
                    else -> openMenu()
                }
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
        Thumb(state, l, "Layer ${l.name}", outlined = active && !editingMask && l.hasMask) {
            if (state.selectMultiple) state.toggleLayerSelection(l.id) else { state.selectLayer(l.id); state.setEditTarget(false) }
        }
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
private fun Thumb(state: EditorState, layer: LayerInfo, description: String, outlined: Boolean, onClick: () -> Unit) {
    Box(
        Modifier.size(44.dp).semantics { contentDescription = description }
            .clickable(interactionSource = null, indication = null, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { LayerThumbImage(state, layer, outlined, 44.dp) }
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
