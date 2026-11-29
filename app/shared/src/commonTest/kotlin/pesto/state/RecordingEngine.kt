package pesto.state

import pesto.engine.EngineApi
import pesto.engine.EngineEvent
import pesto.engine.StrokePhase
import pesto.engine.ToolKind

/** Engine fake that records command JSON. */
internal class RecordingEngine : EngineApi {
    val commands = mutableListOf<String>()
    override fun stroke(phase: StrokePhase, tool: ToolKind, samples: FloatArray, times: LongArray, count: Int,
                        predicted: FloatArray, predictedTimes: LongArray, predictedCount: Int) {}
    override fun command(json: String) { commands += json }
    override fun requestFrame(vsyncNanos: Long) {}
    override fun sync() {}
    override fun pollEvents(): List<EngineEvent> = emptyList()
    override fun close() {}
}

/** Value of the most recent SetEraser command, or null if none was sent. */
internal fun RecordingEngine.lastEraser(): Boolean? =
    commands.lastOrNull { "SetEraser" in it }?.let { "true" in it }

internal fun RecordingEngine.eraserCommands(): Int = commands.count { "SetEraser" in it }
