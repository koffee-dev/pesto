package pesto

import pesto.engine.PestoNative
import kotlin.test.Test
import kotlin.test.assertTrue

class NativeLoadTest {
    @Test
    fun nativeLibraryLoadsAndReportsVersion() {
        assertTrue(PestoNative.version().startsWith("0."))
    }
}
