package pesto.ui.theme

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.jetbrains.compose.resources.Font
import pesto.res.Res
import pesto.res.source_sans_3_bold
import pesto.res.source_sans_3_regular
import pesto.res.source_sans_3_semibold

/** Colours sampled from Fresco 5.7 on Windows (see docs/research/fresco-ui-reference.md). */
@Immutable
data class FrescoPalette(
    val chrome: Color,
    val strip: Color,
    val workspace: Color,
    val panel: Color,
    val panelBorder: Color,
    val field: Color,
    val chip: Color,
    val accent: Color,
    val text: Color,
    val textDim: Color,
    val icon: Color,
    val iconSelected: Color,
    val selectedTile: Color,
    val toastBlue: Color,
    val toastDark: Color,
) {
    companion object {
        val Dark = FrescoPalette(
            chrome = Color(0xFF323232),
            strip = Color(0xFF313131),
            workspace = Color(0xFF252525),
            panel = Color(0xFF2C2C2C),
            panelBorder = Color(0xFF3A3A3A),
            field = Color(0xFF2F2F2F),
            chip = Color(0xFF4A4A4A),
            accent = Color(0xFF1473E6),
            text = Color(0xFFE6E6E6),
            textDim = Color(0xFF9A9A9A),
            icon = Color(0xFFB9B9B9),
            iconSelected = Color(0xFFFFFFFF),
            selectedTile = Color(0xFF3C3C3C),
            toastBlue = Color(0xFF1473E6),
            toastDark = Color(0xFF1E1E1E),
        )

        /** Fresco's light Appearance, matched to the light-theme help screenshots. */
        val Light = FrescoPalette(
            chrome = Color(0xFFF5F5F5),
            strip = Color(0xFFF5F5F5),
            workspace = Color(0xFFE1E1E1),
            panel = Color(0xFFFFFFFF),
            panelBorder = Color(0xFFD5D5D5),
            field = Color(0xFFFFFFFF),
            chip = Color(0xFFE1E1E1),
            accent = Color(0xFF1473E6),
            text = Color(0xFF2C2C2C),
            textDim = Color(0xFF6E6E6E),
            icon = Color(0xFF4B4B4B),
            iconSelected = Color(0xFFFFFFFF),
            selectedTile = Color(0xFFDADADA),
            toastBlue = Color(0xFF1473E6),
            toastDark = Color(0xFF323232),
        )
    }
}

/** Sizes measured from the 1920x1080 Windows captures; 1 capture px = 1 dp. */
object FrescoMetrics {
    val topBar = 48.dp
    val column = 48.dp
    val toolPitch = 48.dp
    val strip = 40.dp
    val taskbar = 46.dp
    val thumb = 62.dp
    val sidePanel = 255.dp
    val menuRow = 40.dp
    val radius = 4.dp
    val icon = 20.dp
}

@Immutable
data class FrescoType(
    val title: TextStyle,
    val row: TextStyle,
    val label: TextStyle,
    val secondary: TextStyle,
    val value: TextStyle,
)

@Immutable
data class FrescoStyle(val palette: FrescoPalette, val type: FrescoType, val dark: Boolean)

val LocalFresco = staticCompositionLocalOf<FrescoStyle> { error("FrescoTheme missing") }

/** Convenience accessors inside a [FrescoTheme]. */
object Fresco {
    val colors: FrescoPalette @Composable get() = LocalFresco.current.palette
    val type: FrescoType @Composable get() = LocalFresco.current.type
}

@Composable
fun frescoFontFamily(): FontFamily = FontFamily(
    Font(Res.font.source_sans_3_regular, FontWeight.Normal),
    Font(Res.font.source_sans_3_semibold, FontWeight.SemiBold),
    Font(Res.font.source_sans_3_bold, FontWeight.Bold),
)

@Composable
fun FrescoTheme(dark: Boolean = true, content: @Composable () -> Unit) {
    val palette = if (dark) FrescoPalette.Dark else FrescoPalette.Light
    val family = frescoFontFamily()
    fun style(size: Int, weight: FontWeight = FontWeight.Normal, color: Color = palette.text) =
        TextStyle(fontFamily = family, fontSize = size.sp, fontWeight = weight, color = color)
    val type = FrescoType(
        title = style(16, FontWeight.SemiBold),
        row = style(14),
        label = style(13),
        secondary = style(12, color = palette.textDim),
        value = style(12),
    )
    CompositionLocalProvider(LocalFresco provides FrescoStyle(palette, type, dark), content = content)
}
