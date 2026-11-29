package pesto.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.use
import org.jetbrains.skia.EncodedImageFormat
import pesto.ui.icons.FrescoIcons
import pesto.ui.theme.FrescoPalette
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Renders every Fresco icon at 2x on the chrome colour and checks each one actually draws. */
@OptIn(ExperimentalComposeUiApi::class)
class IconSheetScreenshot {
    @Test
    fun iconSheetRendersEveryIcon() {
        val icons = FrescoIcons.all
        assertEquals(59, icons.size)
        val cols = 10
        val cell = 96
        val rows = (icons.size + cols - 1) / cols
        val bg = FrescoPalette.Dark.chrome
        ImageComposeScene(cols * cell, rows * cell, Density(2f)) {
            Box(Modifier.size((cols * cell / 2).dp, (rows * cell / 2).dp).background(bg)) {
                icons.forEachIndexed { i, (name, icon) ->
                    val x = (i % cols) * cell / 2
                    val y = (i / cols) * cell / 2
                    Image(icon, name, Modifier.offset((x + 14).dp, (y + 6).dp).size(20.dp),
                        colorFilter = ColorFilter.tint(FrescoPalette.Dark.icon))
                    BasicText(name, Modifier.offset((x + 2).dp, (y + 33).dp),
                        style = TextStyle(color = FrescoPalette.Dark.textDim, fontSize = 6.sp))
                }
            }
        }.use { scene ->
            val image = scene.render()
            val bmp = org.jetbrains.skia.Bitmap.makeFromImage(image)
            val bgArgb = 0xFF323232.toInt()
            icons.forEachIndexed { i, (name, _) ->
                val x0 = (i % cols) * cell + 28
                val y0 = (i / cols) * cell + 12
                var ink = 0
                for (y in y0 until y0 + 40) for (x in x0 until x0 + 40) if (bmp.getColor(x, y) != bgArgb) ink++
                assertTrue(ink > 20, "icon $name draws nothing")
            }
            val out = File("build/screenshots").apply { mkdirs() }.resolve("icon-sheet.png")
            out.writeBytes(image.encodeToData(EncodedImageFormat.PNG)!!.bytes)
        }
    }
}
