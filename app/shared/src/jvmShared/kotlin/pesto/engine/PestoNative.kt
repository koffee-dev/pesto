package pesto.engine

/** JNI entry points into the Rust engine (`pesto-ffi`). Same library on Android and desktop. */
object PestoNative {
    init {
        System.loadLibrary("pesto_ffi")
    }

    external fun version(): String
}
