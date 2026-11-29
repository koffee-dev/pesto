package pesto.platform

import java.util.prefs.Preferences

/** Settings in the Java preferences store (Windows registry under HKCU\Software\JavaSoft\Prefs). */
class DesktopSettingsStore(node: String = "pesto") : SettingsStore {
    private val prefs = Preferences.userRoot().node(node)
    override fun getString(key: String): String? = prefs.get(key, null)
    override fun putString(key: String, value: String?) {
        if (value == null) prefs.remove(key) else prefs.put(key, value)
        prefs.flush()
    }
}
