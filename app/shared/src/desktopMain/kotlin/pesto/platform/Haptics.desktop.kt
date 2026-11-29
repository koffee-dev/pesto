package pesto.platform

/** Desktop has no haptics. */
actual object Haptics {
    actual fun tick() {}
    actual fun confirm() {}
}
