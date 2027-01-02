use wasm_bindgen::prelude::*;

use crate::frontend::FrontendCore;

#[wasm_bindgen]
pub struct Emulator {
    inner: FrontendCore,
}

#[wasm_bindgen]
impl Emulator {
    #[wasm_bindgen(constructor)]
    pub fn new(rom_bytes: &[u8], hardware_mode: u8, boot_mode: u8) -> Result<Emulator, JsValue> {
        FrontendCore::new(rom_bytes, hardware_mode, boot_mode)
            .map(|inner| Emulator { inner })
            .map_err(|e| JsValue::from_str(&e))
    }

    pub fn run_frame(&mut self) {
        self.inner.run_frame();
    }

    pub fn redraw(&mut self) {
        self.inner.redraw();
    }

    pub fn frame_buffer_ptr(&self) -> *const u8 {
        self.inner.frame_buffer_ptr()
    }

    pub fn frame_buffer_len(&self) -> usize {
        self.inner.frame_buffer_len()
    }

    pub fn frame_width(&self) -> u32 {
        self.inner.frame_width()
    }

    pub fn frame_height(&self) -> u32 {
        self.inner.frame_height()
    }

    pub fn take_audio_samples(&mut self) -> Vec<f32> {
        self.inner.take_audio_samples()
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: u32) {
        self.inner.set_sample_rate(sample_rate_hz);
    }

    pub fn set_button(&mut self, button: u8, pressed: bool) {
        self.inner.set_button(button, pressed);
    }

    pub fn set_highpass_mode(&mut self, mode: u8) {
        self.inner.set_highpass_mode(mode);
    }

    pub fn set_gb_palette(&mut self, mode: u8) {
        self.inner.set_gb_palette(mode);
    }

    pub fn set_gbc_color_correction(&mut self, mode: u8) {
        self.inner.set_gbc_color_correction(mode);
    }

    pub fn set_frame_blend(&mut self, mode: u8) {
        self.inner.set_frame_blend(mode);
    }

    pub fn set_sgb_border(&mut self, enabled: bool) {
        self.inner.set_sgb_border(enabled);
    }

    pub fn save_sram(&self) -> Vec<u8> {
        self.inner.save_sram()
    }

    pub fn load_sram(&mut self, data: &[u8]) {
        self.inner.load_sram(data);
    }

    pub fn sram_dirty(&self) -> bool {
        self.inner.sram_dirty()
    }

    pub fn clear_sram_dirty(&mut self) {
        self.inner.clear_sram_dirty();
    }

    pub fn save_state(&self) -> Vec<u8> {
        self.inner.save_state()
    }

    pub fn load_state(&mut self, data: &[u8]) -> bool {
        self.inner.load_state(data)
    }

    pub fn export_bess(&self) -> Vec<u8> {
        self.inner.export_bess()
    }

    pub fn import_bess(&mut self, data: &[u8]) -> bool {
        self.inner.import_bess(data)
    }

    pub fn reset(&mut self) {
        self.inner.reset();
    }

    pub fn title(&self) -> String {
        self.inner.title()
    }

    pub fn is_cgb(&self) -> bool {
        self.inner.is_cgb()
    }

    pub fn is_sgb(&self) -> bool {
        self.inner.is_sgb()
    }

    pub fn is_pocket_camera(&self) -> bool {
        self.inner.is_pocket_camera()
    }

    pub fn set_camera_frame(&mut self, frame: Vec<u8>) {
        self.inner.set_camera_frame(frame);
    }

    pub fn rumble_on(&self) -> bool {
        self.inner.rumble_on()
    }

    pub fn set_workboy_enabled(&mut self, enabled: bool) {
        self.inner.set_workboy_enabled(enabled);
    }

    pub fn workboy_enabled(&self) -> bool {
        self.inner.workboy_enabled()
    }

    pub fn workboy_set_key(&mut self, key: u8) {
        self.inner.workboy_set_key(key);
    }

    pub fn take_print_jobs(&mut self) -> Vec<u8> {
        self.inner.take_print_jobs()
    }
}
