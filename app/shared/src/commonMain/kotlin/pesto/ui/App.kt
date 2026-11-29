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
import pesto.state.EditorState

/** What the shared UI needs from the platform. */
class AppHost(
    val listDocuments: () -> List<DocumentEntry>,
    val newDocumentPath: () -> String,
    val deleteDocument: (String) -> Unit,
    /** Lets the user pick an image; calls back with a readable file path, or never if cancelled. */
    val pickImage: (onPicked: (String) -> Unit) -> Unit,
    val screenSize: Pair<Int, Int>,
)

private enum class Screen { Home, Editor }

/** Creates the editor state and canvas controller the app and its platform host share. */
class AppModel(val engine: EngineApi) {
    val state = EditorState(engine)
    val controller = CanvasController(engine, GestureConfig(), snapAngleDeg = 5f).apply {
        onStrokeStart = state::beginStroke
        onStrokeEnd = state::endStroke
    }
}

@Composable
fun App(
    model: AppModel,
    host: AppHost,
    canvas: @Composable (Modifier) -> Unit,
    onDebug: () -> Unit = {},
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
            for (e in engine.pollEvents()) {
                state.onEvent(e)
                if (e is EngineEvent.DocumentOpened) controller.setDocumentSize(e.width, e.height)
                if (e is EngineEvent.Saved && screen == Screen.Home) documents = host.listDocuments()
            }
        }
    }

    fun create(p: SizePreset) {
        engine.command(Commands.newDocument(p.width, p.height, p.dpi, host.newDocumentPath()))
        screen = Screen.Editor
    }

    Box(Modifier.fillMaxSize()) {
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
                documentName = state.documentPath.substringAfterLast('/').substringAfterLast('\\').removeSuffix(".pesto"),
                onHome = {
                    engine.command(Commands.save())
                    engine.sync()
                    documents = host.listDocuments()
                    screen = Screen.Home
                },
                onDebug = onDebug,
                canvas = canvas,
            )
        }
    }
}
