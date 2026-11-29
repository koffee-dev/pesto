package pesto.ui.panels

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupProperties
import pesto.state.EditorState
import pesto.state.Hsva
import pesto.state.hsvaOf
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.*
import pesto.ui.theme.Fresco
import kotlin.math.roundToInt

private enum class Model(val label: String) { HSB("HSB"), RGB("RGB"), Hex("Hex") }

/**
 * Fresco's Color panel: accordion of Color Wheel (hue ring, saturation/brightness square, previous
 * and current colour, opacity bar), sliders (HSB, or RGB / Hex from `...`) and Recent (with `+`).
 * At least one section stays open.
 */
@Composable
fun ColorPanel(state: EditorState, modifier: Modifier = Modifier, paper: Boolean = false) {
    val c = if (paper) state.paperColor else state.color
    val previous = remember(paper) { c }
    var open by remember { mutableStateOf(setOf("wheel")) }
    var model by remember { mutableStateOf(Model.HSB) }
    fun toggle(key: String) {
        val next = if (key in open) open - key else open + key
        if (next.isNotEmpty()) open = next
    }
    fun set(h: Hsva) = if (paper) state.applyPaperColor(h.copy(a = 1f)) else state.setColor(h)

    Column(modifier.width(300.dp).padding(vertical = 8.dp)) {
        FrescoText(if (paper) "Paper color" else "Color", Modifier.padding(start = 16.dp, top = 4.dp, bottom = 4.dp), style = Fresco.type.title)
        Accordion("Color Wheel", "wheel" in open, { toggle("wheel") }) {
            Box(Modifier.fillMaxWidth()) {
                ColorWheel(c, ::set, Modifier.fillMaxWidth().padding(horizontal = 8.dp))
                Swatch(previous, Modifier.align(Alignment.TopStart).semantics { contentDescription = "Previous color" }
                    .clickable(interactionSource = null, indication = null, role = Role.Button) { set(previous) })
                Swatch(c, Modifier.align(Alignment.BottomStart).semantics { contentDescription = "Current color" })
            }
            Row(Modifier.padding(top = 10.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                OpacityBar(c, ::set, Modifier.weight(1f))
                FrescoText("${(c.a * 100).roundToInt()}%", Modifier.width(52.dp).padding(start = 10.dp), style = Fresco.type.value)
            }
        }
        Line()
        Accordion("${model.label} Sliders".let { if (model == Model.Hex) "Hex" else it }, "sliders" in open, { toggle("sliders") }, trailing = {
            ModelMenu(model) { model = it }
        }) {
            when (model) {
                Model.HSB -> {
                    ColorSlider("Hue", c.h, 0f..360f, Brush.horizontalGradient((0..6).map { Hsva(it * 60f, 1f, 1f, 1f).color(1f) }),
                        Hsva(c.h, 1f, 1f, 1f).color(1f), { set(c.copy(h = it)) })
                    ColorSlider("Saturation", c.s * 100f, 0f..100f, Brush.horizontalGradient(listOf(c.copy(s = 0f).color(1f), c.copy(s = 1f).color(1f))),
                        c.color(1f), { set(c.copy(s = it / 100f)) })
                    ColorSlider("Brightness", c.v * 100f, 0f..100f, Brush.horizontalGradient(listOf(Color.Black, c.copy(v = 1f).color(1f))),
                        c.color(1f), { set(c.copy(v = it / 100f)) })
                }
                Model.RGB -> {
                    val (r, g, b) = c.rgb()
                    fun rgb(nr: Float, ng: Float, nb: Float) = set(hsvaOf(nr, ng, nb, c.a).let { if (it.s == 0f || it.v == 0f) it.copy(h = c.h) else it })
                    ColorSlider("Red", r * 255f, 0f..255f, Brush.horizontalGradient(listOf(Color(0f, g, b), Color(1f, g, b))), c.color(1f), { rgb(it / 255f, g, b) })
                    ColorSlider("Green", g * 255f, 0f..255f, Brush.horizontalGradient(listOf(Color(r, 0f, b), Color(r, 1f, b))), c.color(1f), { rgb(r, it / 255f, b) })
                    ColorSlider("Blue", b * 255f, 0f..255f, Brush.horizontalGradient(listOf(Color(r, g, 0f), Color(r, g, 1f))), c.color(1f), { rgb(r, g, it / 255f) })
                }
                Model.Hex -> Row(Modifier.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    FrescoText("Hex", Modifier.weight(1f), style = Fresco.type.label, color = Fresco.colors.textDim)
                    ValueField(hex(c), Modifier.width(100.dp), tag = "field-Hex") { text -> parseHex(text)?.let { set(it.copy(a = c.a)) } }
                }
            }
        }
        Line()
        Accordion("Recent", "recent" in open, { toggle("recent") }) {
            Row(Modifier.padding(vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                IconButton(FrescoIcons.Plus, "Add current color", { state.addRecentColor(c) }, size = 32.dp, iconSize = 18.dp)
                state.recentColors.take(6).forEachIndexed { i, rc ->
                    Swatch(rc, Modifier.semantics { contentDescription = "Recent color ${i + 1}" }
                        .clickable(interactionSource = null, indication = null, role = Role.Button) { set(rc) }, size = 30.dp)
                }
            }
            if (state.recentColors.size > 6) {
                Row(Modifier.padding(start = 38.dp, bottom = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    state.recentColors.drop(6).take(12).forEachIndexed { i, rc ->
                        Swatch(rc, Modifier.semantics { contentDescription = "Recent color ${i + 7}" }
                            .clickable(interactionSource = null, indication = null, role = Role.Button) { set(rc) }, size = 30.dp)
                    }
                }
            }
        }
    }
}

@Composable
private fun Line() = Box(Modifier.padding(horizontal = 16.dp).fillMaxWidth().height(1.dp).border(1.dp, Fresco.colors.panelBorder))

@Composable
private fun ModelMenu(model: Model, onPick: (Model) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton(FrescoIcons.More, "Color model", { open = true }, size = 32.dp, iconSize = 18.dp)
        if (open) Popup(onDismissRequest = { open = false }, properties = PopupProperties(focusable = true)) {
            Box(Modifier.frescoSurface()) {
                Menu(null) { Model.entries.forEach { m -> item(if (m == model) FrescoIcons.Check else null, m.label) { open = false; onPick(m) } } }
            }
        }
    }
}

private fun hex(c: Hsva): String {
    val (r, g, b) = c.rgb()
    fun h(v: Float) = (v * 255f).roundToInt().coerceIn(0, 255).toString(16).padStart(2, '0').uppercase()
    return "#${h(r)}${h(g)}${h(b)}"
}

private fun parseHex(text: String): Hsva? {
    val t = text.trim().removePrefix("#")
    if (t.length != 6) return null
    val v = t.toIntOrNull(16) ?: return null
    return hsvaOf(((v shr 16) and 0xFF) / 255f, ((v shr 8) and 0xFF) / 255f, (v and 0xFF) / 255f, 1f)
}
