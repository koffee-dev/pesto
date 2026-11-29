package pesto.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import pesto.ui.theme.FrescoMetrics
import pesto.ui.theme.FrescoPalette
import kotlin.test.Test
import kotlin.test.assertEquals

class ThemeTest {
    @Test
    fun darkPaletteMatchesSampledFresco() {
        val p = FrescoPalette.Dark
        assertEquals(Color(0xFF323232), p.chrome)
        assertEquals(Color(0xFF313131), p.strip)
        assertEquals(Color(0xFF252525), p.workspace)
        assertEquals(Color(0xFF2C2C2C), p.panel)
        assertEquals(Color(0xFF3A3A3A), p.panelBorder)
        assertEquals(Color(0xFF2F2F2F), p.field)
        assertEquals(Color(0xFF4A4A4A), p.chip)
        assertEquals(Color(0xFF1473E6), p.accent)
        assertEquals(Color(0xFFE6E6E6), p.text)
        assertEquals(Color(0xFF9A9A9A), p.textDim)
    }

    @Test
    fun metricsMatchCaptures() {
        assertEquals(48.dp, FrescoMetrics.topBar)
        assertEquals(48.dp, FrescoMetrics.column)
        assertEquals(48.dp, FrescoMetrics.toolPitch)
        assertEquals(40.dp, FrescoMetrics.strip)
        assertEquals(46.dp, FrescoMetrics.taskbar)
        assertEquals(62.dp, FrescoMetrics.thumb)
        assertEquals(255.dp, FrescoMetrics.sidePanel)
        assertEquals(40.dp, FrescoMetrics.menuRow)
        assertEquals(4.dp, FrescoMetrics.radius)
    }
}
