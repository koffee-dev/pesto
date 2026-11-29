package pesto.ui.kit

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitTouchSlopOrCancellation
import androidx.compose.foundation.gestures.drag
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import pesto.ui.theme.Fresco
import pesto.ui.theme.FrescoMetrics

/** Remembers where each floating panel (and the Touch Shortcut) was last dragged to, by id. */
class PanelPositions {
    private val map = mutableStateMapOf<String, DpOffset>()
    fun get(id: String): DpOffset? = map[id]
    fun set(id: String, offset: DpOffset) {
        map[id] = offset
    }
    fun snapshot(): Map<String, DpOffset> = map.toMap()
}

/**
 * Draggable floating panel (e.g. Brush settings). Must be placed in a full-window parent: the panel
 * stays inside that area however far it is dragged. Its position persists in [positions] under [id].
 */
@Composable
fun FloatingPanel(
    id: String,
    title: String?,
    defaultOffset: DpOffset,
    positions: PanelPositions,
    modifier: Modifier = Modifier,
    handleWidth: Dp = 36.dp,
    content: @Composable ColumnScope.() -> Unit,
) {
    val pos = positions.get(id) ?: defaultOffset
    var handle by remember { mutableStateOf<LayoutCoordinates?>(null) }
    Layout(
        content = {
            Column(modifier.testTag("floating-panel").frescoSurface()) {
                Box(
                    Modifier.fillMaxWidth().height(20.dp).testTag("panel-handle")
                        .onGloballyPositioned { handle = it }
                        .pointerInput(id) {
                            // Measured in window coordinates from the down point, so the drag follows the
                            // finger exactly (slop distance included) while the handle moves under it.
                            awaitEachGesture {
                                val down = awaitFirstDown()
                                val coords = handle ?: return@awaitEachGesture
                                val downWin = coords.localToWindow(down.position)
                                val start = positions.get(id) ?: defaultOffset
                                fun place(win: Offset) {
                                    val d = win - downWin
                                    positions.set(id, DpOffset(start.x + d.x.toDp(), start.y + d.y.toDp()))
                                }
                                val slop = awaitTouchSlopOrCancellation(down.id) { ch, _ -> ch.consume() } ?: return@awaitEachGesture
                                place(coords.localToWindow(slop.position))
                                drag(down.id) { ch ->
                                    ch.consume()
                                    place(coords.localToWindow(ch.position))
                                }
                            }
                        },
                    contentAlignment = Alignment.Center,
                ) { Box(Modifier.size(handleWidth, 3.dp).clip(CircleShape).background(Fresco.colors.chip)) }
                if (title != null) {
                    FrescoText(title, Modifier.padding(start = 16.dp, end = 16.dp, bottom = 8.dp),
                        style = Fresco.type.row.copy(fontWeight = FontWeight.SemiBold))
                }
                content()
            }
        },
        modifier = Modifier.fillMaxSize(),
    ) { measurables, constraints ->
        val p = measurables.first().measure(constraints.copy(minWidth = 0, minHeight = 0))
        layout(constraints.maxWidth, constraints.maxHeight) {
            val x = pos.x.roundToPx().coerceIn(0, (constraints.maxWidth - p.width).coerceAtLeast(0))
            val y = pos.y.roundToPx().coerceIn(0, (constraints.maxHeight - p.height).coerceAtLeast(0))
            p.place(x, y)
        }
    }
}

/** Panel docked to the right, between the layer thumbnails and the taskbar (255 dp). */
@Composable
fun SidePanel(title: String, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(modifier.width(FrescoMetrics.sidePanel).fillMaxHeight().background(Fresco.colors.workspace)) {
        FrescoText(title, Modifier.padding(16.dp), style = Fresco.type.title)
        content()
    }
}

enum class ToastStyle { Dark, Blue }

/** Queue-less toast: a new message replaces the visible one and restarts its timer. */
class ToastState {
    class Toast(val id: Long, val text: String, val style: ToastStyle)

    private var nextId = 0L
    var current by mutableStateOf<Toast?>(null)
        private set

    fun show(text: String, style: ToastStyle = ToastStyle.Dark) {
        current = Toast(nextId++, text, style)
    }

    internal fun hide(id: Long) {
        if (current?.id == id) current = null
    }

    companion object {
        const val DURATION_MS = 2500L
    }
}

/** Shows [state]'s toast as a pill, hiding it after [ToastState.DURATION_MS]. */
@Composable
fun ToastHost(state: ToastState, modifier: Modifier = Modifier) {
    val t = state.current ?: return
    LaunchedEffect(t.id) {
        delay(ToastState.DURATION_MS)
        state.hide(t.id)
    }
    val c = Fresco.colors
    Box(
        modifier.clip(CircleShape)
            .background(if (t.style == ToastStyle.Blue) c.toastBlue else c.toastDark)
            .padding(horizontal = 16.dp, vertical = 7.dp),
    ) { FrescoText(t.text, color = c.iconSelected) }
}
