package pesto.platform

/** Small persistent key/value store for app settings and brush preferences. */
interface SettingsStore {
    fun getString(key: String): String?
    /** Stores [value], or removes the key when it is null. */
    fun putString(key: String, value: String?)
}

/** In-memory store (tests, previews). */
class MemorySettingsStore : SettingsStore {
    private val map = HashMap<String, String>()
    override fun getString(key: String): String? = map[key]
    override fun putString(key: String, value: String?) {
        if (value == null) map.remove(key) else map[key] = value
    }
}

/** A list of strings stored as lines under [key]. */
fun SettingsStore.getList(key: String): List<String> = getString(key)?.split('\n')?.filter { it.isNotEmpty() }.orEmpty()

fun SettingsStore.putList(key: String, values: Collection<String>) = putString(key, values.joinToString("\n"))
