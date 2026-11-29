package pesto.ui.kit

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput

/** Two taps within this many ms count as a double tap. */
const val DOUBLE_TAP_MS = 300L

/** Taps longer than this are presses (long-press gestures handle them). */
private const val TAP_MAX_MS = 400L

private class TapMemory {
    var last = Long.MIN_VALUE / 2
}

/**
 * Taps that act immediately: every tap calls [onTap] with `double = true` when it follows another
 * tap within [DOUBLE_TAP_MS]. Unlike `detectTapGestures(onDoubleTap)`, single taps are not delayed
 * while waiting for a possible second tap. Drags and long presses are not taps.
 */
@Composable
fun Modifier.instantTaps(key: Any?, onTap: (double: Boolean) -> Unit): Modifier {
    val memory = remember(key) { TapMemory() }
    val handler by rememberUpdatedState(onTap)
    return pointerInput(key) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            val up = waitForUpOrCancellation() ?: return@awaitEachGesture
            if (up.uptimeMillis - down.uptimeMillis > TAP_MAX_MS) return@awaitEachGesture
            val double = up.uptimeMillis - memory.last <= DOUBLE_TAP_MS
            memory.last = if (double) Long.MIN_VALUE / 2 else up.uptimeMillis
            handler(double)
        }
    }
}
