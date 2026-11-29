package pesto.ui.kit

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.use
import org.jetbrains.skia.EncodedImageFormat
import pesto.ui.icons.FrescoIcons
import pesto.ui.theme.Fresco
import pesto.ui.theme.FrescoTheme
import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

/** Every kit component in its main states, written to build/screenshots/kit-gallery.png for review. */
@OptIn(ExperimentalComposeUiApi::class)
class KitGalleryScreenshot {
    @Test
    fun kitGallery() {
        ImageComposeScene(1100, 640, Density(1f)) {
            FrescoTheme {
                Row(Modifier.fillMaxSize().background(Fresco.colors.workspace).padding(24.dp), horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                    Column(Modifier.width(48.dp).background(Fresco.colors.chrome).padding(4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        ToolButton(FrescoIcons.PixelBrush, "Pixel", selected = true, hasSubmenu = true, onTap = {})
                        ToolButton(FrescoIcons.Eraser, "Eraser", selected = false, hasSubmenu = true, onTap = {})
                        ToolButton(FrescoIcons.Type, "Type", selected = false, hasSubmenu = false, onTap = {})
                        IconButton(FrescoIcons.Layers, "Layers", {}, selected = true)
                        IconButton(FrescoIcons.AddLayer, "Add", {}, hasSubmenu = true)
                        IconButton(FrescoIcons.Undo, "Undo", {}, enabled = false)
                    }
                    Column(Modifier.width(40.dp).background(Fresco.colors.strip).padding(5.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Well("6", null, 6f, 1f..100f, {}, {})
                        Well("", FrescoIcons.Smoothing, 0f, 0f..100f, {}, {})
                        Well("54%", FrescoIcons.Flow, 54f, 0f..100f, {}, {})
                    }
                    Column(Modifier.width(255.dp).frescoSurface().padding(16.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                        FrescoText("Layer properties", style = Fresco.type.title)
                        Dropdown(listOf("Normal", "Multiply"), 0, {})
                        SliderRow("Layer opacity", 100f, 0f..100f, 1f, 100f, { "${it.toInt()}" }, {})
                        SliderRow("Spacing", 8f, 0f..100f, 1f, 8f, { "${it.toInt()}%" }, {})
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) { Toggle(true, {}); Toggle(false, {}) }
                        SegmentedControl(listOf("All", "Pixel", "Live", "Vector"), 1, {})
                        ToastHost(ToastState().apply { show("Paint inside on", ToastStyle.Blue) })
                        ToastHost(ToastState().apply { show("Live brushes arrives in a later Pesto update") })
                    }
                    Box(Modifier.frescoSurface()) {
                        Menu("Layer actions") {
                            item(FrescoIcons.AddLayer, "Add layer") {}
                            item(FrescoIcons.Eye, "Show layer") {}
                            item(FrescoIcons.HideOthers, "Hide all other layers") {}
                            item(FrescoIcons.Trash, "Delete layer") {}
                            divider()
                            item(FrescoIcons.Paste, "Paste from clipboard", enabled = false) {}
                            item(FrescoIcons.Lock, "Lock layer") {}
                        }
                    }
                    Column(Modifier.width(220.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        Box(Modifier.frescoSurface()) {
                            Accordion("Color Wheel", expanded = true, onToggle = {}) { FrescoText("(wheel)", style = Fresco.type.secondary) }
                        }
                        NumericKeypad(50f, 1f..100f, {})
                    }
                }
            }
        }.use { scene ->
            val image = scene.render()
            val out = File("build/screenshots").apply { mkdirs() }.resolve("kit-gallery.png")
            out.writeBytes(image.encodeToData(EncodedImageFormat.PNG)!!.bytes)
            assertTrue(out.length() > 0)
        }
    }
}
