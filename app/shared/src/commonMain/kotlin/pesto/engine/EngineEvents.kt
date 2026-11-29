package pesto.engine

import kotlinx.serialization.json.Json

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.float
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long

data class LayerInfo(
    val id: Long,
    val kind: String,
    val name: String,
    val visible: Boolean,
    val locked: Boolean,
    val alphaLock: Boolean,
    val opacity: Float,
    val blend: String,
    /** Group this layer is in (null = top level). */
    val parent: Long? = null,
    val hasMask: Boolean = false,
    val clipped: Boolean = false,
    val maskEnabled: Boolean = true,
    val collapsed: Boolean = false,
) {
    val isGroup: Boolean get() = kind == "Group"
}

/** A brush from the engine's library, with its default slider values. */
data class BrushInfo(
    val id: String,
    val name: String,
    val category: String,
    val defaultSize: Float,
    val defaultFlow: Float,
    val defaultOpacity: Float,
    val defaultSmoothing: Float,
)

sealed interface EngineEvent {
    data class Brushes(val brushes: List<BrushInfo>) : EngineEvent
    /** Full preset JSON for the brush lab (fields as in the engine's BrushPreset). */
    data class BrushPreset(val json: JsonObject) : EngineEvent
    data class DocumentOpened(val width: Int, val height: Int, val dpi: Float, val path: String) : EngineEvent
    /** [editTarget]: "Pixels" or "Mask" (what strokes paint on the active layer). */
    data class LayersChanged(val layers: List<LayerInfo>, val active: Long, val editTarget: String = "Pixels") : EngineEvent
    /** Paper colour (straight sRGB RGBA). */
    data class DocumentInfo(val background: List<Float>) : EngineEvent
    class Thumbnail(val layer: Long, val png: ByteArray) : EngineEvent
    class BrushPreview(val id: String, val png: ByteArray) : EngineEvent
    class PadImage(val png: ByteArray) : EngineEvent
    data class UndoState(val canUndo: Boolean, val canRedo: Boolean) : EngineEvent
    /** [reason] is "Hidden", "Locked" or "NotPixel". */
    data class StrokeRejected(val reason: String) : EngineEvent
    data class Saved(val path: String) : EngineEvent
    data class Exported(val path: String) : EngineEvent
    data class Recovered(val entries: Int) : EngineEvent
    /** Straight sRGB RGBA 0..1; alpha 0 = nothing there. */
    data class ColorPicked(val rgba: List<Float>) : EngineEvent
    data class FrameStats(val inputToPresentMs: Float, val frameMs: Float) : EngineEvent
    data class Error(val message: String) : EngineEvent
}

/** Parses the engine's event JSON (serde's externally tagged enum encoding). */
object EngineEvents {
    private val json = Json { ignoreUnknownKeys = true }

    fun parse(text: String): List<EngineEvent> =
        json.parseToJsonElement(text).jsonArray.mapNotNull(::parseOne)

    private fun JsonElement.str(key: String) = jsonObject.getValue(key).jsonPrimitive.content

    fun layerInfo(e: JsonElement): LayerInfo {
        val o = e.jsonObject
        val props = o.getValue("props").jsonObject
        return LayerInfo(
            id = o.getValue("id").jsonPrimitive.long,
            kind = o.getValue("kind").jsonPrimitive.content,
            name = props.getValue("name").jsonPrimitive.content,
            visible = props.getValue("visible").jsonPrimitive.boolean,
            locked = props.getValue("locked").jsonPrimitive.boolean,
            alphaLock = props.getValue("alpha_lock").jsonPrimitive.boolean,
            opacity = props.getValue("opacity").jsonPrimitive.float,
            blend = props.getValue("blend").jsonPrimitive.content,
            parent = o["parent"]?.takeIf { it !is kotlinx.serialization.json.JsonNull }?.jsonPrimitive?.long,
            hasMask = o["has_mask"]?.jsonPrimitive?.boolean ?: false,
            clipped = props["clipped"]?.jsonPrimitive?.boolean ?: false,
            maskEnabled = props["mask_enabled"]?.jsonPrimitive?.boolean ?: true,
            collapsed = props["collapsed"]?.jsonPrimitive?.boolean ?: false,
        )
    }

    private fun parseOne(e: JsonElement): EngineEvent? {
        if (e is JsonPrimitive) return null
        val (tag, body) = (e as JsonObject).entries.single()
        return when (tag) {
            "DocumentOpened" -> {
                val size = body.jsonObject.getValue("size").jsonArray
                EngineEvent.DocumentOpened(size[0].jsonPrimitive.int, size[1].jsonPrimitive.int,
                    body.jsonObject.getValue("dpi").jsonPrimitive.float, body.str("path"))
            }
            "LayersChanged" -> EngineEvent.LayersChanged(
                body.jsonObject.getValue("layers").jsonArray.map(::layerInfo),
                body.jsonObject.getValue("active").jsonPrimitive.long,
                body.jsonObject["edit_target"]?.jsonPrimitive?.content ?: "Pixels",
            )
            "DocumentInfo" -> EngineEvent.DocumentInfo(body.jsonObject.getValue("background").jsonArray.map { it.jsonPrimitive.float })
            "PadImage" -> EngineEvent.PadImage(
                body.jsonObject.getValue("png").jsonArray.map { it.jsonPrimitive.int.toByte() }.toByteArray(),
            )
            "BrushPreview" -> EngineEvent.BrushPreview(
                body.jsonObject.getValue("id").jsonPrimitive.content,
                body.jsonObject.getValue("png").jsonArray.map { it.jsonPrimitive.int.toByte() }.toByteArray(),
            )
            "Thumbnail" -> EngineEvent.Thumbnail(
                body.jsonObject.getValue("layer").jsonPrimitive.long,
                body.jsonObject.getValue("png").jsonArray.map { it.jsonPrimitive.int.toByte() }.toByteArray(),
            )
            "Brushes" -> EngineEvent.Brushes(body.jsonArray.map { b ->
                val o = b.jsonObject
                val d = o.getValue("defaults").jsonObject
                BrushInfo(
                    o.getValue("id").jsonPrimitive.content, o.getValue("name").jsonPrimitive.content,
                    o.getValue("category").jsonPrimitive.content,
                    d.getValue("size_px").jsonPrimitive.float, d.getValue("flow").jsonPrimitive.float,
                    d.getValue("opacity").jsonPrimitive.float, d.getValue("smoothing").jsonPrimitive.float,
                )
            })
            "BrushPreset" -> EngineEvent.BrushPreset(body.jsonObject)
            "UndoState" -> EngineEvent.UndoState(
                body.jsonObject.getValue("can_undo").jsonPrimitive.boolean,
                body.jsonObject.getValue("can_redo").jsonPrimitive.boolean,
            )
            "StrokeRejected" -> EngineEvent.StrokeRejected(body.str("reason"))
            "Saved" -> EngineEvent.Saved(body.str("path"))
            "Exported" -> EngineEvent.Exported(body.str("path"))
            "Recovered" -> EngineEvent.Recovered(body.jsonObject.getValue("entries").jsonPrimitive.int)
            "FrameStats" -> EngineEvent.FrameStats(
                body.jsonObject.getValue("input_to_present_ms").jsonPrimitive.float,
                body.jsonObject.getValue("frame_ms").jsonPrimitive.float,
            )
            "ColorPicked" -> EngineEvent.ColorPicked(body.jsonArray.map { it.jsonPrimitive.float })
            "Error" -> EngineEvent.Error((body as JsonPrimitive).content)
            else -> null
        }
    }

}
