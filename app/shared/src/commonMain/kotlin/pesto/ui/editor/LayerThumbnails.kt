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

/** Fresco's floating layer stack beside the taskbar: 62 dp thumbnails, topmost layer first. */
@Composable
fun LayerThumbnails(state: EditorState, modifier: Modifier = Modifier) {
    LaunchedEffect(state.layers, state.canUndo, state.canRedo) { state.requestThumbnails(124) }
    Column(
        modifier.width(80.dp).background(Fresco.colors.panel, RoundedCornerShape(2.dp)).padding(9.dp),
        verticalArrangement = Arrangement.spacedBy(11.dp),
    ) {
        for (layer in state.layers) {
            Thumbnail(layer, state.thumbnails[layer.id], layer.id == state.activeLayer) { state.selectLayer(layer.id) }
        }
        PaperThumbnail()
    }
}

@Composable
private fun Thumbnail(layer: LayerInfo, png: ByteArray?, selected: Boolean, onClick: () -> Unit) {
    val bitmap = remember(png) { png?.let(::decodeImage) }
    Box(Modifier.size(FrescoMetrics.thumb)) {
        Box(
            Modifier.matchParentSize()
                .clickable(interactionSource = null, indication = null, role = Role.Button, onClickLabel = null, onClick = onClick)
                .then(if (selected) Modifier.border(2.dp, Fresco.colors.accent).padding(2.dp).border(1.dp, SelectedInner) else Modifier),
        ) {
            Checkerboard(Modifier.matchParentSize())
            if (bitmap != null) Image(bitmap, "Layer ${layer.name}", Modifier.matchParentSize(), contentScale = ContentScale.Fit)
            else Box(Modifier.matchParentSize().semanticsLabel("Layer ${layer.name}"))
        }
        if (!layer.visible) {
            Box(Modifier.align(Alignment.TopEnd).padding(3.dp).size(18.dp).background(Fresco.colors.chrome, CircleShape), contentAlignment = Alignment.Center) {
                FrescoIcon(FrescoIcons.EyeOff, null, size = 12.dp)
            }
        }
    }
}

/** The document's paper, shown below the layers with Fresco's background badge. */
@Composable
private fun PaperThumbnail() {
    Box(Modifier.size(FrescoMetrics.thumb).semanticsLabel("Background")) {
        Box(Modifier.matchParentSize().background(Color.White))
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
