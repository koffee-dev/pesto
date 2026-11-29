package pesto.debug

import java.nio.file.Files
import java.util.zip.ZipFile
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class ReportExporterTest {
    @Test
    fun zipContainsDeviceStatsAndRecordings() {
        val dir = Files.createTempDirectory("pesto-report").toFile()
        val rec = dir.resolve("session-1.pinput").apply { writeText("{\"version\":1,\"canvas\":[10,10]}\n") }
        val stats = FrameStatsWindow(windowMs = 2000).apply { add(0, 12f, 3f); add(10, 30f, 5f) }
        val zip = ReportExporter.export(dir.resolve("out"), mapOf("model" to "MovinkPad 11", "android" to "14"), stats, listOf(rec), timestamp = "20261129-0900")
        assertEquals("pesto-report-20261129-0900.zip", zip.name)
        ZipFile(zip).use { z ->
            val names = z.entries().toList().map { it.name }.toSet()
            assertEquals(setOf("device.json", "stats.json", "recordings/session-1.pinput"), names)
            val device = z.getInputStream(z.getEntry("device.json")).readBytes().decodeToString()
            assertTrue(device.contains("MovinkPad 11"), device)
            val s = z.getInputStream(z.getEntry("stats.json")).readBytes().decodeToString()
            assertTrue(s.contains("\"latency_p95_ms\"") && s.contains("\"latency_histogram_5ms\""), s)
        }
        dir.deleteRecursively()
    }
}
