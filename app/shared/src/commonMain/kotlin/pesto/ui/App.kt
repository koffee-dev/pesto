package pesto.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import pesto.canvas.CanvasController
import pesto.engine.Commands
import pesto.engine.EngineApi
import pesto.engine.EngineEvent
import pesto.input.GestureConfig
import pesto.platform.Haptics
import pesto.platform.MemorySettingsStore
import pesto.platform.SettingsStore
import pesto.state.EditorState
import pesto.ui.editor.EditorScreen
import pesto.ui.editor.UiState
import pesto.ui.settings.ExperimentalHost
import pesto.ui.settings.ExperimentalTab
import pesto.ui.settings.SettingsScreen
import pesto.ui.settings.SettingsTab
import pesto.ui.theme.FrescoTheme
import kotlin.math.roundToInt

/** What the shared UI needs from the platform. */
class AppHost(
    val listDocuments: () -> List<DocumentEntry>,
    val newDocumentPath: () -> String,
    val deleteDocument: (String) -> Unit,
    /** Lets the user pick an image; calls back with a readable file path, or never if cancelled. */
    val pickImage: (onPicked: (String) -> Unit) -> Unit,
    val screenSize: Pair<Int, Int>,
    /** Lets the user pick a `.pbrush` or Photoshop `.abr` file; calls back with a readable path, or never if cancelled. */
    val pickBrushFile: (onPicked: (String) -> Unit) -> Unit,
    /** Settings > Experimental: input recordings and the device report. */
    val experimental: ExperimentalHost,
)

private enum class Screen { Home, Editor }

/** Creates the editor state and canvas controller the app and its platform host share. */
class AppModel(val engine: EngineApi, store: SettingsStore = MemorySettingsStore()) {
    val state = EditorState(engine, store = store)
    val ui = UiState()
    val controller = CanvasController(engine, GestureConfig(), snapAngleDeg = 5f).apply {
        onStrokeStart = state::beginStroke
        onStrokeEnd = state::endStroke
        onViewChanged = {
            state.zoomPercent = (it.zoom * 100f).roundToInt()
            state.view = it
        }
        toolDragMode = { state.transformMode || state.selectionMode }
        onToolDrag = state::toolPointer
        onHover = { x, y -> state.hover = if (x != null && y != null) x to y else null }
        onRotationSnap = Haptics::tick
        pickMode = { state.pickMode }
        onPick = state::pick
    }

    /**
     * Routes one engine event. Events that mean the picture changed request a frame: the canvas
     * renders on demand, and commands sent outside the canvas (Undo button, layer menu, layer
     * properties) would otherwise only show on the next touch.
     */
    fun onEngineEvent(e: EngineEvent) {
        state.onEvent(e)
        when (e) {
            is EngineEvent.DocumentOpened -> controller.setDocumentSize(e.width, e.height) // fits, which redraws
            is EngineEvent.UndoState, is EngineEvent.LayersChanged, is EngineEvent.Recovered -> controller.onNeedsFrame()
            // Playback, frame switches and onion-skin settings all change the picture.
            is EngineEvent.Motion -> {
                controller.animating = e.info.playing
                controller.onNeedsFrame()
            }
            else -> {}
        }
    }
}

@Composable
fun App(
    model: AppModel,
    host: AppHost,
    canvas: @Composable (Modifier) -> Unit,
) {
    val engine = model.engine
    val state = model.state
    val controller = model.controller
    var screen by remember { mutableStateOf(Screen.Home) }
    var documents by remember { mutableStateOf(host.listDocuments()) }

    LaunchedEffect(Unit) {
        engine.command(Commands.requestBrushes())
        while (true) {
            withFrameNanos { }
            controller.tick()
            for (e in engine.pollEvents()) {
                model.onEngineEvent(e)
                if (e is EngineEvent.Saved && screen == Screen.Home) documents = host.listDocuments()
            }
        }
    }

    fun create(p: SizePreset) {
        engine.command(Commands.newDocument(p.width, p.height, p.dpi, host.newDocumentPath()))
        screen = Screen.Editor
    }

    FrescoTheme(dark = model.ui.dark) { Box(Modifier.fillMaxSize()) {
        when (screen) {
            Screen.Home -> DocumentListScreen(
                documents = documents,
                presets = sizePresets(host.screenSize.first, host.screenSize.second),
                onOpen = { engine.command(Commands.open(it.path)); screen = Screen.Editor },
                onCreate = ::create,
                onDelete = { host.deleteDocument(it.path); documents = host.listDocuments() },
                onImport = {
                    host.pickImage { path ->
                        create(sizePresets(host.screenSize.first, host.screenSize.second).first())
                        engine.command(Commands.importImageFile(path))
                    }
                },
            )
            Screen.Editor -> EditorScreen(
                state = state,
                ui = model.ui,
                documentName = state.documentPath.substringAfterLast('/').substringAfterLast('\\').removeSuffix(".pesto"),
                onHome = {
                    engine.command(Commands.save())
                    engine.sync()
                    documents = host.listDocuments()
                    screen = Screen.Home
                },
                onSettings = { model.ui.close(); model.ui.settingsOpen = true },
                onAddBrushes = { host.pickBrushFile(state::importBrushes) },
                canvas = canvas,
            )
        }
        if (model.ui.settingsOpen) {
            SettingsScreen(
                tabs = listOf(
                    SettingsTab("Experimental") {
                        ExperimentalTab(engine, model.ui, controller.gestureConfig, { controller.gestureConfig = it }, host.experimental)
                    },
                ),
                onClose = { model.ui.settingsOpen = false },
            )
        }
    } }
}
