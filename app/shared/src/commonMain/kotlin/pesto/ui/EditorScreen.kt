package pesto.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import pesto.engine.LayerInfo
import pesto.state.EditorState
import pesto.state.Tool
import kotlin.math.roundToInt

/** Decodes PNG/JPEG bytes for display (platform image decoders). */
expect fun decodeImage(bytes: ByteArray): ImageBitmap?

private enum class Popover { None, Brushes, Color, LayerOptions }

/**
 * The editor: canvas with Fresco's arrangement around it (tools on the left, layers on the right,
 * home/undo/redo along the top). Visual styling is refined in the Fresco UI project.
 */
@Composable
fun EditorScreen(
    state: EditorState,
    documentName: String,
    onHome: () -> Unit,
    onDebug: () -> Unit,
    canvas: @Composable (Modifier) -> Unit,
) {
    var popover by remember { mutableStateOf(Popover.None) }
    Box(Modifier.fillMaxSize().background(PestoColors.Chrome)) {
        Column(Modifier.fillMaxSize()) {
            TopBar(state, documentName, onHome, onDebug)
            Row(Modifier.fillMaxSize()) {
                LeftToolbar(state, popover) { popover = if (popover == it) Popover.None else it }
                Box(Modifier.weight(1f).fillMaxHeight()) {
                    canvas(Modifier.fillMaxSize())
                    when (popover) {
                        Popover.Brushes -> BrushList(state) { popover = Popover.None }
                        Popover.Color -> Box(Modifier.padding(8.dp)) { ColorPicker(state.color, state::setColor) }
                        Popover.LayerOptions -> Box(Modifier.align(Alignment.TopEnd).padding(8.dp)) { LayerOptions(state) }
                        Popover.None -> {}
                    }
                    Toast(state, Modifier.align(Alignment.BottomCenter))
                }
                RightTaskbar(state, popover == Popover.LayerOptions) {
                    popover = if (popover == Popover.LayerOptions) Popover.None else Popover.LayerOptions
                }
            }
        }
    }
}

@Composable
private fun TopBar(state: EditorState, name: String, onHome: () -> Unit, onDebug: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().height(48.dp).background(PestoColors.Chrome).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(Glyph.Home, onHome)
        IconButton(Glyph.Undo, state::undo, enabled = state.canUndo)
        IconButton(Glyph.Redo, state::redo, enabled = state.canRedo)
        Spacer(Modifier.weight(1f))
        Text(name, color = PestoColors.Text, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Spacer(Modifier.weight(1f))
        IconButton(Glyph.Gear, onDebug)
    }
}

@Composable
private fun LeftToolbar(state: EditorState, open: Popover, toggle: (Popover) -> Unit) {
    val s = state.current
    Column(
        Modifier.width(64.dp).fillMaxHeight().background(PestoColors.Panel).padding(vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        IconButton(Glyph.Brush, {
            if (state.tool != Tool.Brush) state.selectTool(Tool.Brush) else toggle(Popover.Brushes)
        }, selected = state.tool == Tool.Brush)
        IconButton(Glyph.Eraser, {
            if (state.tool != Tool.Eraser) state.selectTool(Tool.Eraser) else toggle(Popover.Brushes)
        }, selected = state.tool == Tool.Eraser)
        Box(
            Modifier
                .padding(top = 6.dp)
                .size(34.dp)
                .clip(CircleShape)
                .background(state.color.toColor())
                .border(2.dp, if (open == Popover.Color) PestoColors.Accent else PestoColors.Icon, CircleShape)
                .clickable { toggle(Popover.Color) },
        )
        Spacer(Modifier.height(12.dp))
        val defaults = state.brushes.firstOrNull { it.id == state.activeBrushId }
        DragValue("Size", s.size, 1f..500f, defaults?.defaultSize ?: 12f, state::setSize, { "${it.roundToInt()}" }, pxPerUnit = 2f)
        DragValue("Flow", s.flow * 100f, 1f..100f, (defaults?.defaultFlow ?: 1f) * 100f, { state.setFlow(it / 100f) }, { "${it.roundToInt()}%" }, pxPerUnit = 2f)
        DragValue("Smooth", s.smoothing, 0f..100f, defaults?.defaultSmoothing ?: 30f, state::setSmoothing, { "${it.roundToInt()}" }, pxPerUnit = 2f)
    }
}

@Composable
private fun BrushList(state: EditorState, close: () -> Unit) {
    val erasing = state.tool == Tool.Eraser
    val groups = state.brushes.filter { (it.category == "Erasers") == erasing }.groupBy { it.category }
    LazyColumn(
        Modifier
            .padding(8.dp)
            .width(220.dp)
            .fillMaxHeight(0.8f)
            .clip(RoundedCornerShape(10.dp))
            .background(PestoColors.Panel)
            .border(1.dp, PestoColors.Divider, RoundedCornerShape(10.dp))
            .padding(8.dp),
    ) {
        groups.forEach { (category, brushes) ->
            item { Text(category, color = PestoColors.TextDim, fontSize = 11.sp, modifier = Modifier.padding(top = 8.dp, bottom = 4.dp)) }
            items(brushes, key = { it.id }) { b ->
                val selected = b.id == state.activeBrushId
                Text(
                    b.name,
                    color = if (selected) PestoColors.Accent else PestoColors.Text,
                    fontSize = 14.sp,
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (selected) PestoColors.PanelRaised else Color.Transparent)
                        .clickable { state.selectBrush(b.id); close() }
                        .padding(horizontal = 8.dp, vertical = 8.dp),
                )
            }
        }
    }
}

@Composable
private fun RightTaskbar(state: EditorState, optionsOpen: Boolean, toggleOptions: () -> Unit) {
    LaunchedEffect(state.layers) { state.requestThumbnails(96) }
    Column(
        Modifier.width(84.dp).fillMaxHeight().background(PestoColors.Panel).padding(6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        IconButton(Glyph.Plus, state::addLayer)
        IconButton(Glyph.More, toggleOptions, selected = optionsOpen)
        LazyColumn(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            // Top layer first, like Fresco's layer stack.
            items(state.layers.reversed(), key = { it.id }) { layer -> LayerThumb(state, layer) }
        }
    }
}

@Composable
private fun LayerThumb(state: EditorState, layer: LayerInfo) {
    val active = layer.id == state.activeLayer
    val png = state.thumbnails[layer.id]
    val bitmap = remember(png) { png?.let(::decodeImage) }
    Box(
        Modifier
            .size(68.dp)
            .clip(RoundedCornerShape(6.dp))
            .background(Color.White)
            .border(if (active) 2.dp else 1.dp, if (active) PestoColors.Accent else PestoColors.Divider, RoundedCornerShape(6.dp))
            .clickable { state.selectLayer(layer.id) },
    ) {
        bitmap?.let { Image(it, layer.name, Modifier.fillMaxSize().padding(3.dp)) }
        if (!layer.visible) Box(Modifier.align(Alignment.Center)) { Icon(Glyph.EyeOff, tint = PestoColors.Danger) }
        if (layer.locked) Box(Modifier.align(Alignment.BottomEnd).padding(2.dp)) { Icon(Glyph.Lock, tint = PestoColors.Danger, size = 14.dp) }
    }
}

@Composable
private fun LayerOptions(state: EditorState) {
    val layer = state.layers.firstOrNull { it.id == state.activeLayer } ?: return
    Column(
        Modifier
            .width(240.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(PestoColors.Panel)
            .border(1.dp, PestoColors.Divider, RoundedCornerShape(10.dp))
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(layer.name, color = PestoColors.Text, fontSize = 14.sp)
        Text("Opacity ${(layer.opacity * 100).roundToInt()}%", color = PestoColors.TextDim, fontSize = 12.sp)
        BarSlider(layer.opacity, { state.setLayerOpacity(layer.id, it) })
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            IconButton(if (layer.visible) Glyph.Eye else Glyph.EyeOff, { state.toggleVisible(layer.id) })
            IconButton(Glyph.Lock, { state.toggleLock(layer.id) }, selected = layer.locked)
            IconButton(Glyph.AlphaLock, { state.toggleAlphaLock(layer.id) }, selected = layer.alphaLock)
            IconButton(Glyph.Clear, { state.clearLayer(layer.id) })
            IconButton(Glyph.Trash, { state.deleteLayer(layer.id) }, enabled = state.layers.size > 1)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            val idx = state.layers.indexOfFirst { it.id == layer.id }
            IconButton(Glyph.Up, { state.moveLayer(layer.id, idx + 1) }, enabled = idx < state.layers.size - 1)
            IconButton(Glyph.Down, { state.moveLayer(layer.id, idx - 1) }, enabled = idx > 0)
        }
    }
}

@Composable
private fun Toast(state: EditorState, modifier: Modifier) {
    val msg = state.toast ?: return
    LaunchedEffect(msg) {
        delay(2500)
        if (state.toast == msg) state.toast = null
    }
    Text(
        msg,
        color = PestoColors.Text,
        fontSize = 13.sp,
        modifier = modifier
            .padding(bottom = 24.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(Color(0xE0202020))
            .padding(horizontal = 16.dp, vertical = 8.dp),
    )
}
