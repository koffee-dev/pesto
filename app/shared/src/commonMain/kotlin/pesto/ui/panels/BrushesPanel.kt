package pesto.ui.panels

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import pesto.engine.BrushInfo
import pesto.state.EditorState
import pesto.state.FrescoTool
import pesto.state.Tool
import pesto.ui.decodeImage
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.Dropdown
import pesto.ui.kit.FrescoIcon
import pesto.ui.kit.FrescoText
import pesto.ui.kit.IconButton
import pesto.ui.kit.Toggle
import pesto.ui.theme.Fresco

private const val ERASERS = "Erasers"
private val CardShape = RoundedCornerShape(4.dp)
private val BrushTypes = listOf("Pixel brushes", "Live brushes", "Vector brushes")

private sealed interface Section {
    data object Recent : Section
    data object Favorites : Section
    data class Category(val name: String) : Section
}

/**
 * Fresco's Brushes panel (Windows 5.7 structure): current brush card with star, brush type
 * dropdown, Recent / Favorites, categories on the left; brush cards with live engine previews on
 * the right; Add brushes at the bottom; Manage brushes behind `...`.
 */
@Composable
fun BrushesPanel(state: EditorState, onSelected: () -> Unit, onAddBrushes: () -> Unit, modifier: Modifier = Modifier) {
    val c = Fresco.colors
    // The eraser lists eraser brushes, the vector brush lists vector brushes, the pixel brush the rest.
    val vectorTool = state.frescoTool == FrescoTool.VectorBrush
    val erasing = state.tool == Tool.Eraser
    val pool = state.brushes.filter { b ->
        when {
            erasing -> b.category == ERASERS
            vectorTool -> b.vector
            else -> !b.vector && b.category != ERASERS
        }
    }
    val allCategories = pool.map { it.category }.distinct()
    val categories = allCategories.filter { it !in state.hiddenCategories }
    val current = pool.firstOrNull { it.id == state.activeBrushId } ?: state.activeBrush
    var section by remember { mutableStateOf<Section>(Section.Category(current?.category?.takeIf { it in categories } ?: categories.firstOrNull().orEmpty())) }
    // Switching brush type (pixel/vector, or to erasers) resets the section to a category that
    // exists in the new list, instead of showing an empty old category.
    LaunchedEffect(vectorTool, erasing) {
        section = Section.Category(current?.category?.takeIf { it in categories } ?: categories.firstOrNull().orEmpty())
    }
    var managing by remember { mutableStateOf(false) }

    val shown: List<BrushInfo> = when (val s = section) {
        Section.Recent -> state.recentBrushes.mapNotNull { id -> pool.firstOrNull { it.id == id } }
        Section.Favorites -> pool.filter { it.id in state.favoriteBrushes }
        is Section.Category -> pool.filter { it.category == s.name }
    }
    val title = when (val s = section) {
        Section.Recent -> "RECENT"
        Section.Favorites -> "FAVORITES"
        is Section.Category -> s.name.uppercase()
    }

    Column(modifier.width(540.dp).heightIn(max = 680.dp)) {
        Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 8.dp, top = 10.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            FrescoText(if (managing) "Manage brushes" else "Brushes", Modifier.weight(1f), style = Fresco.type.title)
            if (managing) IconButton(FrescoIcons.Check, "Done managing brushes", { managing = false })
            else IconButton(FrescoIcons.More, "Manage brushes", { managing = true })
        }
        if (managing) {
            ManageCategories(state, allCategories)
            return@Column
        }
        if (current != null) {
            CurrentBrushCard(state, current, Modifier.padding(horizontal = 16.dp, vertical = 8.dp))
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(c.panelBorder))
        Row(Modifier.weight(1f, fill = false)) {
            Column(Modifier.width(200.dp).verticalScroll(rememberScrollState()).padding(vertical = 10.dp)) {
                // Fresco's brush-type dropdown: vector and pixel brushes are separate libraries.
                val typeIndex = if (vectorTool) 2 else 0
                Dropdown(BrushTypes, typeIndex, { index ->
                    when (index) {
                        0 -> state.selectFrescoTool(FrescoTool.PixelBrush)
                        2 -> state.selectFrescoTool(FrescoTool.VectorBrush)
                    }
                }, Modifier.padding(horizontal = 12.dp), enabled = { it != 1 })
                Spacer(Modifier.height(8.dp))
                SectionRow(FrescoIcons.Recent, "Recent", state.recentBrushes.count { id -> pool.any { it.id == id } }, section == Section.Recent) { section = Section.Recent }
                SectionRow(FrescoIcons.Star, "Favorites", pool.count { it.id in state.favoriteBrushes }, section == Section.Favorites) { section = Section.Favorites }
                FrescoText(if (erasing) "ERASERS" else if (vectorTool) "VECTOR BRUSHES" else "PIXEL BRUSHES", Modifier.padding(start = 16.dp, top = 14.dp, bottom = 6.dp), style = Fresco.type.secondary)
                for (cat in categories) {
                    SectionRow(null, cat, pool.count { it.category == cat }, section == Section.Category(cat)) { section = Section.Category(cat) }
                }
            }
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(end = 12.dp, top = 10.dp, bottom = 10.dp)) {
                Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 4.dp)) {
                    FrescoText(title, Modifier.weight(1f), style = Fresco.type.secondary)
                    FrescoText("${shown.size}", Modifier.testTag("section-count"), style = Fresco.type.secondary)
                }
                for (brush in shown) {
                    LaunchedEffect(brush.id) { state.requestBrushPreview(brush.id) }
                    BrushCard(state, brush, selected = brush.id == state.activeBrushId) {
                        state.selectBrush(brush.id)
                        onSelected()
                    }
                }
                if (shown.isEmpty()) {
                    FrescoText(if (section == Section.Favorites) "Star a brush to add it here." else "No brushes yet.",
                        Modifier.padding(8.dp), style = Fresco.type.secondary)
                }
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(c.panelBorder))
        Row(
            Modifier.fillMaxWidth().height(48.dp).clickable(interactionSource = null, indication = null, role = Role.Button, onClick = onAddBrushes),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            FrescoIcon(FrescoIcons.Plus, null, size = 16.dp)
            Spacer(Modifier.width(10.dp))
            FrescoText("Add brushes")
        }
    }
}

@Composable
private fun CurrentBrushCard(state: EditorState, brush: BrushInfo, modifier: Modifier) {
    val c = Fresco.colors
    val fav = brush.id in state.favoriteBrushes
    Row(
        modifier.testTag("current-brush").fillMaxWidth().height(64.dp).border(1.dp, c.accent, CardShape).padding(start = 12.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FrescoIcon(
            when {
                state.tool == Tool.Eraser -> FrescoIcons.Eraser
                brush.vector || state.frescoTool == FrescoTool.VectorBrush -> FrescoIcons.VectorBrush
                else -> FrescoIcons.PixelBrush
            }, null, tint = c.accent,
        )
        Spacer(Modifier.width(10.dp))
        FrescoText(brush.name, Modifier.width(140.dp), color = c.accent)
        Preview(state.brushPreviews[brush.id], Modifier.weight(1f).height(40.dp))
        IconButton(if (fav) FrescoIcons.StarFilled else FrescoIcons.Star, if (fav) "Remove from favorites" else "Add to favorites",
            { state.toggleFavorite(brush.id) })
    }
}

@Composable
private fun SectionRow(icon: ImageVector?, label: String, count: Int, selected: Boolean, onClick: () -> Unit) {
    val c = Fresco.colors
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 8.dp).height(40.dp)
            .background(if (selected) c.selectedTile else Color.Transparent, CardShape)
            .clickable(interactionSource = null, indication = null, role = Role.Tab, onClick = onClick)
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            FrescoIcon(icon, null, size = 18.dp)
            Spacer(Modifier.width(10.dp))
        }
        FrescoText(label, Modifier.weight(1f))
        FrescoText("$count", Modifier.testTag("count-$label"), style = Fresco.type.secondary)
    }
}

@Composable
private fun BrushCard(state: EditorState, brush: BrushInfo, selected: Boolean, onClick: () -> Unit) {
    val c = Fresco.colors
    val fav = brush.id in state.favoriteBrushes
    Column(
        Modifier.testTag("brush-card-${brush.id}").padding(4.dp).fillMaxWidth().height(96.dp)
            .background(Color(0xFF383838), CardShape)
            .border(if (selected) 2.dp else 1.dp, if (selected) c.accent else c.panelBorder, CardShape)
            .clickable(interactionSource = null, indication = null, role = Role.Button, onClick = onClick)
            .padding(start = 12.dp, end = 4.dp, top = 4.dp, bottom = 8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            FrescoText(brush.name, Modifier.weight(1f), color = if (selected) c.accent else c.text)
            IconButton(if (fav) FrescoIcons.StarFilled else FrescoIcons.Star, if (fav) "Unstar ${brush.name}" else "Star ${brush.name}",
                { state.toggleFavorite(brush.id) }, size = 32.dp, iconSize = 18.dp)
        }
        Preview(state.brushPreviews[brush.id], Modifier.fillMaxWidth().weight(1f).padding(end = 8.dp))
    }
}

@Composable
private fun Preview(png: ByteArray?, modifier: Modifier) {
    val bitmap = remember(png) { png?.let(::decodeImage) }
    Box(modifier) { if (bitmap != null) Image(bitmap, null, Modifier.fillMaxSize(), contentScale = ContentScale.Fit) }
}

@Composable
private fun ManageCategories(state: EditorState, all: List<String>) {
    Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp)) {
        FrescoText("Show or hide brush categories. At least one stays visible.", style = Fresco.type.secondary, maxLines = 2)
        Spacer(Modifier.height(8.dp))
        for (cat in all) {
            val visible = cat !in state.hiddenCategories
            Row(Modifier.fillMaxWidth().height(40.dp), verticalAlignment = Alignment.CenterVertically) {
                FrescoText(cat, Modifier.weight(1f), style = Fresco.type.row.copy(fontWeight = FontWeight.Normal))
                Toggle(visible, { state.setCategoryVisible(cat, it, all) }, Modifier.testTag("show-$cat"))
            }
        }
    }
}
