package pesto.ui.panels

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import pesto.engine.PadSample
import pesto.state.*
import pesto.ui.decodeImage
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.*
import pesto.ui.settings.PressureCurveEditor
import pesto.ui.theme.Fresco
import kotlin.math.roundToInt

private enum class Page(val title: String) {
    Main("Brush settings"), Shape("Shape dynamics"), Pressure("Pressure dynamics"), Velocity("Velocity dynamics"),
    Texture("Texture"), Color("Color dynamics"), Transfer("Transfer"), Stylus("Stylus pressure"),
}

private val PanelWidth = 270.dp
private val Off = buildJsonObject { put("kind", "Off") }
private val Velocity = buildJsonObject { put("kind", "Velocity") }

/** Fresco's floating Brush settings panel (Windows capture), draggable, open while drawing. */
@Composable
fun BrushSettingsPanel(state: EditorState, positions: PanelPositions) {
    FloatingPanel("brush-settings", title = null, defaultOffset = DpOffset(60.dp, 40.dp), positions = positions,
        modifier = Modifier.width(PanelWidth).testTag("brush-settings")) {
        BrushSettingsContent(state)
    }
}

/** The panel body: Try this brush pad, name/size, main sliders, sub-pages, stylus pressure, reset. */
@Composable
fun BrushSettingsContent(state: EditorState) {
    LaunchedEffect(state.activeBrushId) { state.requestActivePreset() }
    var page by remember { mutableStateOf(Page.Main) }
    val preset = state.brushPreset
    Column(Modifier.width(PanelWidth).heightIn(max = 760.dp).verticalScroll(rememberScrollState()).padding(bottom = 10.dp)) {
        if (page == Page.Main) {
            FrescoText("Brush settings", Modifier.padding(start = 16.dp, top = 2.dp), style = Fresco.type.title)
            FrescoText("Try this brush", Modifier.padding(start = 16.dp, bottom = 6.dp), style = Fresco.type.secondary)
            TryPad(state)
        } else {
            Row(Modifier.padding(start = 4.dp, end = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                IconButton(FrescoIcons.Back, "Back", { page = Page.Main })
                FrescoText(page.title, style = Fresco.type.title)
            }
        }
        if (preset == null) return@Column
        val sliders = Modifier.padding(horizontal = 16.dp, vertical = 6.dp)
        when (page) {
            Page.Main -> {
                Row(Modifier.padding(start = 16.dp, end = 6.dp, top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        FrescoText((preset["name"] as? JsonPrimitive)?.content.orEmpty(), style = Fresco.type.row.copy(fontSize = 15.sp))
                        FrescoText("${state.current.size.roundToInt()} px", style = Fresco.type.secondary.copy(fontSize = 11.sp))
                    }
                }
                Divider()
                Pct(state, "Angle", preset.float("angle_deg"), 0f..360f, 0f, { "${it.roundToInt()}°" }, sliders, scale = 1f) { p, v -> p.with("angle_deg", value = v) }
                Pct(state, "Spacing", preset.float("spacing", default = 0.1f) * 100f, 1f..100f, 10f, { "${it.roundToInt()}%" }, sliders) { p, v -> p.with("spacing", value = v) }
                Pct(state, "Scatter", if (preset.isNull("scatter")) 0f else preset.float("scatter", "amount") * 100f, 0f..500f, 0f, { "${it.roundToInt()}%" }, sliders) { p, v ->
                    if (preset.isNull("scatter")) p.with(listOf("scatter"), buildJsonObject {
                        put("amount", v); put("both_axes", true); put("count", 1)
                        put("count_jitter", buildJsonObject { put("amount", 0f); put("control", Off); put("minimum", 0f) })
                    }) else p.with("scatter", "amount", value = v)
                }
                Divider()
                NavRow("Shape dynamics") { page = Page.Shape }
                NavRow("Pressure dynamics") { page = Page.Pressure }
                NavRow("Velocity dynamics") { page = Page.Velocity }
                if (!preset.isNull("texture")) NavRow("Texture") { page = Page.Texture }
                NavRow("Color dynamics") { page = Page.Color }
                NavRow("Transfer") { page = Page.Transfer }
                Spacer(Modifier.height(12.dp))
                Row(
                    Modifier.padding(horizontal = 16.dp).fillMaxWidth().height(36.dp).border(1.dp, Fresco.colors.chip, PanelShape)
                        .clickable(interactionSource = null, indication = null, role = Role.Button) { page = Page.Stylus },
                    horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically,
                ) {
                    FrescoIcon(FrescoIcons.Size, null, size = 18.dp)
                    Spacer(Modifier.width(8.dp))
                    FrescoText("Stylus pressure", style = Fresco.type.row.copy(fontSize = 15.sp))
                }
                Box(Modifier.fillMaxWidth().padding(top = 8.dp), contentAlignment = Alignment.Center) {
                    IconButton(FrescoIcons.Reset, "Reset brush", { state.resetPreset(); state.padClear() })
                }
            }
            Page.Shape -> {
                Pct(state, "Size jitter", preset.float("size_jitter", "amount") * 100f, 0f..100f, 0f, ::pct, sliders) { p, v -> p.with("size_jitter", "amount", value = v) }
                Pct(state, "Minimum diameter", preset.float("size_jitter", "minimum") * 100f, 0f..100f, 0f, ::pct, sliders) { p, v -> p.with("size_jitter", "minimum", value = v) }
                Pct(state, "Angle jitter", preset.float("angle_jitter", "amount") * 100f, 0f..100f, 0f, ::pct, sliders) { p, v -> p.with("angle_jitter", "amount", value = v) }
                Pct(state, "Roundness jitter", preset.float("roundness_jitter", "amount") * 100f, 0f..100f, 0f, ::pct, sliders) { p, v -> p.with("roundness_jitter", "amount", value = v) }
                Pct(state, "Roundness", preset.float("roundness", default = 1f) * 100f, 1f..100f, 100f, ::pct, sliders) { p, v -> p.with("roundness", value = v) }
                if ((preset.at("tip", "kind") as? JsonPrimitive)?.content == "Round") {
                    Pct(state, "Hardness", preset.float("tip", "hardness", default = 1f) * 100f, 0f..100f, 100f, ::pct, sliders) { p, v -> p.with("tip", "hardness", value = v) }
                }
                ToggleLine("Flip X", preset.bool("flip_x")) { on -> state.editPreset { it.with("flip_x", value = on) } }
                ToggleLine("Flip Y", preset.bool("flip_y")) { on -> state.editPreset { it.with("flip_y", value = on) } }
            }
            Page.Pressure -> {
                val size = preset.range("size_pressure_range")
                val flow = preset.range("flow_pressure_range")
                ToggleLine("Size", size != null) { on -> state.editPreset { it.withRange("size_pressure_range", if (on) 0.2f to 1f else null) } }
                if (size != null) Pct(state, "Minimum size", size.first * 100f, 0f..100f, 20f, ::pct, sliders) { p, v -> p.withRange("size_pressure_range", v to 1f) }
                ToggleLine("Flow", flow != null) { on -> state.editPreset { it.withRange("flow_pressure_range", if (on) 0.2f to 1f else null) } }
                if (flow != null) Pct(state, "Minimum flow", flow.first * 100f, 0f..100f, 20f, ::pct, sliders) { p, v -> p.withRange("flow_pressure_range", v to 1f) }
            }
            Page.Velocity -> {
                val sizeOn = (preset.at("size_jitter", "control", "kind") as? JsonPrimitive)?.content == "Velocity"
                val flowOn = (preset.at("transfer", "flow_jitter", "control", "kind") as? JsonPrimitive)?.content == "Velocity"
                ToggleLine("Size", sizeOn) { on -> state.editPreset { it.with(listOf("size_jitter", "control"), if (on) Velocity else Off) } }
                if (sizeOn) Pct(state, "Size at full speed", preset.float("size_jitter", "minimum") * 100f, 0f..100f, 50f, ::pct, sliders) { p, v -> p.with("size_jitter", "minimum", value = v) }
                ToggleLine("Flow", flowOn) { on -> state.editPreset { it.with(listOf("transfer", "flow_jitter", "control"), if (on) Velocity else Off) } }
                if (flowOn) Pct(state, "Flow at full speed", preset.float("transfer", "flow_jitter", "minimum") * 100f, 0f..100f, 50f, ::pct, sliders) { p, v -> p.with("transfer", "flow_jitter", "minimum", value = v) }
            }
            Page.Texture -> {
                Pct(state, "Scale", preset.float("texture", "scale", default = 1f) * 100f, 10f..400f, 100f, ::pct, sliders) { p, v -> p.with("texture", "scale", value = v) }
                Pct(state, "Brightness", preset.float("texture", "brightness") * 100f, -100f..100f, 0f, { "${it.roundToInt()}" }, sliders) { p, v -> p.with("texture", "brightness", value = v) }
                Pct(state, "Contrast", preset.float("texture", "contrast") * 100f, -100f..100f, 0f, { "${it.roundToInt()}" }, sliders) { p, v -> p.with("texture", "contrast", value = v) }
                Pct(state, "Depth", preset.float("texture", "depth", default = 1f) * 100f, 0f..100f, 100f, ::pct, sliders) { p, v -> p.with("texture", "depth", value = v) }
                val modes = listOf("Multiply", "Subtract", "Height")
                val mode = modes.indexOf((preset.at("texture", "mode") as? JsonPrimitive)?.content).coerceAtLeast(0)
                Column(sliders) {
                    FrescoText("Mode", style = Fresco.type.label)
                    Dropdown(modes, mode, { i -> state.editPreset { it.with(listOf("texture", "mode"), JsonPrimitive(modes[i])) } }, Modifier.padding(top = 6.dp))
                }
                ToggleLine("Texture each tip", preset.bool("texture", "each_tip")) { on -> state.editPreset { it.with("texture", "each_tip", value = on) } }
            }
            Page.Color -> {
                fun cd(k: String) = if (preset.isNull("color_dynamics")) 0f else preset.float("color_dynamics", k)
                Pct(state, "Hue jitter", cd("hue") * 100f, 0f..100f, 0f, ::pct, sliders) { p, v -> p.with("color_dynamics", "hue", value = v) }
                Pct(state, "Saturation jitter", cd("saturation") * 100f, 0f..100f, 0f, ::pct, sliders) { p, v -> p.with("color_dynamics", "saturation", value = v) }
                Pct(state, "Brightness jitter", cd("brightness") * 100f, 0f..100f, 0f, ::pct, sliders) { p, v -> p.with("color_dynamics", "brightness", value = v) }
                Pct(state, "Purity", cd("purity"), -100f..100f, 0f, { "${it.roundToInt()}" }, sliders, scale = 1f) { p, v -> p.with("color_dynamics", "purity", value = v) }
                ToggleLine("Apply per tip", !preset.isNull("color_dynamics") && preset.bool("color_dynamics", "per_tip")) { on ->
                    state.editPreset { it.with("color_dynamics", "per_tip", value = on) }
                }
            }
            Page.Transfer -> {
                Pct(state, "Opacity jitter", preset.float("transfer", "opacity_jitter", "amount") * 100f, 0f..100f, 0f, ::pct, sliders) { p, v -> p.with("transfer", "opacity_jitter", "amount", value = v) }
                Pct(state, "Flow jitter", preset.float("transfer", "flow_jitter", "amount") * 100f, 0f..100f, 0f, ::pct, sliders) { p, v -> p.with("transfer", "flow_jitter", "amount", value = v) }
            }
            Page.Stylus -> PressureCurveEditor(state.pressureCurve, state::applyPressureCurve, Modifier.padding(16.dp))
        }
    }
}

private fun pct(v: Float) = "${v.roundToInt()}%"

/** A preset slider: the displayed value divided by [scale] is written into the preset by [write]. */
@Composable
private fun Pct(
    state: EditorState,
    label: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    default: Float,
    format: (Float) -> String,
    modifier: Modifier,
    scale: Float = 100f,
    write: (JsonObject, Float) -> JsonObject,
) {
    SliderRow(label, value, range, step = 1f, default = default, format = format, modifier = modifier,
        onChange = { v -> state.editPreset { write(it, v / scale) } })
}

@Composable
private fun Divider() = Box(Modifier.padding(horizontal = 16.dp, vertical = 8.dp).fillMaxWidth().height(1.dp).background(Fresco.colors.panelBorder))

@Composable
private fun NavRow(label: String, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().height(44.dp).clickable(interactionSource = null, indication = null, role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FrescoText(label, Modifier.weight(1f))
        FrescoIcon(FrescoIcons.Chevron, null, size = 14.dp)
    }
}

@Composable
private fun ToggleLine(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().height(40.dp).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
        FrescoText(label, Modifier.weight(1f))
        Toggle(checked, onChange, Modifier.testTag("toggle-$label"))
    }
}

/** White pad that paints with the current brush through the engine; your stroke shows as a thin line until the engine's image arrives. */
@Composable
private fun TryPad(state: EditorState) {
    val bitmap = remember(state.padImage) { state.padImage?.let(::decodeImage) }
    var live by remember { mutableStateOf<List<Offset>>(emptyList()) }
    val ink = state.color.toColorSafe()
    Box(
        Modifier.fillMaxWidth().height(110.dp).background(Color.White).clipToBounds().testTag("try-pad")
            .pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    down.consume()
                    val start = down.uptimeMillis
                    val samples = ArrayList<PadSample>()
                    fun add(o: Offset, p: Float, t: Long, mouse: Boolean) {
                        samples += PadSample(o.x, o.y, if (mouse) 0.7f else p.coerceIn(0f, 1f), t - start)
                    }
                    val mouse = down.type == PointerType.Mouse || down.type == PointerType.Touch
                    add(down.position, down.pressure, down.uptimeMillis, mouse)
                    live = listOf(down.position)
                    while (true) {
                        val ev = awaitPointerEvent()
                        val ch = ev.changes.firstOrNull { it.id == down.id } ?: break
                        ch.consume()
                        add(ch.position, ch.pressure, ch.uptimeMillis, mouse)
                        live = live + ch.position
                        if (!ch.pressed) break
                    }
                    state.padStroke(size.width, size.height, samples)
                    live = emptyList()
                }
            },
    ) {
        if (bitmap != null) Image(bitmap, null, Modifier.fillMaxSize(), contentScale = ContentScale.FillBounds)
        if (live.size > 1) Canvas(Modifier.fillMaxSize()) {
            val path = Path().apply { moveTo(live[0].x, live[0].y); live.drop(1).forEach { lineTo(it.x, it.y) } }
            drawPath(path, ink, style = Stroke(2.dp.toPx(), cap = StrokeCap.Round))
        }
    }
}

private fun Hsva.toColorSafe(): Color {
    val (r, g, b) = rgb()
    return Color(r, g, b, 1f)
}
