package com.accugb.android

import java.nio.ByteBuffer

class AccuGbCore private constructor(private var handle: Long) {
    companion object {
        init {
            System.loadLibrary("accugb_jni")
        }

        fun create(romBytes: ByteArray, hardwareMode: Int = 0, bootMode: Int = 1): AccuGbCore? {
            val probe = AccuGbCore(0)
            val h = probe.nativeNew(romBytes, hardwareMode, bootMode)
            return if (h != 0L) AccuGbCore(h) else null
        }
    }

    fun close() {
        if (handle != 0L) {
            nativeFree(handle)
            handle = 0L
        }
    }

    fun isOpen(): Boolean = handle != 0L

    fun runFrame() {
        if (handle != 0L) nativeRunFrame(handle)
    }

    fun redraw() {
        if (handle != 0L) nativeRedraw(handle)
    }

    fun reset() {
        if (handle != 0L) nativeReset(handle)
    }

    fun frameWidth(): Int = if (handle != 0L) nativeFrameWidth(handle) else 0
    fun frameHeight(): Int = if (handle != 0L) nativeFrameHeight(handle) else 0

    fun copyFramebuffer(target: ByteBuffer): Int =
        if (handle != 0L) nativeCopyFramebuffer(handle, target) else 0

    fun drainAudio(out: FloatArray): Int =
        if (handle != 0L) nativeDrainAudio(handle, out) else 0

    fun setSampleRate(hz: Int) {
        if (handle != 0L) nativeSetSampleRate(handle, hz)
    }

    fun setButton(button: Int, pressed: Boolean) {
        if (handle != 0L) nativeSetButton(handle, button, pressed)
    }

    fun setHighpassMode(mode: Int) {
        if (handle != 0L) nativeSetHighpassMode(handle, mode)
    }

    fun setGbPalette(mode: Int) {
        if (handle != 0L) nativeSetGbPalette(handle, mode)
    }

    fun setGbcColorCorrection(mode: Int) {
        if (handle != 0L) nativeSetGbcColorCorrection(handle, mode)
    }

    fun setFrameBlend(mode: Int) {
        if (handle != 0L) nativeSetFrameBlend(handle, mode)
    }

    fun setSgbBorder(enabled: Boolean) {
        if (handle != 0L) nativeSetSgbBorder(handle, enabled)
    }

    fun saveSram(): ByteArray = if (handle != 0L) nativeSaveSram(handle) else ByteArray(0)
    fun loadSram(data: ByteArray) {
        if (handle != 0L && data.isNotEmpty()) nativeLoadSram(handle, data)
    }

    fun sramDirty(): Boolean = handle != 0L && nativeSramDirty(handle)
    fun clearSramDirty() {
        if (handle != 0L) nativeClearSramDirty(handle)
    }

    fun saveState(): ByteArray = if (handle != 0L) nativeSaveState(handle) else ByteArray(0)
    fun loadState(data: ByteArray): Boolean =
        handle != 0L && data.isNotEmpty() && nativeLoadState(handle, data)

    fun exportBess(): ByteArray = if (handle != 0L) nativeExportBess(handle) else ByteArray(0)
    fun importBess(data: ByteArray): Boolean =
        handle != 0L && data.isNotEmpty() && nativeImportBess(handle, data)

    fun title(): String = if (handle != 0L) nativeTitle(handle) else ""
    fun rumbleOn(): Boolean = handle != 0L && nativeRumbleOn(handle)
    fun setAccelerometer(xG: Float, yG: Float) {
        if (handle != 0L) nativeSetAccelerometer(handle, xG, yG)
    }

    fun setCameraFrame(frame: ByteArray) {
        if (handle != 0L) nativeSetCameraFrame(handle, frame)
    }

    fun setWorkboyEnabled(enabled: Boolean) {
        if (handle != 0L) nativeSetWorkboyEnabled(handle, enabled)
    }

    fun workboyEnabled(): Boolean = handle != 0L && nativeWorkboyEnabled(handle)

    fun workboySetKey(key: Int) {
        if (handle != 0L) nativeWorkboySetKey(handle, key)
    }

    fun takePrintJobs(): ByteArray =
        if (handle != 0L) nativeTakePrintJobs(handle) else ByteArray(0)

    private external fun nativeNew(romBytes: ByteArray, hardwareMode: Int, bootMode: Int): Long
    private external fun nativeFree(handle: Long)
    private external fun nativeRunFrame(handle: Long)
    private external fun nativeRedraw(handle: Long)
    private external fun nativeReset(handle: Long)
    private external fun nativeFrameWidth(handle: Long): Int
    private external fun nativeFrameHeight(handle: Long): Int
    private external fun nativeCopyFramebuffer(handle: Long, target: ByteBuffer): Int
    private external fun nativeDrainAudio(handle: Long, out: FloatArray): Int
    private external fun nativeSetSampleRate(handle: Long, sampleRateHz: Int)
    private external fun nativeSetButton(handle: Long, button: Int, pressed: Boolean)
    private external fun nativeSetHighpassMode(handle: Long, mode: Int)
    private external fun nativeSetGbPalette(handle: Long, mode: Int)
    private external fun nativeSetGbcColorCorrection(handle: Long, mode: Int)
    private external fun nativeSetFrameBlend(handle: Long, mode: Int)
    private external fun nativeSetSgbBorder(handle: Long, enabled: Boolean)
    private external fun nativeSaveSram(handle: Long): ByteArray
    private external fun nativeLoadSram(handle: Long, data: ByteArray)
    private external fun nativeSramDirty(handle: Long): Boolean
    private external fun nativeClearSramDirty(handle: Long)
    private external fun nativeSaveState(handle: Long): ByteArray
    private external fun nativeLoadState(handle: Long, data: ByteArray): Boolean
    private external fun nativeExportBess(handle: Long): ByteArray
    private external fun nativeImportBess(handle: Long, data: ByteArray): Boolean
    private external fun nativeTitle(handle: Long): String
    private external fun nativeRumbleOn(handle: Long): Boolean
    private external fun nativeSetAccelerometer(handle: Long, xG: Float, yG: Float)
    private external fun nativeSetCameraFrame(handle: Long, frame: ByteArray)
    private external fun nativeSetWorkboyEnabled(handle: Long, enabled: Boolean)
    private external fun nativeWorkboyEnabled(handle: Long): Boolean
    private external fun nativeWorkboySetKey(handle: Long, key: Int)
    private external fun nativeTakePrintJobs(handle: Long): ByteArray
}
