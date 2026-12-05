package com.lumevo.labelstudio.core

/**
 * The Rust label engine (mobile/core), shared with the desktop app: template library,
 * BarTender/Weida import, rendering and printer languages. Structured values are JSON;
 * failures throw [IllegalStateException] with a readable message. Calls are not
 * thread-safe: use [Engine], which runs them on one background thread.
 */
object Core {
    init {
        System.loadLibrary("labelcore")
    }

    /** Returns null when started, or an error message. */
    @JvmStatic external fun start(files: String, cache: String, fonts: String): String?

    @JvmStatic external fun list(query: String): String
    @JvmStatic external fun importFile(path: String): String
    @JvmStatic external fun rename(id: String, name: String, tag: String): Boolean
    @JvmStatic external fun duplicateTemplate(id: String): String
    @JvmStatic external fun deleteTemplate(id: String): Boolean

    @JvmStatic external fun open(id: String): String
    @JvmStatic external fun create(width: Float, height: Float, name: String): String
    @JvmStatic external fun info(): String
    /** Width and height (big-endian ints) followed by RGBA pixels. */
    @JvmStatic external fun render(page: Int, dpi: Float): ByteArray
    @JvmStatic external fun update(index: Int, patch: String): Boolean
    @JvmStatic external fun updateLabel(patch: String): Boolean
    @JvmStatic external fun add(kind: String): Int
    @JvmStatic external fun addImage(path: String, name: String): Int
    @JvmStatic external fun remove(index: Int): Boolean
    @JvmStatic external fun duplicate(index: Int): Int
    @JvmStatic external fun arrange(index: Int, front: Boolean): Int
    @JvmStatic external fun undo(): Boolean
    @JvmStatic external fun redo(): Boolean
    @JvmStatic external fun save(): String
    @JvmStatic external fun importData(path: String): Int
    @JvmStatic external fun clearData(): Boolean
    @JvmStatic external fun encode(options: String): ByteArray
    @JvmStatic external fun barcodeFormats(): String
    @JvmStatic external fun fonts(): String

    /** Newer engine features by name: JSON arguments in, JSON out (see mobile/core/src/api.rs). */
    @JvmStatic external fun call(method: String, args: String): String

    /** Account and sync (mobile/core/src/cloud.rs). Has its own lock; call off the engine thread. */
    @JvmStatic external fun cloud(method: String, args: String): String
}
