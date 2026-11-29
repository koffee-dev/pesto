package pesto.ui.panels

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.height
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.use
import org.jetbrains.skia.EncodedImageFormat
import pesto.engine.Commands
import pesto.engine.EngineConfig
import pesto.engine.NativeEngine
import pesto.state.EditorState
import pesto.ui.kit.frescoSurface
import pesto.ui.theme.Fresco
import pesto.ui.theme.FrescoTheme
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertTrue

/** Renders panels with the real engine (live brush previews) into build/screenshots for review. */
@OptIn(ExperimentalComposeUiApi::class)
class PanelScreenshots {
    private fun withEngine(block: (NativeEngine, EditorState) -> Unit) {
        val dir = Files.createTempDirectory("pesto-panels").toFile()
        val brushes = File("../../engine/assets/brushes").takeIf { it.isDirectory }?.absolutePath
        NativeEngine(EngineConfig(cacheDir = dir.resolve("cache").path, brushesDir = brushes)).use { engine ->
            val state = EditorState(engine)
            engine.command(Commands.requestBrushes())
            engine.command(Commands.newDocument(800, 600, 132f, dir.resolve("p.pesto").path))
            engine.sync()
            engine.pollEvents().forEach(state::onEvent)
            block(engine, state)
        }
        dir.deleteRecursively()
    }

    private fun shoot(name: String, w: Int, h: Int, engine: NativeEngine, state: EditorState, content: @androidx.compose.runtime.Composable () -> Unit) {
        ImageComposeScene(w, h, Density(1f)) {
            FrescoTheme { Box(Modifier.fillMaxSize().background(Fresco.colors.workspace).padding(20.dp)) { Box(Modifier.frescoSurface()) { content() } } }
        }.use { scene ->
            var t = 0L
            fun frame() = run { t += 16_000_000L; engine.sync(); engine.pollEvents().forEach(state::onEvent); scene.render(t) }
            var image = frame()
            repeat(8) { image = frame() }
            val out = File("build/screenshots").apply { mkdirs() }.resolve("$name.png")
            out.writeBytes(image.encodeToData(EncodedImageFormat.PNG)!!.bytes)
            assertTrue(out.length() > 0)
        }
    }

    @Test
    fun brushesPanel() = withEngine { engine, state ->
        state.selectBrush("pesto.sketch.pencil")
        state.toggleFavorite("pesto.sketch.pencil")
        shoot("brushes-panel", 600, 760, engine, state) { BrushesPanel(state, {}, {}) }
    }

    @Test
    fun brushSettingsPanel() = withEngine { engine, state ->
        state.selectBrush("pesto.dry.chalk")
        state.setSize(60f)
        engine.command(Commands.requestBrushPreset(state.activeBrushId))
        engine.sync(); engine.pollEvents().forEach(state::onEvent)
        val samples = (0..30).map { i -> pesto.engine.PadSample(20f + i * 7f, 55f + 30f * kotlin.math.sin(i / 5f), 0.3f + 0.6f * kotlin.math.sin(i / 30f * 3.14f), i * 8L) }
        state.padStroke(270, 110, samples)
        shoot("brush-settings", 330, 820, engine, state) { BrushSettingsContent(state) }
    }

    @Test
    fun colorPanel() = withEngine { engine, state ->
        state.setColor(pesto.state.Hsva(210f, 0.8f, 0.85f, 1f))
        listOf(0f, 40f, 120f, 280f).forEach { state.addRecentColor(pesto.state.Hsva(it, 0.7f, 0.8f, 1f)) }
        shoot("color-panel", 360, 560, engine, state) { ColorPanel(state) }
    }

    @Test
    fun motionBar() = withEngine { engine, state ->
        engine.command(Commands.motionEnable())
        engine.command(Commands.addFrame())
        engine.sync(); engine.pollEvents().forEach(state::onEvent)
        state.requestFrameThumbnails()
        engine.sync(); engine.pollEvents().forEach(state::onEvent)
        shoot("motion-bar", 420, 150, engine, state) { pesto.ui.editor.MotionBar(state, pesto.ui.editor.UiState()) }
    }

    @Test
    fun motionSettings() = withEngine { engine, state ->
        engine.command(Commands.motionEnable())
        engine.sync(); engine.pollEvents().forEach(state::onEvent)
        shoot("motion-settings", 330, 500, engine, state) { pesto.ui.editor.MotionSettingsContent(state) }
    }

    @Test
    fun layerStrip() = withEngine { engine, state ->
        engine.command(Commands.addLayer())
        engine.command(Commands.addLayer())
        engine.command(Commands.addLayer())
        engine.command(Commands.requestLayers())
        engine.sync(); engine.pollEvents().forEach(state::onEvent)
        val ids = state.layers.map { it.id }
        engine.command(Commands.group(listOf(ids[1], ids[2])))
        engine.command(Commands.createMask(ids[3], fromContents = false))
        engine.sync(); engine.pollEvents().forEach(state::onEvent)
        state.setClipped(ids[2], true)
        engine.sync(); engine.pollEvents().forEach(state::onEvent)
        shoot("layer-strip", 180, 560, engine, state) {
            pesto.ui.editor.LayerThumbnails(state, pesto.ui.editor.UiState(), 0.dp, 520.dp)
        }
    }
}
