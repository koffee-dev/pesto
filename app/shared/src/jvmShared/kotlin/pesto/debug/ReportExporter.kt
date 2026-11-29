package pesto.debug

import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import java.io.File
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/**
 * Packs what the owner sends back from a device checkpoint into one zip: device facts, frame and
 * latency statistics, and input recordings (which become replay tests).
 */
object ReportExporter {
    fun export(outDir: File, device: Map<String, String>, stats: FrameStatsWindow, recordings: List<File>, timestamp: String): File {
        outDir.mkdirs()
        val zip = File(outDir, "pesto-report-$timestamp.zip")
        val overall = stats.overall()
        val statsJson = buildJsonObject {
            put("frames", overall.count)
            put("latency_p50_ms", overall.latencyP50)
            put("latency_p95_ms", overall.latencyP95)
            put("frame_p50_ms", overall.frameP50)
            put("frame_p95_ms", overall.frameP95)
            putJsonArray("latency_histogram_5ms") { stats.latencyHistogram(5f, 20).forEach { add(kotlinx.serialization.json.JsonPrimitive(it)) } }
            putJsonArray("frame_histogram_2ms") { stats.frameHistogram(2f, 20).forEach { add(kotlinx.serialization.json.JsonPrimitive(it)) } }
        }
        val deviceJson = buildJsonObject { device.forEach { (k, v) -> put(k, v) } }
        ZipOutputStream(zip.outputStream()).use { z ->
            fun entry(name: String, bytes: ByteArray) {
                z.putNextEntry(ZipEntry(name))
                z.write(bytes)
                z.closeEntry()
            }
            entry("device.json", deviceJson.toString().encodeToByteArray())
            entry("stats.json", statsJson.toString().encodeToByteArray())
            recordings.filter { it.isFile }.forEach { entry("recordings/${it.name}", it.readBytes()) }
        }
        return zip
    }
}
