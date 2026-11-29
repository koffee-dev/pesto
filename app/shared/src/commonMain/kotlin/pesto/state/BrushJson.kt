package pesto.state

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.floatOrNull
import kotlinx.serialization.json.jsonPrimitive

/** Small helpers for editing the engine's BrushPreset JSON (field names as in `brush/model.rs`). */
fun JsonObject.at(vararg path: String): JsonElement? {
    var e: JsonElement? = this
    for (k in path) e = (e as? JsonObject)?.get(k)
    return e
}

fun JsonObject.float(vararg path: String, default: Float = 0f): Float =
    (at(*path) as? JsonPrimitive)?.floatOrNull ?: default

fun JsonObject.bool(vararg path: String): Boolean = (at(*path) as? JsonPrimitive)?.booleanOrNull ?: false

fun JsonObject.isNull(vararg path: String): Boolean = at(*path).let { it == null || it is JsonNull }

/** Copy with the value at [path] replaced; missing or null objects on the way are created. */
fun JsonObject.with(path: List<String>, value: JsonElement): JsonObject {
    val key = path.first()
    if (path.size == 1) return JsonObject(this + (key to value))
    val child = (this[key] as? JsonObject) ?: JsonObject(emptyMap())
    return JsonObject(this + (key to child.with(path.drop(1), value)))
}

fun JsonObject.with(vararg path: String, value: Float): JsonObject = with(path.toList(), JsonPrimitive(value))
fun JsonObject.with(vararg path: String, value: Boolean): JsonObject = with(path.toList(), JsonPrimitive(value))

/** `[min, max]` pair stored for size/flow pressure ranges. */
fun JsonObject.range(key: String): Pair<Float, Float>? =
    (this[key] as? kotlinx.serialization.json.JsonArray)?.let { it[0].jsonPrimitive.floatOrNull!! to it[1].jsonPrimitive.floatOrNull!! }

fun JsonObject.withRange(key: String, r: Pair<Float, Float>?): JsonObject = with(
    listOf(key),
    if (r == null) JsonNull else kotlinx.serialization.json.buildJsonArray { add(JsonPrimitive(r.first)); add(JsonPrimitive(r.second)) },
)
