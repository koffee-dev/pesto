package pesto.platform

import android.view.HapticFeedbackConstants
import android.view.View
import java.lang.ref.WeakReference

/** Plays haptics through the attached view (the activity's content view). */
actual object Haptics {
    private var view = WeakReference<View>(null)

    fun attach(v: View) {
        view = WeakReference(v)
    }

    actual fun tick() {
        view.get()?.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
    }

    actual fun confirm() {
        view.get()?.performHapticFeedback(HapticFeedbackConstants.CONFIRM)
    }
}
