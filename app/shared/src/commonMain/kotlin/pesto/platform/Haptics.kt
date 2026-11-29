package pesto.platform

/** Short haptic feedback: [tick] for snaps and mode changes, [confirm] for completed actions. */
expect object Haptics {
    fun tick()
    fun confirm()
}
