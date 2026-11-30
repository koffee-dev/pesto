package pesto.engine

import kotlinx.serialization.Serializable
import kotlinx.serialization.SerialName
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/** Engine start-up configuration (mirrors the Rust `EngineConfig`). */
@Serializable
data class EngineConfig(
    @SerialName("cache_dir") val cacheDir: String,
    @SerialName("brushes_dir") val brushesDir: String? = null,
    @SerialName("journal_limit_bytes") val journalLimitBytes: Long = 64L shl 20,
) {
    fun toJson(): String = Json.encodeToString(serializer(), this)
}

/** Layer properties as the engine stores them. */
data class LayerProps(
    val name: String,
    val visible: Boolean,
    val locked: Boolean,
    val alphaLock: Boolean,
    val opacity: Float,
    val blend: String = "Normal",
    val maskEnabled: Boolean = true,
    val clipped: Boolean = false,
    val collapsed: Boolean = false,
)

fun LayerInfo.props() = LayerProps(name, visible, locked, alphaLock, opacity, blend, maskEnabled, clipped, collapsed)

/** Engine names of Fresco's blend modes, in menu order (see `BlendMode` in the engine). */
val EngineBlendModes = listOf(
    "Normal", "Multiply", "Darken", "ColorBurn", "LinearBurn", "Lighten", "Screen", "ColorDodge", "LinearDodge",
    "Overlay", "SoftLight", "HardLight", "VividLight", "LinearLight", "PinLight", "HardMix", "Difference", "Exclusion",
    "Subtract", "Divide", "Hue", "Saturation", "Color", "Luminosity",
)

/** Builds command JSON in the engine's (serde externally tagged) encoding. */
object Commands {
    private fun tagged(tag: String, body: JsonElement) = buildJsonObject { put(tag, body) }.toString()
    private fun unit(tag: String) = JsonPrimitive(tag).toString()
    private fun floats(vararg v: Float) = buildJsonArray { v.forEach { add(it) } }

    fun newDocument(width: Int, height: Int, dpi: Float, path: String) = tagged("NewDocument", buildJsonObject {
        putJsonArray("size") { add(width); add(height) }
        put("dpi", dpi)
        put("path", path)
    })

    fun open(path: String) = tagged("Open", JsonPrimitive(path))
    fun save() = unit("Save")
    fun exportPng(path: String) = tagged("ExportPng", JsonPrimitive(path))
    fun importImageFile(path: String) = tagged("ImportImageFile", JsonPrimitive(path))
    fun requestBrushes() = unit("RequestBrushes")
    fun requestBrushPreset(id: String) = tagged("RequestBrushPreset", JsonPrimitive(id))
    fun upsertBrush(preset: kotlinx.serialization.json.JsonObject) = tagged("UpsertBrush", preset)
    fun saveBrush(id: String, dir: String) = tagged("SaveBrush", buildJsonObject { put("id", id); put("dir", dir) })
    fun undo() = unit("Undo")
    fun redo() = unit("Redo")
    fun background() = unit("Background")
    fun foreground() = unit("Foreground")
    fun startRecording() = unit("StartRecording")
    fun stopRecording(path: String) = tagged("StopRecording", JsonPrimitive(path))

    /** Straight RGBA, sRGB-encoded, 0..1. */
    fun setColor(r: Float, g: Float, b: Float, a: Float) = tagged("SetColor", floats(r, g, b, a))

    fun setBrush(presetId: String, sizePx: Float, flow: Float, opacity: Float, smoothing: Float) =
        tagged("SetBrush", buildJsonObject {
            put("preset_id", presetId)
            put("size_px", sizePx)
            put("flow", flow)
            put("opacity", opacity)
            put("smoothing", smoothing)
        })

    fun setEraser(on: Boolean) = tagged("SetEraser", JsonPrimitive(on))
    fun setFixedPressure(p: Float) = tagged("SetFixedPressure", JsonPrimitive(p))

    /** Pressure curve control points as (x, y) pairs in 0..1. */
    fun setPressureCurve(points: List<Pair<Float, Float>>) =
        tagged("SetPressureCurve", buildJsonArray { points.forEach { (x, y) -> add(floats(x, y)) } })

    fun view(panX: Float, panY: Float, zoom: Float, rotation: Float, flipX: Boolean) = tagged("View", buildJsonObject {
        putJsonArray("pan") { add(panX); add(panY) }
        put("zoom", zoom)
        put("rotation", rotation)
        put("flip_x", flipX)
    })

    /** Eyedropper at canvas px; answered by [EngineEvent.ColorPicked]. */
    fun pickColor(x: Float, y: Float, allLayers: Boolean) = tagged("PickColor", buildJsonObject {
        put("x", x)
        put("y", y)
        put("all_layers", allLayers)
    })

    fun requestThumbnail(layer: Long, max: Int) = tagged("RequestThumbnail", buildJsonObject {
        put("layer", layer)
        put("max", max)
    })

    private fun layer(body: JsonElement) = tagged("Layer", body)
    fun addLayer() = layer(JsonPrimitive("Add"))
    fun addVectorLayer() = layer(JsonPrimitive("AddVector"))
    fun convertToPixel(id: Long) = layer(buildJsonObject { put("ConvertToPixel", buildJsonObject { put("id", id) }) })
    fun deleteLayer(id: Long) = layer(buildJsonObject { put("Delete", buildJsonObject { put("id", id) }) })
    fun moveLayer(id: Long, to: Int) = layer(buildJsonObject { put("Move", buildJsonObject { put("id", id); put("to", to) }) })
    fun setActiveLayer(id: Long) = layer(buildJsonObject { put("SetActive", buildJsonObject { put("id", id) }) })
    fun clearLayer(id: Long) = layer(buildJsonObject { put("Clear", buildJsonObject { put("id", id) }) })
    fun duplicateLayer(id: Long) = layer(buildJsonObject { put("Duplicate", buildJsonObject { put("id", id) }) })
    fun mergeDown(id: Long) = layer(buildJsonObject { put("MergeDown", buildJsonObject { put("id", id) }) })
    fun hideOthers(id: Long) = layer(buildJsonObject { put("HideOthers", buildJsonObject { put("id", id) }) })
    private fun ids(v: Collection<Long>) = buildJsonArray { v.forEach { add(it) } }
    fun createMask(id: Long, fromContents: Boolean) = layer(buildJsonObject {
        put("CreateMask", buildJsonObject { put("id", id); put("from_contents", fromContents) })
    })
    fun deleteMask(id: Long) = layer(buildJsonObject { put("DeleteMask", buildJsonObject { put("id", id) }) })
    fun applyMask(id: Long) = layer(buildJsonObject { put("ApplyMask", buildJsonObject { put("id", id) }) })
    /** [target]: "Pixels" or "Mask". */
    fun setEditTarget(target: String) = layer(buildJsonObject { put("SetEditTarget", target) })
    fun group(layerIds: Collection<Long>) = layer(buildJsonObject { put("Group", buildJsonObject { put("ids", ids(layerIds)) }) })
    fun ungroup(id: Long) = layer(buildJsonObject { put("Ungroup", buildJsonObject { put("id", id) }) })
    fun moveInto(id: Long, group: Long?, index: Int) = layer(buildJsonObject {
        put("MoveInto", buildJsonObject {
            put("id", id)
            put("group", group?.let { JsonPrimitive(it) } ?: kotlinx.serialization.json.JsonNull)
            put("index", index)
        })
    })
    fun mergeMany(layerIds: Collection<Long>) = layer(buildJsonObject { put("MergeMany", buildJsonObject { put("ids", ids(layerIds)) }) })
    fun deleteMany(layerIds: Collection<Long>) = layer(buildJsonObject { put("DeleteMany", buildJsonObject { put("ids", ids(layerIds)) }) })
    fun setVisibleMany(layerIds: Collection<Long>, visible: Boolean) = layer(buildJsonObject {
        put("SetVisibleMany", buildJsonObject { put("ids", ids(layerIds)); put("visible", visible) })
    })
    fun copyLayer(id: Long) = layer(buildJsonObject { put("Copy", buildJsonObject { put("id", id) }) })
    fun cutLayer(id: Long) = layer(buildJsonObject { put("Cut", buildJsonObject { put("id", id) }) })
    fun pasteLayer() = layer(JsonPrimitive("Paste"))
    fun setBackground(r: Float, g: Float, b: Float, a: Float) = tagged("SetBackground", floats(r, g, b, a))
    fun requestLayers() = unit("RequestLayers")

    /** Brush card preview (fixed S-curve) as PNG; answered by [EngineEvent.BrushPreview]. */
    fun renderBrushPreview(id: String, width: Int, height: Int, sizePx: Float, r: Float, g: Float, b: Float, a: Float) =
        tagged("RenderBrushPreview", buildJsonObject {
            put("id", id)
            put("width", width)
            put("height", height)
            put("size_px", sizePx)
            put("color", floats(r, g, b, a))
        })

    fun renameDocument(name: String) = tagged("RenameDocument", JsonPrimitive(name))
    fun importBrushes(path: String) = tagged("ImportBrushes", JsonPrimitive(path))

    private fun transform(body: JsonElement) = tagged("Transform", body)
    fun transformBegin() = transform(JsonPrimitive("Begin"))
    fun transformCommit() = transform(JsonPrimitive("Commit"))
    fun transformCancel() = transform(JsonPrimitive("Cancel"))
    /** `[a, b, c, d, e, f]`: x' = a·x + b·y + c, y' = d·x + e·y + f (canvas px). */
    fun transformUpdate(m: List<Float>) = transform(buildJsonObject {
        put("Update", buildJsonObject { putJsonArray("matrix") { m.forEach { add(it) } } })
    })

    private fun selection(body: JsonElement) = tagged("Selection", body)
    /** A closed shape in canvas px; `mode` is Replace, Add or Subtract. */
    fun selectPolygon(points: List<Pair<Float, Float>>, mode: String) = selection(buildJsonObject {
        put("Polygon", buildJsonObject {
            putJsonArray("points") { points.forEach { (x, y) -> add(buildJsonArray { add(x); add(y) }) } }
            put("mode", mode)
        })
    })
    /** Magic wand at canvas px; `tolerance` 0..1. */
    fun selectWand(x: Float, y: Float, tolerance: Float, allLayers: Boolean, mode: String) = selection(buildJsonObject {
        put("Wand", buildJsonObject {
            put("x", x); put("y", y); put("tolerance", tolerance); put("all_layers", allLayers); put("mode", mode)
        })
    })
    fun featherSelection(radius: Float) = selection(buildJsonObject { put("Feather", buildJsonObject { put("radius", radius) }) })
    /** All, Deselect, Invert, Clear, Fill, Copy, Cut or Mask. */
    fun selectionAction(name: String) = selection(JsonPrimitive(name))

    private fun motion(body: JsonElement) = tagged("Motion", body)
    fun motionEnable() = motion(JsonPrimitive("Enable"))
    fun motionDisable() = motion(JsonPrimitive("Disable"))
    fun addFrame() = motion(JsonPrimitive("AddFrame"))
    fun duplicateFrame() = motion(JsonPrimitive("DuplicateFrame"))
    fun deleteFrame(index: Int) = motion(buildJsonObject { put("DeleteFrame", buildJsonObject { put("index", index) }) })
    fun selectFrame(index: Int) = motion(buildJsonObject { put("SelectFrame", buildJsonObject { put("index", index) }) })
    fun moveFrame(from: Int, to: Int) = motion(buildJsonObject { put("MoveFrame", buildJsonObject { put("from", from); put("to", to) }) })
    fun playMotion() = motion(JsonPrimitive("Play"))
    fun pauseMotion() = motion(JsonPrimitive("Pause"))
    fun requestMotionState() = motion(JsonPrimitive("RequestState"))

    /** Only the non-null settings change; the engine keeps the rest. */
    fun motionSettings(
        fps: Int? = null,
        playback: String? = null,
        onionSkin: Boolean? = null,
        onionFrames: Int? = null,
        onionOpacity: Float? = null,
        timeline: Boolean? = null,
    ) = motion(buildJsonObject {
        put("SetSettings", buildJsonObject {
            fps?.let { put("fps", it) }
            playback?.let { put("playback", it) }
            onionSkin?.let { put("onion_skin", it) }
            onionFrames?.let { put("onion_frames", it) }
            onionOpacity?.let { put("onion_opacity", it) }
            timeline?.let { put("timeline", it) }
        })
    })

    fun requestFrameThumbnail(index: Int, max: Int) = motion(buildJsonObject {
        put("RequestFrameThumbnail", buildJsonObject { put("index", index); put("max", max) })
    })

    /** "Try this brush" stroke: (x, y, pressure, timeMs) samples in pad px. */
    fun padStroke(width: Int, height: Int, samples: List<PadSample>) = tagged("PadStroke", buildJsonObject {
        put("width", width)
        put("height", height)
        put("samples", buildJsonArray {
            samples.forEach { s ->
                add(buildJsonObject {
                    put("pos", floats(s.x, s.y))
                    put("pressure", s.pressure)
                    put("tilt", 0f)
                    put("orientation", 0f)
                    put("time_ns", s.timeMs * 1_000_000L)
                })
            }
        })
    })

    fun padClear() = unit("PadClear")

    fun setLayerProps(id: Long, p: LayerProps) = layer(buildJsonObject {
        put("SetProps", buildJsonObject {
            put("id", id)
            put("props", buildJsonObject {
                put("name", p.name)
                put("visible", p.visible)
                put("locked", p.locked)
                put("alpha_lock", p.alphaLock)
                put("opacity", p.opacity)
                put("blend", p.blend)
                put("mask_enabled", p.maskEnabled)
                put("clipped", p.clipped)
                put("collapsed", p.collapsed)
            })
        })
    })
}

/** One "Try this brush" pad sample. */
data class PadSample(val x: Float, val y: Float, val pressure: Float, val timeMs: Long)
