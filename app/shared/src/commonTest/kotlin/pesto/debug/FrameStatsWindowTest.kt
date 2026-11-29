package pesto.debug

import kotlin.test.Test
import kotlin.test.assertEquals

class FrameStatsWindowTest {
    @Test
    fun percentilesOverWindow() {
        val w = FrameStatsWindow(windowMs = 2000)
        for (i in 1..100) w.add(nowMs = i * 10L, inputToPresentMs = i.toFloat(), frameMs = 2f)
        val s = w.summary(nowMs = 1000)
        assertEquals(50f, s.latencyP50, 1f)
        assertEquals(95f, s.latencyP95, 1f)
        assertEquals(2f, s.frameP50, 1e-3f)
        assertEquals(100, s.count)
    }

    @Test
    fun oldSamplesAgeOut() {
        val w = FrameStatsWindow(windowMs = 2000)
        w.add(nowMs = 0, inputToPresentMs = 500f, frameMs = 50f)
        w.add(nowMs = 2500, inputToPresentMs = 20f, frameMs = 4f)
        val s = w.summary(nowMs = 2600)
        assertEquals(1, s.count)
        assertEquals(20f, s.latencyP95, 1e-3f)
    }

    @Test
    fun histogramKeepsEverySampleForTheReport() {
        val w = FrameStatsWindow(windowMs = 10)
        listOf(3f, 7f, 12f, 40f).forEachIndexed { i, v -> w.add(i * 100L, v, 1f) }
        assertEquals(listOf(2, 1, 0, 0, 1), w.latencyHistogram(bucketMs = 10f, buckets = 5))
    }
}
