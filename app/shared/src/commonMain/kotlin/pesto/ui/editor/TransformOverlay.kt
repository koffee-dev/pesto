package pesto.ui.editor

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import pesto.state.EditorState
import pesto.state.TransformHandle
import pesto.ui.icons.FrescoIcons
import pesto.ui.kit.IconButton
import pesto.ui.kit.PillButton
import pesto.ui.kit.frescoSurface
import pesto.ui.theme.Fresco

/**
 * The Move & transform box over the canvas: the transformed bounds outlined in blue with square
 * handles at the corners and edge midpoints (corners scale uniformly, edges stretch; drag inside to
 * move, outside to rotate). Drawn in the canvas view's screen px.
 */
@Composable
fun TransformOverlay(state: EditorState, modifier: Modifier = Modifier) {
    val t = state.transform ?: return
    @Suppress("UNUSED_VARIABLE") val version = state.transformVersion // redraw on every change
    val view = state.view
    val accent = Fresco.colors.accent
    Canvas(modifier.testTag("transform-box")) {
        fun screen(p: Pair<Float, Float>) = view.canvasToScreen(p.first, p.second).let { (x, y) -> Offset(x, y) }
        val corners = t.corners().map(::screen)
        val outline = Path().apply {
            moveTo(corners[0].x, corners[0].y)
            for (c in corners.drop(1)) lineTo(c.x, c.y)
            close()
        }
        // A dark halo under the blue line keeps it visible on any artwork.
        drawPath(outline, Color.Black.copy(alpha = 0.35f), style = Stroke(3.dp.toPx()))
        drawPath(outline, accent, style = Stroke(1.5.dp.toPx()))
        val side = 11.dp.toPx()
        for (h in TransformHandle.entries) {
            val p = screen(t.handle(h))
            val topLeft = Offset(p.x - side / 2, p.y - side / 2)
            drawRect(Color.White, topLeft, Size(side, side))
            drawRect(accent, topLeft, Size(side, side), style = Stroke(1.5.dp.toPx()))
        }
    }
}

/** Move & transform actions at the bottom of the workspace: flips, reset, Cancel and Done. */
@Composable
fun TransformBar(state: EditorState, modifier: Modifier = Modifier) {
    if (state.transform == null) return
    Row(
        modifier.frescoSurface().padding(horizontal = 10.dp, vertical = 6.dp).testTag("transform-bar"),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(FrescoIcons.FlipHorizontal, "Flip horizontal", { state.flipTransform(horizontal = true) }, size = 36.dp)
        IconButton(FrescoIcons.FlipVertical, "Flip vertical", { state.flipTransform(horizontal = false) }, size = 36.dp)
        IconButton(FrescoIcons.Reset, "Reset transform", { state.resetTransform() }, size = 36.dp)
        Spacer(Modifier.width(8.dp))
        PillButton("Cancel", onClick = state::cancelTransform)
        PillButton("Done", primary = true, onClick = state::commitTransform)
    }
}
