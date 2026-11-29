package pesto.input

import kotlin.math.PI
import kotlin.test.Test
import kotlin.test.assertEquals

class ViewControllerTest {
    private fun deg(d: Float) = (d * PI / 180.0).toFloat()

    @Test
    fun rotationSnapsToZeroWithinThreshold() {
        val v = ViewController(snapAngleDeg = 5f)
        v.fit(1000f, 1000f, 800f, 800f)
        v.navigate(GestureAction.Navigate(0f, 0f, 1f, deg(4f), 400f, 400f))
        assertEquals(0f, v.view.rotation, 1e-6f)
        v.navigate(GestureAction.Navigate(0f, 0f, 1f, deg(4f), 400f, 400f))
        assertEquals(deg(8f), v.view.rotation, 1e-4f)
    }

    @Test
    fun snapIsReleasedOnlyPastThreshold() {
        val v = ViewController(snapAngleDeg = 5f)
        v.fit(1000f, 1000f, 800f, 800f)
        v.navigate(GestureAction.Navigate(0f, 0f, 1f, deg(-3f), 400f, 400f))
        assertEquals(0f, v.view.rotation, 1e-6f)
        v.navigate(GestureAction.Navigate(0f, 0f, 1f, deg(-3f), 400f, 400f))
        assertEquals(deg(-6f), v.view.rotation, 1e-4f)
    }

    @Test
    fun zoomKeepsPivotOverSameCanvasPoint() {
        val v = ViewController(snapAngleDeg = 5f)
        v.fit(1000f, 1000f, 800f, 800f)
        val before = v.view.screenToCanvas(300f, 200f)
        v.navigate(GestureAction.Navigate(0f, 0f, 2.5f, 0f, 300f, 200f))
        val after = v.view.screenToCanvas(300f, 200f)
        assertEquals(before.first, after.first, 1e-2f)
        assertEquals(before.second, after.second, 1e-2f)
    }

    @Test
    fun zoomIsClampedTo1And6400Percent() {
        val v = ViewController(snapAngleDeg = 5f)
        v.fit(1000f, 1000f, 800f, 800f)
        v.navigate(GestureAction.Navigate(0f, 0f, 1e6f, 0f, 0f, 0f))
        assertEquals(64f, v.view.zoom, 1e-3f)
        v.navigate(GestureAction.Navigate(0f, 0f, 1e-9f, 0f, 0f, 0f))
        assertEquals(0.01f, v.view.zoom, 1e-6f)
    }

    @Test
    fun screenToCanvasRoundTrips() {
        val v = ViewController(snapAngleDeg = 0f)
        v.fit(1000f, 600f, 800f, 800f)
        v.navigate(GestureAction.Navigate(30f, -20f, 1.7f, 0.6f, 200f, 300f))
        v.flipHorizontal(400f, 400f)
        val (cx, cy) = v.view.screenToCanvas(123f, 456f)
        val (sx, sy) = v.view.canvasToScreen(cx, cy)
        assertEquals(123f, sx, 1e-2f)
        assertEquals(456f, sy, 1e-2f)
    }

    @Test
    fun snappingBackToUprightCallsOnSnapOnce() {
        var snaps = 0
        val v = ViewController(snapAngleDeg = 5f).apply { onSnap = { snaps++ } }
        v.navigate(GestureAction.Navigate(0f, 0f, 1f, deg(20f), 0f, 0f))
        assertEquals(0, snaps)
        v.navigate(GestureAction.Navigate(0f, 0f, 1f, deg(-17f), 0f, 0f))
        assertEquals(1, snaps)
        v.navigate(GestureAction.Navigate(0f, 0f, 1f, deg(-1f), 0f, 0f))
        assertEquals(1, snaps, "staying snapped does not tick again")
    }
}
