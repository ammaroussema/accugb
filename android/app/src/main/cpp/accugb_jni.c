#include <jni.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include "accugb.h"

static jbyteArray to_jbyte_array(JNIEnv *env, uint8_t *ptr, size_t len) {
    if (ptr == NULL || len == 0) {
        if (ptr != NULL) {
            accugb_buffer_free(ptr, len);
        }
        return (*env)->NewByteArray(env, 0);
    }
    jbyteArray out = (*env)->NewByteArray(env, (jsize)len);
    if (out != NULL) {
        (*env)->SetByteArrayRegion(env, out, 0, (jsize)len, (const jbyte *)ptr);
    }
    accugb_buffer_free(ptr, len);
    return out;
}

JNIEXPORT jlong JNICALL
Java_com_accugb_android_AccuGbCore_nativeNew(
    JNIEnv *env,
    jobject thiz,
    jbyteArray rom_bytes,
    jint hardware_mode,
    jint boot_mode
) {
    (void)thiz;
    if (rom_bytes == NULL) {
        return 0;
    }
    jsize len = (*env)->GetArrayLength(env, rom_bytes);
    if (len <= 0) {
        return 0;
    }
    jbyte *data = (*env)->GetByteArrayElements(env, rom_bytes, NULL);
    if (data == NULL) {
        return 0;
    }
    AccuGbHandle *h = accugb_new(
        (const uint8_t *)data,
        (size_t)len,
        (uint8_t)hardware_mode,
        (uint8_t)boot_mode
    );
    (*env)->ReleaseByteArrayElements(env, rom_bytes, data, JNI_ABORT);
    return (jlong)(uintptr_t)h;
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeFree(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_free((AccuGbHandle *)(uintptr_t)handle);
    }
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeRunFrame(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_run_frame((AccuGbHandle *)(uintptr_t)handle);
    }
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeRedraw(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_redraw((AccuGbHandle *)(uintptr_t)handle);
    }
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeReset(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_reset((AccuGbHandle *)(uintptr_t)handle);
    }
}

JNIEXPORT jint JNICALL
Java_com_accugb_android_AccuGbCore_nativeFrameWidth(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env;
    (void)thiz;
    return handle != 0 ? (jint)accugb_frame_width((const AccuGbHandle *)(uintptr_t)handle) : 0;
}

JNIEXPORT jint JNICALL
Java_com_accugb_android_AccuGbCore_nativeFrameHeight(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env;
    (void)thiz;
    return handle != 0 ? (jint)accugb_frame_height((const AccuGbHandle *)(uintptr_t)handle) : 0;
}

JNIEXPORT jint JNICALL
Java_com_accugb_android_AccuGbCore_nativeCopyFramebuffer(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jobject direct_buf
) {
    (void)thiz;
    if (handle == 0 || direct_buf == NULL) {
        return 0;
    }
    const AccuGbHandle *h = (const AccuGbHandle *)(uintptr_t)handle;
    const uint8_t *src = accugb_frame_buffer_ptr(h);
    size_t len = accugb_frame_buffer_len(h);
    jlong cap = (*env)->GetDirectBufferCapacity(env, direct_buf);
    void *dst = (*env)->GetDirectBufferAddress(env, direct_buf);
    if (src == NULL || dst == NULL || cap <= 0) {
        return 0;
    }
    size_t n = len < (size_t)cap ? len : (size_t)cap;
    memcpy(dst, src, n);
    return (jint)n;
}

JNIEXPORT jint JNICALL
Java_com_accugb_android_AccuGbCore_nativeDrainAudio(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jfloatArray out_arr
) {
    (void)thiz;
    if (handle == 0 || out_arr == NULL) {
        return 0;
    }
    jsize max_samples = (*env)->GetArrayLength(env, out_arr);
    if (max_samples <= 0) {
        return 0;
    }
    jfloat *dst = (*env)->GetFloatArrayElements(env, out_arr, NULL);
    if (dst == NULL) {
        return 0;
    }
    size_t n = accugb_drain_audio((AccuGbHandle *)(uintptr_t)handle, (float *)dst, (size_t)max_samples);
    (*env)->ReleaseFloatArrayElements(env, out_arr, dst, 0);
    return (jint)n;
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeSetSampleRate(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jint sample_rate_hz
) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_set_sample_rate((AccuGbHandle *)(uintptr_t)handle, (uint32_t)sample_rate_hz);
    }
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeSetButton(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jint button,
    jboolean pressed
) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_set_button((AccuGbHandle *)(uintptr_t)handle, (uint8_t)button, pressed != JNI_FALSE);
    }
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeSetHighpassMode(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jint mode
) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_set_highpass_mode((AccuGbHandle *)(uintptr_t)handle, (uint8_t)mode);
    }
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeSetGbPalette(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jint mode
) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_set_gb_palette((AccuGbHandle *)(uintptr_t)handle, (uint8_t)mode);
    }
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeSetGbcColorCorrection(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jint mode
) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_set_gbc_color_correction((AccuGbHandle *)(uintptr_t)handle, (uint8_t)mode);
    }
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeSetFrameBlend(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jint mode
) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_set_frame_blend((AccuGbHandle *)(uintptr_t)handle, (uint8_t)mode);
    }
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeSetSgbBorder(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jboolean enabled
) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_set_sgb_border((AccuGbHandle *)(uintptr_t)handle, enabled != JNI_FALSE);
    }
}

JNIEXPORT jbyteArray JNICALL
Java_com_accugb_android_AccuGbCore_nativeSaveSram(JNIEnv *env, jobject thiz, jlong handle) {
    (void)thiz;
    if (handle == 0) {
        return (*env)->NewByteArray(env, 0);
    }
    size_t len = 0;
    uint8_t *ptr = accugb_save_sram((const AccuGbHandle *)(uintptr_t)handle, &len);
    return to_jbyte_array(env, ptr, len);
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeLoadSram(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jbyteArray data
) {
    (void)thiz;
    if (handle == 0 || data == NULL) {
        return;
    }
    jsize len = (*env)->GetArrayLength(env, data);
    if (len <= 0) {
        return;
    }
    jbyte *ptr = (*env)->GetByteArrayElements(env, data, NULL);
    if (ptr == NULL) {
        return;
    }
    accugb_load_sram((AccuGbHandle *)(uintptr_t)handle, (const uint8_t *)ptr, (size_t)len);
    (*env)->ReleaseByteArrayElements(env, data, ptr, JNI_ABORT);
}

JNIEXPORT jboolean JNICALL
Java_com_accugb_android_AccuGbCore_nativeSramDirty(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env;
    (void)thiz;
    return (handle != 0 && accugb_sram_dirty((const AccuGbHandle *)(uintptr_t)handle)) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeClearSramDirty(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_clear_sram_dirty((AccuGbHandle *)(uintptr_t)handle);
    }
}

JNIEXPORT jbyteArray JNICALL
Java_com_accugb_android_AccuGbCore_nativeSaveState(JNIEnv *env, jobject thiz, jlong handle) {
    (void)thiz;
    if (handle == 0) {
        return (*env)->NewByteArray(env, 0);
    }
    size_t len = 0;
    uint8_t *ptr = accugb_save_state((const AccuGbHandle *)(uintptr_t)handle, &len);
    return to_jbyte_array(env, ptr, len);
}

JNIEXPORT jboolean JNICALL
Java_com_accugb_android_AccuGbCore_nativeLoadState(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jbyteArray data
) {
    (void)thiz;
    if (handle == 0 || data == NULL) {
        return JNI_FALSE;
    }
    jsize len = (*env)->GetArrayLength(env, data);
    if (len <= 0) {
        return JNI_FALSE;
    }
    jbyte *ptr = (*env)->GetByteArrayElements(env, data, NULL);
    if (ptr == NULL) {
        return JNI_FALSE;
    }
    bool ok = accugb_load_state((AccuGbHandle *)(uintptr_t)handle, (const uint8_t *)ptr, (size_t)len);
    (*env)->ReleaseByteArrayElements(env, data, ptr, JNI_ABORT);
    return ok ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jbyteArray JNICALL
Java_com_accugb_android_AccuGbCore_nativeExportBess(JNIEnv *env, jobject thiz, jlong handle) {
    (void)thiz;
    if (handle == 0) {
        return (*env)->NewByteArray(env, 0);
    }
    size_t len = 0;
    uint8_t *ptr = accugb_export_bess((const AccuGbHandle *)(uintptr_t)handle, &len);
    return to_jbyte_array(env, ptr, len);
}

JNIEXPORT jboolean JNICALL
Java_com_accugb_android_AccuGbCore_nativeImportBess(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jbyteArray data
) {
    (void)thiz;
    if (handle == 0 || data == NULL) {
        return JNI_FALSE;
    }
    jsize len = (*env)->GetArrayLength(env, data);
    if (len <= 0) {
        return JNI_FALSE;
    }
    jbyte *ptr = (*env)->GetByteArrayElements(env, data, NULL);
    if (ptr == NULL) {
        return JNI_FALSE;
    }
    bool ok = accugb_import_bess((AccuGbHandle *)(uintptr_t)handle, (const uint8_t *)ptr, (size_t)len);
    (*env)->ReleaseByteArrayElements(env, data, ptr, JNI_ABORT);
    return ok ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jstring JNICALL
Java_com_accugb_android_AccuGbCore_nativeTitle(JNIEnv *env, jobject thiz, jlong handle) {
    (void)thiz;
    if (handle == 0) {
        return (*env)->NewStringUTF(env, "");
    }
    size_t len = 0;
    uint8_t *ptr = accugb_title((const AccuGbHandle *)(uintptr_t)handle, &len);
    if (ptr == NULL || len == 0) {
        if (ptr != NULL) {
            accugb_buffer_free(ptr, len);
        }
        return (*env)->NewStringUTF(env, "");
    }
    char buf[64];
    size_t n = len < sizeof(buf) - 1 ? len : sizeof(buf) - 1;
    memcpy(buf, ptr, n);
    buf[n] = '\0';
    accugb_buffer_free(ptr, len);
    return (*env)->NewStringUTF(env, buf);
}

JNIEXPORT jboolean JNICALL
Java_com_accugb_android_AccuGbCore_nativeRumbleOn(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env;
    (void)thiz;
    return (handle != 0 && accugb_rumble_on((const AccuGbHandle *)(uintptr_t)handle)) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeSetAccelerometer(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jfloat x_g,
    jfloat y_g
) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_set_accelerometer((AccuGbHandle *)(uintptr_t)handle, (float)x_g, (float)y_g);
    }
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeSetCameraFrame(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jbyteArray frame
) {
    (void)thiz;
    if (handle == 0) {
        return;
    }
    if (frame == NULL) {
        accugb_set_camera_frame((AccuGbHandle *)(uintptr_t)handle, NULL, 0);
        return;
    }
    jsize len = (*env)->GetArrayLength(env, frame);
    if (len <= 0) {
        accugb_set_camera_frame((AccuGbHandle *)(uintptr_t)handle, NULL, 0);
        return;
    }
    jbyte *ptr = (*env)->GetByteArrayElements(env, frame, NULL);
    if (ptr == NULL) {
        return;
    }
    accugb_set_camera_frame((AccuGbHandle *)(uintptr_t)handle, (const uint8_t *)ptr, (size_t)len);
    (*env)->ReleaseByteArrayElements(env, frame, ptr, JNI_ABORT);
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeSetWorkboyEnabled(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jboolean enabled
) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_set_workboy_enabled((AccuGbHandle *)(uintptr_t)handle, enabled != JNI_FALSE);
    }
}

JNIEXPORT jboolean JNICALL
Java_com_accugb_android_AccuGbCore_nativeWorkboyEnabled(
    JNIEnv *env,
    jobject thiz,
    jlong handle
) {
    (void)env;
    (void)thiz;
    return (handle != 0 && accugb_workboy_enabled((const AccuGbHandle *)(uintptr_t)handle)) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT void JNICALL
Java_com_accugb_android_AccuGbCore_nativeWorkboySetKey(
    JNIEnv *env,
    jobject thiz,
    jlong handle,
    jint key
) {
    (void)env;
    (void)thiz;
    if (handle != 0) {
        accugb_workboy_set_key((AccuGbHandle *)(uintptr_t)handle, (uint8_t)key);
    }
}

JNIEXPORT jbyteArray JNICALL
Java_com_accugb_android_AccuGbCore_nativeTakePrintJobs(
    JNIEnv *env,
    jobject thiz,
    jlong handle
) {
    (void)thiz;
    if (handle == 0) {
        return (*env)->NewByteArray(env, 0);
    }
    size_t len = 0;
    uint8_t *ptr = accugb_take_print_jobs((AccuGbHandle *)(uintptr_t)handle, &len);
    return to_jbyte_array(env, ptr, len);
}
