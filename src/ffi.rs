use std::ptr;
use std::slice;

use crate::frontend::FrontendCore;

pub struct AccuGbHandle {
    inner: FrontendCore,
}

fn into_raw_buf(mut data: Vec<u8>, out_len: *mut usize) -> *mut u8 {
    if data.is_empty() {
        if !out_len.is_null() {
            unsafe { *out_len = 0 };
        }
        return ptr::null_mut();
    }
    data.shrink_to_fit();
    let len = data.len();
    let p = data.as_mut_ptr();
    std::mem::forget(data);
    if !out_len.is_null() {
        unsafe { *out_len = len };
    }
    p
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_buffer_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        unsafe {
            let _ = Vec::from_raw_parts(ptr, len, len);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_new(
    rom_ptr: *const u8,
    rom_len: usize,
    hardware_mode: u8,
    boot_mode: u8,
) -> *mut AccuGbHandle {
    if rom_ptr.is_null() || rom_len == 0 {
        return ptr::null_mut();
    }
    let rom = unsafe { slice::from_raw_parts(rom_ptr, rom_len) };
    match FrontendCore::new(rom, hardware_mode, boot_mode) {
        Ok(inner) => Box::into_raw(Box::new(AccuGbHandle { inner })),
        Err(_) => ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_free(handle: *mut AccuGbHandle) {
    if !handle.is_null() {
        unsafe {
            let _ = Box::from_raw(handle);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_run_frame(handle: *mut AccuGbHandle) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.run_frame();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_redraw(handle: *mut AccuGbHandle) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.redraw();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_reset(handle: *mut AccuGbHandle) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.reset();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_frame_buffer_ptr(handle: *const AccuGbHandle) -> *const u8 {
    match unsafe { handle.as_ref() } {
        Some(h) => h.inner.frame_buffer_ptr(),
        None => ptr::null(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_frame_buffer_len(handle: *const AccuGbHandle) -> usize {
    match unsafe { handle.as_ref() } {
        Some(h) => h.inner.frame_buffer_len(),
        None => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_frame_width(handle: *const AccuGbHandle) -> u32 {
    match unsafe { handle.as_ref() } {
        Some(h) => h.inner.frame_width(),
        None => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_frame_height(handle: *const AccuGbHandle) -> u32 {
    match unsafe { handle.as_ref() } {
        Some(h) => h.inner.frame_height(),
        None => 0,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_drain_audio(
    handle: *mut AccuGbHandle,
    out_ptr: *mut f32,
    max_samples: usize,
) -> usize {
    let Some(h) = (unsafe { handle.as_mut() }) else {
        return 0;
    };
    let samples = h.inner.take_audio_samples();
    if out_ptr.is_null() || max_samples == 0 || samples.is_empty() {
        return 0;
    }
    let count = samples.len().min(max_samples);
    unsafe {
        ptr::copy_nonoverlapping(samples.as_ptr(), out_ptr, count);
    }
    count
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_set_sample_rate(handle: *mut AccuGbHandle, sample_rate_hz: u32) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.set_sample_rate(sample_rate_hz);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_set_button(handle: *mut AccuGbHandle, button: u8, pressed: bool) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.set_button(button, pressed);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_set_highpass_mode(handle: *mut AccuGbHandle, mode: u8) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.set_highpass_mode(mode);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_set_gb_palette(handle: *mut AccuGbHandle, mode: u8) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.set_gb_palette(mode);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_set_gbc_color_correction(handle: *mut AccuGbHandle, mode: u8) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.set_gbc_color_correction(mode);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_set_frame_blend(handle: *mut AccuGbHandle, mode: u8) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.set_frame_blend(mode);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_set_sgb_border(handle: *mut AccuGbHandle, enabled: bool) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.set_sgb_border(enabled);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_save_sram(
    handle: *const AccuGbHandle,
    out_len: *mut usize,
) -> *mut u8 {
    match unsafe { handle.as_ref() } {
        Some(h) => into_raw_buf(h.inner.save_sram(), out_len),
        None => into_raw_buf(Vec::new(), out_len),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_load_sram(
    handle: *mut AccuGbHandle,
    data_ptr: *const u8,
    data_len: usize,
) {
    if let Some(h) = unsafe { handle.as_mut() } {
        if !data_ptr.is_null() && data_len > 0 {
            let data = unsafe { slice::from_raw_parts(data_ptr, data_len) };
            h.inner.load_sram(data);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_sram_dirty(handle: *const AccuGbHandle) -> bool {
    match unsafe { handle.as_ref() } {
        Some(h) => h.inner.sram_dirty(),
        None => false,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_clear_sram_dirty(handle: *mut AccuGbHandle) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.clear_sram_dirty();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_save_state(
    handle: *const AccuGbHandle,
    out_len: *mut usize,
) -> *mut u8 {
    match unsafe { handle.as_ref() } {
        Some(h) => into_raw_buf(h.inner.save_state(), out_len),
        None => into_raw_buf(Vec::new(), out_len),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_load_state(
    handle: *mut AccuGbHandle,
    data_ptr: *const u8,
    data_len: usize,
) -> bool {
    let Some(h) = (unsafe { handle.as_mut() }) else {
        return false;
    };
    if data_ptr.is_null() || data_len == 0 {
        return false;
    }
    let data = unsafe { slice::from_raw_parts(data_ptr, data_len) };
    h.inner.load_state(data)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_export_bess(
    handle: *const AccuGbHandle,
    out_len: *mut usize,
) -> *mut u8 {
    match unsafe { handle.as_ref() } {
        Some(h) => into_raw_buf(h.inner.export_bess(), out_len),
        None => into_raw_buf(Vec::new(), out_len),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_import_bess(
    handle: *mut AccuGbHandle,
    data_ptr: *const u8,
    data_len: usize,
) -> bool {
    let Some(h) = (unsafe { handle.as_mut() }) else {
        return false;
    };
    if data_ptr.is_null() || data_len == 0 {
        return false;
    }
    let data = unsafe { slice::from_raw_parts(data_ptr, data_len) };
    h.inner.import_bess(data)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_title(
    handle: *const AccuGbHandle,
    out_len: *mut usize,
) -> *mut u8 {
    match unsafe { handle.as_ref() } {
        Some(h) => into_raw_buf(h.inner.title().into_bytes(), out_len),
        None => into_raw_buf(Vec::new(), out_len),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_is_cgb(handle: *const AccuGbHandle) -> bool {
    match unsafe { handle.as_ref() } {
        Some(h) => h.inner.is_cgb(),
        None => false,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_is_sgb(handle: *const AccuGbHandle) -> bool {
    match unsafe { handle.as_ref() } {
        Some(h) => h.inner.is_sgb(),
        None => false,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_is_pocket_camera(handle: *const AccuGbHandle) -> bool {
    match unsafe { handle.as_ref() } {
        Some(h) => h.inner.is_pocket_camera(),
        None => false,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_rumble_on(handle: *const AccuGbHandle) -> bool {
    match unsafe { handle.as_ref() } {
        Some(h) => h.inner.rumble_on(),
        None => false,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_set_camera_frame(
    handle: *mut AccuGbHandle,
    frame_ptr: *const u8,
    frame_len: usize,
) {
    if let Some(h) = unsafe { handle.as_mut() } {
        if frame_ptr.is_null() || frame_len == 0 {
            h.inner.set_camera_frame(Vec::new());
        } else {
            let data = unsafe { slice::from_raw_parts(frame_ptr, frame_len) };
            h.inner.set_camera_frame(data.to_vec());
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_set_accelerometer(
    handle: *mut AccuGbHandle,
    x_g: f32,
    y_g: f32,
) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.set_accelerometer(x_g, y_g);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_set_light_level(handle: *mut AccuGbHandle, level: u8) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.set_light_level(level);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_set_workboy_enabled(handle: *mut AccuGbHandle, enabled: bool) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.set_workboy_enabled(enabled);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_workboy_enabled(handle: *const AccuGbHandle) -> bool {
    match unsafe { handle.as_ref() } {
        Some(h) => h.inner.workboy_enabled(),
        None => false,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_workboy_set_key(handle: *mut AccuGbHandle, key: u8) {
    if let Some(h) = unsafe { handle.as_mut() } {
        h.inner.workboy_set_key(key);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn accugb_take_print_jobs(
    handle: *mut AccuGbHandle,
    out_len: *mut usize,
) -> *mut u8 {
    match unsafe { handle.as_mut() } {
        Some(h) => into_raw_buf(h.inner.take_print_jobs(), out_len),
        None => into_raw_buf(Vec::new(), out_len),
    }
}
