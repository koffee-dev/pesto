package pesto.engine

/** JNI entry points into the Rust engine (`pesto-ffi`). Same library on Android and desktop. */
object PestoNative {
    init {
        System.loadLibrary("pesto_ffi")
    }

    external fun version(): String
    external fun create(configJson: String): Long
    external fun destroy(handle: Long)
    external fun stroke(
        handle: Long, phase: Int, tool: Int,
        samples: FloatArray, times: LongArray, count: Int,
        predicted: FloatArray, predictedTimes: LongArray, predictedCount: Int,
    )
    external fun command(handle: Long, json: String)
    external fun requestFrame(handle: Long, vsyncNanos: Long)
    external fun sync(handle: Long)
    external fun pollEvents(handle: Long): String
    external fun attachOffscreen(handle: Long, width: Int, height: Int)
    external fun attachAndroidSurface(handle: Long, surface: Any, width: Int, height: Int)
    external fun resize(handle: Long, width: Int, height: Int)
    external fun detachSurface(handle: Long)
    external fun readOffscreen(handle: Long, dst: IntArray): Boolean
    external fun installPenHook(handle: Long, hwnd: Long): Boolean
    external fun readPenSamples(handle: Long, dst: FloatArray, times: LongArray): Int
}

/** Floats per pen sample from [PestoNative.readPenSamples]: screen x, y, pressure, tilt, orientation, flags. */
const val PEN_STRIDE = 6

/** [EngineApi] backed by the native engine. */
class NativeEngine(config: EngineConfig) : EngineApi {
    private var handle: Long = PestoNative.create(config.toJson())

    private fun h(): Long {
        check(handle != 0L) { "engine closed" }
        return handle
    }

    override fun stroke(
        phase: StrokePhase, tool: ToolKind,
        samples: FloatArray, times: LongArray, count: Int,
        predicted: FloatArray, predictedTimes: LongArray, predictedCount: Int,
    ) = PestoNative.stroke(h(), phase.id, tool.id, samples, times, count, predicted, predictedTimes, predictedCount)

    override fun command(json: String) = PestoNative.command(h(), json)
    override fun requestFrame(vsyncNanos: Long) = PestoNative.requestFrame(h(), vsyncNanos)
    override fun sync() = PestoNative.sync(h())
    override fun pollEvents(): List<EngineEvent> = EngineEvents.parse(PestoNative.pollEvents(h()))

    fun attachOffscreen(width: Int, height: Int) = PestoNative.attachOffscreen(h(), width, height)
    fun attachAndroidSurface(surface: Any, width: Int, height: Int) = PestoNative.attachAndroidSurface(h(), surface, width, height)
    fun resize(width: Int, height: Int) = PestoNative.resize(h(), width, height)
    fun detachSurface() = PestoNative.detachSurface(h())
    fun readOffscreen(dst: IntArray): Boolean = PestoNative.readOffscreen(h(), dst)
    fun installPenHook(hwnd: Long): Boolean = PestoNative.installPenHook(h(), hwnd)
    fun readPenSamples(dst: FloatArray, times: LongArray): Int = PestoNative.readPenSamples(h(), dst, times)

    override fun close() {
        if (handle != 0L) {
            PestoNative.destroy(handle)
            handle = 0L
        }
    }
}
