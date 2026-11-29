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
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt

/** A saved document as the home screen lists it. */
data class DocumentEntry(val path: String, val name: String, val thumbnail: ByteArray?)

/** A new-document size preset (from Fresco's format list; sizes in px). */
data class SizePreset(val name: String, val width: Int, val height: Int, val dpi: Float)

fun sizePresets(screenW: Int, screenH: Int): List<SizePreset> {
    fun inch(w: Double, h: Double, dpi: Int) = (w * dpi).roundToInt() to (h * dpi).roundToInt()
    fun mm(w: Double, h: Double, dpi: Int) = inch(w / 25.4, h / 25.4, dpi)
    val letter = inch(8.5, 11.0, 300)
    val a4 = mm(210.0, 297.0, 300)
    // Comic Book is 600 ppi in Fresco; capped to the engine's 8192 px limit.
    val comic = inch(6.625, 10.125, 600).let { (w, h) -> val s = minOf(1.0, 8192.0 / h); (w * s).roundToInt() to (h * s).roundToInt() }
    return listOf(
        SizePreset("Screen size", screenW, screenH, 132f),
        SizePreset("Letter", letter.first, letter.second, 300f),
        SizePreset("A4", a4.first, a4.second, 300f),
        SizePreset("Comic Book", comic.first, comic.second, 600f),
        SizePreset("Square", 2048, 2048, 300f),
    )
}

@Composable
fun DocumentListScreen(
    documents: List<DocumentEntry>,
    presets: List<SizePreset>,
    onOpen: (DocumentEntry) -> Unit,
    onCreate: (SizePreset) -> Unit,
    onDelete: (DocumentEntry) -> Unit,
    onImport: () -> Unit,
) {
    var picking by remember { mutableStateOf(false) }
    var confirmDelete by remember { mutableStateOf<DocumentEntry?>(null) }
    Column(Modifier.fillMaxSize().background(PestoColors.Home).padding(24.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Your files", color = PestoColors.Text, fontSize = 22.sp)
            Spacer(Modifier.weight(1f))
            HomeButton("Import image", onImport)
            Spacer(Modifier.width(8.dp))
            HomeButton("Create new", { picking = !picking }, primary = true)
        }
        if (picking) PresetPicker(presets, onPick = { picking = false; onCreate(it) })
        LazyVerticalGrid(GridCells.Adaptive(180.dp), Modifier.padding(top = 16.dp), horizontalArrangement = Arrangement.spacedBy(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            items(documents, key = { it.path }) { doc ->
                Column(Modifier.clickable { onOpen(doc) }) {
                    Box(
                        Modifier.fillMaxWidth().aspectRatio(4f / 3f).clip(RoundedCornerShape(8.dp)).background(PestoColors.Panel),
                        contentAlignment = Alignment.Center,
                    ) {
                        val bmp = remember(doc.thumbnail) { doc.thumbnail?.let(::decodeImage) }
                        bmp?.let { Image(it, doc.name, Modifier.fillMaxSize().padding(6.dp)) }
                        Box(Modifier.align(Alignment.TopEnd).padding(4.dp)) {
                            pesto.ui.kit.IconButton(pesto.ui.icons.FrescoIcons.Trash, "Delete", { confirmDelete = doc }, size = 32.dp)
                        }
                    }
                    Text(doc.name, color = PestoColors.Text, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 6.dp))
                }
            }
        }
    }
    confirmDelete?.let { doc ->
        Box(Modifier.fillMaxSize().background(Color(0x99000000)).clickable { confirmDelete = null }, contentAlignment = Alignment.Center) {
            Column(Modifier.width(320.dp).clip(RoundedCornerShape(10.dp)).background(PestoColors.Panel).padding(20.dp)) {
                Text("Delete \"${doc.name}\"?", color = PestoColors.Text, fontSize = 16.sp)
                Text("This can't be undone.", color = PestoColors.TextDim, fontSize = 13.sp, modifier = Modifier.padding(top = 6.dp))
                Row(Modifier.padding(top = 16.dp)) {
                    Spacer(Modifier.weight(1f))
                    HomeButton("Cancel", { confirmDelete = null })
                    Spacer(Modifier.width(8.dp))
                    HomeButton("Delete", { onDelete(doc); confirmDelete = null }, primary = true, danger = true)
                }
            }
        }
    }
}

@Composable
private fun PresetPicker(presets: List<SizePreset>, onPick: (SizePreset) -> Unit) {
    var w by remember { mutableStateOf("2000") }
    var h by remember { mutableStateOf("2000") }
    Row(Modifier.padding(top = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        presets.forEach { p ->
            Column(
                Modifier.clip(RoundedCornerShape(8.dp)).background(PestoColors.Panel).clickable { onPick(p) }.padding(12.dp),
            ) {
                Text(p.name, color = PestoColors.Text, fontSize = 13.sp)
                Text("${p.width} x ${p.height} px", color = PestoColors.TextDim, fontSize = 11.sp)
            }
        }
        Column(Modifier.clip(RoundedCornerShape(8.dp)).background(PestoColors.Panel).padding(12.dp)) {
            Text("Custom", color = PestoColors.Text, fontSize = 13.sp)
            Row(verticalAlignment = Alignment.CenterVertically) {
                NumberField(w) { w = it }
                Text(" x ", color = PestoColors.TextDim, fontSize = 11.sp)
                NumberField(h) { h = it }
                Spacer(Modifier.width(6.dp))
                val cw = w.toIntOrNull()?.coerceIn(1, 8192)
                val ch = h.toIntOrNull()?.coerceIn(1, 8192)
                HomeButton("Go", { if (cw != null && ch != null) onPick(SizePreset("Custom", cw, ch, 300f)) }, primary = true)
            }
        }
    }
}

@Composable
private fun NumberField(value: String, onChange: (String) -> Unit) {
    BasicTextField(
        value,
        { v -> onChange(v.filter(Char::isDigit).take(4)) },
        singleLine = true,
        textStyle = TextStyle(color = PestoColors.Text, fontSize = 12.sp),
        modifier = Modifier.width(48.dp).background(PestoColors.PanelRaised).padding(4.dp),
    )
}

@Composable
fun HomeButton(label: String, onClick: () -> Unit, primary: Boolean = false, danger: Boolean = false) {
    Text(
        label,
        color = PestoColors.Text,
        fontSize = 14.sp,
        modifier = Modifier
            .clip(RoundedCornerShape(16.dp))
            .background(if (danger) PestoColors.Danger else if (primary) PestoColors.Accent else PestoColors.PanelRaised)
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 8.dp),
    )
}
