package pesto.ui.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import pesto.state.ShortcutMode
import pesto.state.TouchShortcutState
import pesto.ui.kit.PanelPositions
import pesto.ui.theme.Fresco

const val TOUCH_SHORTCUT_ID = "touch-shortcut"
private val Diameter = 76.dp
/** Dragging further than this from the press point moves the circle instead of changing mode. */
private const val MOVE_DISTANCE_DP = 64f
private const val DOUBLE_TAP_MS = 300L

/**
 * Fresco's Touch Shortcut circle. Hold = primary, slide past the inner ring = secondary,
 * double-tap = lock (centre turns blue), drag well away = reposition (saved in [positions]).
 * [defaultOffset] is its top-left inside the full-canvas parent.
 */
@Composable
fun TouchShortcut(state: TouchShortcutState, positions: PanelPositions, defaultOffset: DpOffset, modifier: Modifier = Modifier) {
    val pos = positions.get(TOUCH_SHORTCUT_ID) ?: defaultOffset
    var coords by remember { mutableStateOf<LayoutCoordinates?>(null) }
    var lastTapUp by remember { mutableStateOf<Long?>(null) }
    val accent = Fresco.colors.accent
    Box(
        modifier.offset(pos.x, pos.y).size(Diameter).testTag("touch-shortcut")
            .semantics { contentDescription = "Touch Shortcut" }
            .onGloballyPositioned { coords = it }
            .pointerInput(state) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    val c = coords ?: return@awaitEachGesture
                    val downWin = c.localToWindow(down.position)
                    val centreWin = c.localToWindow(Offset(size.width / 2f, size.height / 2f))
                    val start = positions.get(TOUCH_SHORTCUT_ID) ?: defaultOffset
                    down.consume()
                    state.press()
                    var moving = false
                    var moved = false
                    while (true) {
                        val ev = awaitPointerEvent()
                        val ch = ev.changes.firstOrNull { it.id == down.id } ?: break
                        ch.consume()
                        if (!ch.pressed) break
                        val win = c.localToWindow(ch.position)
                        val fromDown = (win - downWin).getDistance().toDp().value
                        if (fromDown > 4f) moved = true
                        if (!moving && fromDown > MOVE_DISTANCE_DP) {
                            moving = true
                            state.release()
                        }
                        if (moving) {
                            val d = win - downWin
                            positions.set(TOUCH_SHORTCUT_ID, DpOffset(start.x + d.x.toDp(), start.y + d.y.toDp()))
                        } else {
                            state.dragTo((win - centreWin).getDistance().toDp().value)
                        }
                    }
                    if (!moving) state.release()
                    val now = currentEvent.changes.firstOrNull()?.uptimeMillis ?: 0L
                    if (!moved) {
                        val prev = lastTapUp
                        if (prev != null && now - prev < DOUBLE_TAP_MS) {
                            state.doubleTap()
                            lastTapUp = null
                        } else {
                            lastTapUp = now
                        }
                    }
                }
            },
    ) {
        Canvas(Modifier.size(Diameter)) {
            val r = size.minDimension / 2
            drawCircle(Color.White.copy(alpha = 0.2f), r)
            drawCircle(Color.White.copy(alpha = 0.7f), r - 0.75.dp.toPx(), style = Stroke(1.5.dp.toPx()))
            val inner = when (state.mode) {
                ShortcutMode.Locked -> accent
                ShortcutMode.Primary, ShortcutMode.Secondary -> Color.White.copy(alpha = 0.85f)
                ShortcutMode.Idle -> Color.White.copy(alpha = 0.35f)
            }
            drawCircle(inner, r * 0.36f)
            if (state.mode == ShortcutMode.Secondary) {
                drawCircle(Color.White.copy(alpha = 0.85f), r - 4.dp.toPx(), style = Stroke(3.dp.toPx()))
            }
        }
    }
}
