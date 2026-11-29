package pesto.engine

/** Floats per input sample sent to the engine: x, y (canvas px), pressure, tilt, orientation. */
const val SAMPLE_STRIDE = 5

enum class StrokePhase(val id: Int) { Down(0), Move(1), Up(2), Cancel(3) }

enum class ToolKind(val id: Int) { Stylus(0), StylusEraser(1), Finger(2), Mouse(3) }

/** What the UI talks to. Calls return immediately; the engine works on its own render thread. */
interface EngineApi : AutoCloseable {
    /** Sends a batch of samples (stride [SAMPLE_STRIDE]) plus predicted samples for one stroke phase. */
    fun stroke(
        phase: StrokePhase,
        tool: ToolKind,
        samples: FloatArray,
        times: LongArray,
        count: Int,
        predicted: FloatArray,
        predictedTimes: LongArray,
        predictedCount: Int,
    )

    /** Sends a low-frequency command, built with [Commands]. */
    fun command(json: String)

    /** Asks for a frame; [vsyncNanos] is on the same clock as input timestamps. */
    fun requestFrame(vsyncNanos: Long)

    /** Blocks until everything sent so far has been handled (tests, shutdown). */
    fun sync()

    fun pollEvents(): List<EngineEvent>
}
