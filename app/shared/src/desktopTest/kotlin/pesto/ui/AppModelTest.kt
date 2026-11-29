package pesto.ui

import pesto.engine.EngineEvent
import pesto.engine.LayerInfo
import pesto.state.RecordingEngine
import kotlin.test.Test
import kotlin.test.assertEquals

class AppModelTest {
    private val model = AppModel(RecordingEngine())
    private var frames = 0

    init {
        model.controller.onNeedsFrame = { frames++ }
    }

    @Test
    fun undoButtonResultIsRedrawnWithoutFurtherInput() {
        // The top-bar Undo sends a command directly; the engine answers with UndoState + LayersChanged.
        model.state.undo()
        model.onEngineEvent(EngineEvent.UndoState(canUndo = false, canRedo = true))
        assertEquals(1, frames)
        model.onEngineEvent(EngineEvent.LayersChanged(listOf(LayerInfo(1, "Pixel", "Layer 1", true, false, false, 1f, "Normal")), 1))
        assertEquals(2, frames)
    }

    @Test
    fun eventsThatDoNotChangeThePictureDoNotRedraw() {
        model.onEngineEvent(EngineEvent.FrameStats(10f, 8f))
        model.onEngineEvent(EngineEvent.Thumbnail(1, ByteArray(0)))
        model.onEngineEvent(EngineEvent.ColorPicked(listOf(0f, 0f, 0f, 1f)))
        assertEquals(0, frames)
    }

    @Test
    fun openedDocumentSetsCanvasSizeAndRedraws() {
        model.onEngineEvent(EngineEvent.DocumentOpened(800, 600, 132f, "/d.pesto"))
        assertEquals(1, frames)
    }
}
