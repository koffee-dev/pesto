package pesto.ui.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalDensity
import kotlinx.coroutines.delay
import pesto.state.FRAME_THUMB_DELAY_MS
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import pesto.engine.MotionInfo
import pesto.state.EditorState
import pesto.ui.decodeImage
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.*
import pesto.ui.theme.Fresco
import kotlin.math.roundToInt

private val FrameTile = 46.dp
private val FrameGap = 6.dp
/** The strip scrolls past this width instead of running off the screen. */
private val MaxStripWidth = 620.dp

/**
 * Fresco's Motion bar: the frame strip (thumbnails, "n/total", +) above the Play all / Settings
 * row, floating at the bottom centre of the workspace. Frames are created the first time Motion is
 * opened (the existing layers become Frame 1).
 */
@Composable
fun MotionBar(state: EditorState, ui: UiState, modifier: Modifier = Modifier) {
    val m = state.motion ?: return
    if (!m.enabled) return
    val density = LocalDensity.current
    val anchors = remember { HashMap<String, Rect>() }
    fun Modifier.anchor(key: String) = onGloballyPositioned { anchors[key] = it.boundsInWindow() }
    LaunchedEffect(state.frameThumbVersion, m.current) {
        delay(FRAME_THUMB_DELAY_MS)
        state.requestCurrentFrameThumbnail()
    }
    val frames = rememberScrollState()
    // Keep the current frame in view (new frames are added after it).
    LaunchedEffect(m.current, m.frames.size) {
        val pitch = with(density) { (FrameTile + FrameGap).roundToPx() }
        frames.animateScrollTo((m.current * pitch - frames.viewportSize / 2 + pitch / 2).coerceAtLeast(0))
    }
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Row(
            Modifier.widthIn(max = MaxStripWidth).background(Fresco.colors.panel, RoundedCornerShape(3.dp)).padding(horizontal = 8.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(FrameGap),
            verticalAlignment = Alignment.CenterVertically,
        ) {
          Row(
            Modifier.weight(1f, fill = false).horizontalScroll(frames).testTag("frame-strip"),
            horizontalArrangement = Arrangement.spacedBy(FrameGap),
          ) {
            for (index in m.frames.indices) {
                FrameThumb(
                    state, index, index == m.current,
                    Modifier.anchor("frame-$index")
                        .pointerInput(index, m.current) {
                            detectTapGestures(
                                onTap = { state.selectFrame(index) },
                                onLongPress = {
                                    if (index != m.current) state.selectFrame(index)
                                    ui.frameMenuIndex = index
                                    ui.open(Popover.FrameActions, anchors["frame-$index"] ?: Rect.Zero)
                                },
                            )
                        },
                )
            }
          }
            FrescoText("${m.current + 1}/${m.frames.size}", Modifier.padding(horizontal = 4.dp), style = Fresco.type.secondary)
            IconButton(FrescoIcons.Plus, "Add frame", { state.addFrame() }, size = 34.dp, iconSize = 18.dp)
        }
        Spacer(Modifier.height(4.dp))
        Row(
            Modifier.background(Fresco.colors.panel, RoundedCornerShape(3.dp)).padding(horizontal = 4.dp, vertical = 3.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            MotionButton(
                if (m.playing) FrescoIcons.Pause else FrescoIcons.Play,
                if (m.playing) "Pause" else "Play all",
                { state.playPauseMotion() },
            )
            MotionButton(FrescoIcons.Settings, "Settings",
                { ui.toggle(Popover.MotionSettings, anchors["settings"] ?: Rect.Zero) },
                Modifier.anchor("settings"), selected = ui.popover == Popover.MotionSettings)
        }
    }
}

/** One frame thumbnail: document-proportioned artwork over a checkerboard, blue when current. */
@Composable
private fun FrameThumb(state: EditorState, index: Int, selected: Boolean, modifier: Modifier) {
    val m = state.motion ?: return
    val id = m.frames.getOrNull(index) ?: return
    val bitmap = remember(state.thumbnails[id]) { state.thumbnails[id]?.let(::decodeImage) }
    val c = Fresco.colors
    Box(
        modifier.size(FrameTile).testTag("frame-thumb-$index").semanticsLabel("Frame ${index + 1}")
            .background(Color.White, RoundedCornerShape(2.dp))
            .border(if (selected) 2.dp else 1.dp, if (selected) c.accent else c.panelBorder, RoundedCornerShape(2.dp)),
        contentAlignment = Alignment.Center,
    ) {
        // The checker is content, not chrome: keep it inside the border and clip it to the tile's
        // rounded corners, so no check squares paint over the frame's edge.
        Box(
            Modifier.matchParentSize()
                .padding(if (selected) 2.dp else 1.dp)
                .clip(RoundedCornerShape(1.dp)),
        ) {
            Canvas(Modifier.matchParentSize()) {
                val cell = 6.dp.toPx()
                var y = 0
                while (y * cell < size.height) {
                    var x = y % 2
                    while (x * cell < size.width) {
                        drawRect(Color(0xFFEFEFEF), Offset(x * cell, y * cell), Size(cell, cell))
                        x += 2
                    }
                    y++
                }
            }
            if (bitmap != null) Image(bitmap, null, Modifier.fillMaxSize(), contentScale = ContentScale.Fit)
        }
    }
}

/** Icon-over-label button in the bottom row of the Motion bar, as captured. */
@Composable
private fun MotionButton(icon: ImageVector, label: String, onClick: () -> Unit, modifier: Modifier = Modifier, selected: Boolean = false) {
    val c = Fresco.colors
    Column(
        modifier.width(64.dp).height(46.dp).background(if (selected) c.selectedTile else Color.Transparent, RoundedCornerShape(3.dp))
            .instantTaps(label) { onClick() },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        FrescoIcon(icon, null, size = 20.dp, tint = if (selected) c.iconSelected else c.icon)
        Spacer(Modifier.height(2.dp))
        FrescoText(label, style = Fresco.type.secondary.copy(fontSize = 10.sp))
    }
}

/** Fresco's Motion settings popover, in the captured order. */
@Composable
fun MotionSettingsContent(state: EditorState, modifier: Modifier = Modifier) {
    val m: MotionInfo = state.motion ?: return
    val playbacks = listOf("Loop", "Once", "Bounce")
    Column(modifier.width(275.dp).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        FrescoText("Motion settings", style = Fresco.type.title)
        SliderRow("Frames/second", m.fps.toFloat(), 1f..60f, 1f, default = 12f, format = { it.roundToInt().toString() }, onChange = {
            state.setMotionSettings(fps = it.roundToInt())
        })
        FrescoText("Playback", style = Fresco.type.secondary)
        Dropdown(playbacks, playbacks.indexOf(m.playback).coerceAtLeast(0), { state.setMotionSettings(playback = playbacks[it]) })
        Box(Modifier.fillMaxWidth().height(1.dp).background(Fresco.colors.panelBorder))
        Row(Modifier.fillMaxWidth().height(24.dp), verticalAlignment = Alignment.CenterVertically) {
            FrescoText("Onion skin", Modifier.weight(1f))
            Toggle(m.onionSkin, { state.setMotionSettings(onionSkin = it) }, Modifier.testTag("onion-skin"))
        }
        SliderRow("Frames", m.onionFrames.toFloat(), 1f..5f, 1f, default = 3f, format = { it.roundToInt().toString() }, onChange = {
            state.setMotionSettings(onionFrames = it.roundToInt())
        })
        SliderRow("Opacity", m.onionOpacity * 100f, 1f..100f, 1f, default = 40f, format = { "${it.roundToInt()}%" }, onChange = {
            state.setMotionSettings(onionOpacity = it / 100f)
        })
    }
}

/** Long-press a frame: duplicate or delete it (Fresco's frame actions). */
@Composable
fun FrameActionsMenu(state: EditorState, ui: UiState) {
    val m = state.motion ?: return
    Menu("Frame actions") {
        item(FrescoIcons.Duplicate, "Duplicate frame", onClick = { state.duplicateFrame(); ui.close() })
        item(FrescoIcons.Trash, "Delete frame", m.frames.size > 1, {
            state.deleteFrame(ui.frameMenuIndex)
            ui.close()
        })
    }
}
