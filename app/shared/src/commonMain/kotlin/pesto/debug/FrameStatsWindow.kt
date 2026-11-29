package pesto.debug

/** Latency and frame-time percentiles over a sliding time window (for the latency overlay). */
class FrameStatsWindow(private val windowMs: Long) {
    private data class Sample(val atMs: Long, val latency: Float, val frame: Float)

    data class Summary(val count: Int, val latencyP50: Float, val latencyP95: Float, val frameP50: Float, val frameP95: Float)

    private val window = ArrayDeque<Sample>()
    /** Every sample ever added (for the exported report's histogram). */
    private val allLatencies = ArrayList<Float>()
    private val allFrames = ArrayList<Float>()

    fun add(nowMs: Long, inputToPresentMs: Float, frameMs: Float) {
        window.addLast(Sample(nowMs, inputToPresentMs, frameMs))
        allLatencies += inputToPresentMs
        allFrames += frameMs
    }

    private fun percentile(sorted: List<Float>, p: Float): Float =
        if (sorted.isEmpty()) 0f else sorted[((sorted.size - 1) * p).toInt().coerceIn(0, sorted.size - 1)]

    fun summary(nowMs: Long): Summary {
        while (window.isNotEmpty() && nowMs - window.first().atMs > windowMs) window.removeFirst()
        val lat = window.map { it.latency }.sorted()
        val fr = window.map { it.frame }.sorted()
        return Summary(window.size, percentile(lat, 0.5f), percentile(lat, 0.95f), percentile(fr, 0.5f), percentile(fr, 0.95f))
    }

    /** Counts of all latencies in `buckets` buckets of `bucketMs`; the last bucket collects everything above. */
    fun latencyHistogram(bucketMs: Float, buckets: Int): List<Int> = histogram(allLatencies, bucketMs, buckets)

    fun frameHistogram(bucketMs: Float, buckets: Int): List<Int> = histogram(allFrames, bucketMs, buckets)

    private fun histogram(values: List<Float>, bucketMs: Float, buckets: Int): List<Int> {
        val out = IntArray(buckets)
        for (v in values) out[(v / bucketMs).toInt().coerceIn(0, buckets - 1)]++
        return out.toList()
    }

    /** Percentiles over every sample (for the report). */
    fun overall(): Summary {
        val lat = allLatencies.sorted()
        val fr = allFrames.sorted()
        return Summary(lat.size, percentile(lat, 0.5f), percentile(lat, 0.95f), percentile(fr, 0.5f), percentile(fr, 0.95f))
    }
}
