package pesto.ui

import androidx.compose.ui.graphics.ImageBitmap

/** Decodes PNG/JPEG bytes for display (platform image decoders). */
expect fun decodeImage(bytes: ByteArray): ImageBitmap?
