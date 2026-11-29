package pesto.docs

import pesto.ui.DocumentEntry
import java.io.File
import java.util.zip.ZipFile

/** `.pesto` documents in one folder, newest first. */
class DocumentStore(val dir: File) {
    init {
        dir.mkdirs()
    }

    fun list(): List<DocumentEntry> =
        dir.listFiles { f -> f.extension == "pesto" }.orEmpty()
            .sortedByDescending { it.lastModified() }
            .map { DocumentEntry(it.path, it.nameWithoutExtension, thumbnail(it)) }

    private fun thumbnail(f: File): ByteArray? = runCatching {
        ZipFile(f).use { z -> z.getEntry("thumbnail.png")?.let { e -> z.getInputStream(e).use { it.readBytes() } } }
    }.getOrNull()

    /** A free "Untitled-N.pesto" path. */
    fun newPath(): String {
        var n = 1
        while (File(dir, "Untitled-$n.pesto").exists()) n++
        return File(dir, "Untitled-$n.pesto").path
    }

    /** Deletes the document and its crash journal. */
    fun delete(path: String) {
        File(path).delete()
        File(path.removeSuffix(".pesto") + ".journal").delete()
    }
}
