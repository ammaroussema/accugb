use std::io::{Cursor, Read};

use crate::apu::HighPassMode;
use crate::bess;
use crate::bootroms::{
    AGB0_BOOT_ROM, AGB_BOOT_ROM, CGB0_BOOT_ROM, CGBE_BOOT_ROM, CGB_BOOT_ROM, DMG0_BOOT_ROM,
    DMG_BOOT_ROM, MGB_BOOT_ROM, SGB2_BOOT_ROM, SGB_BOOT_ROM,
};
use crate::bus::MemoryBus;
use crate::cartridge::Cartridge;
use crate::cpu::Cpu;
use crate::joypad::JoypadButton;
use crate::ppu::{SCREEN_HEIGHT, SCREEN_WIDTH};
use crate::video::{self, FrameBlend, GbColors, GbcLcdColors};

pub const SGB_WIDTH: usize = 256;
pub const SGB_HEIGHT: usize = 224;
const MAX_FRAME_M_CYCLES: u64 = 300_000;

pub fn extract_rom(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() >= 4 && &bytes[0..4] == b"PK\x03\x04" {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| format!("invalid zip: {e}"))?;
        for i in 0..archive.len() {
            let mut file = archive
                .by_index(i)
                .map_err(|e| format!("zip read error: {e}"))?;
            if file.is_dir() {
                continue;
            }
            let lower = file.name().to_ascii_lowercase();
            if lower.ends_with(".gb")
                || lower.ends_with(".gbc")
                || lower.ends_with(".bin")
                || lower.ends_with(".gbs")
            {
                let mut out = Vec::with_capacity(file.size() as usize);
                file.read_to_end(&mut out)
                    .map_err(|e| format!("zip extract error: {e}"))?;
                return Ok(out);
            }
        }
        return Err("no ROM found in zip archive".to_string());
    }
    Ok(bytes.to_vec())
}

fn build_core(rom: Vec<u8>, hardware_mode: u8, boot_mode: u8) -> (Cpu, MemoryBus) {
    let cartridge = Cartridge::from_rom(rom);
    let cgb_cap = (cartridge.cgb_flag() & 0x80) != 0;

    let (console_cgb, cgb0, dmg0, agb, agb0, mgb, sgb, sgb2, cgbe) = match hardware_mode {
        1 => (false, false, false, false, false, false, false, false, false),
        2 => (false, false, true, false, false, false, false, false, false),
        3 => (false, false, false, false, false, true, false, false, false),
        4 => (false, false, false, false, false, false, true, false, false),
        5 => (false, false, false, false, false, false, false, true, false),
        6 => (true, false, false, false, false, false, false, false, false),
        7 => (true, true, false, false, false, false, false, false, false),
        8 => (true, false, false, false, false, false, false, false, true),
        9 => (true, false, false, true, false, false, false, false, false),
        10 => (true, false, false, true, true, false, false, false, false),
        _ => (cgb_cap, false, false, false, false, false, false, false, false),
    };

    let use_boot_rom = boot_mode == 1;
    let boot_rom = if use_boot_rom {
        let slice: &[u8] = if agb0 {
            &AGB0_BOOT_ROM
        } else if agb {
            &AGB_BOOT_ROM
        } else if cgbe {
            &CGBE_BOOT_ROM
        } else if cgb0 {
            &CGB0_BOOT_ROM
        } else if console_cgb {
            &CGB_BOOT_ROM
        } else if sgb2 {
            &SGB2_BOOT_ROM
        } else if sgb {
            &SGB_BOOT_ROM
        } else if mgb {
            &MGB_BOOT_ROM
        } else if dmg0 {
            &DMG0_BOOT_ROM
        } else {
            &DMG_BOOT_ROM
        };
        Some(slice.to_vec())
    } else {
        None
    };

    let compat = !use_boot_rom && console_cgb && !cgb_cap;
    let compat_b = cartridge.compat_boot_b();

    let cpu = if use_boot_rom {
        Cpu::new()
    } else if agb && compat {
        Cpu::new_agb_compat_post_boot(compat_b)
    } else if agb {
        Cpu::new_agb_post_boot()
    } else if console_cgb && compat {
        Cpu::new_cgb_compat_post_boot(compat_b)
    } else if console_cgb {
        Cpu::new_cgb_post_boot()
    } else if sgb || sgb2 {
        Cpu::new_sgb_post_boot(sgb2)
    } else if mgb {
        Cpu::new_mgb_post_boot()
    } else if dmg0 {
        Cpu::new_dmg0_post_boot()
    } else {
        Cpu::new_dmg_post_boot()
    };

    let mut bus = MemoryBus::new_with_model_and_boot_joypad(
        cartridge,
        boot_rom,
        console_cgb,
        None,
        cgb0,
        dmg0,
        agb,
        sgb,
        sgb2,
        true,
    );

    if agb0 {
        bus.set_cgb_revision(6);
    } else if agb {
        bus.set_cgb_revision(5);
    } else if cgbe {
        bus.set_cgb_revision(4);
    } else if cgb0 {
        bus.set_cgb_revision(0);
    }

    (cpu, bus)
}

fn map_button(button: u8) -> Option<JoypadButton> {
    match button {
        0 => Some(JoypadButton::Right),
        1 => Some(JoypadButton::Left),
        2 => Some(JoypadButton::Up),
        3 => Some(JoypadButton::Down),
        4 => Some(JoypadButton::A),
        5 => Some(JoypadButton::B),
        6 => Some(JoypadButton::Select),
        7 => Some(JoypadButton::Start),
        _ => None,
    }
}

fn map_gb_colors(mode: u8) -> GbColors {
    match mode {
        0 => GbColors::Dmg,
        1 => GbColors::Mgb,
        2 => GbColors::Bgb,
        3 => GbColors::Bgb03,
        4 => GbColors::Monochrome,
        5 => GbColors::NoGmb,
        6 => GbColors::GbLight,
        7 => GbColors::GbKiosk,
        8 => GbColors::KiGb,
        9 => GbColors::Yellow,
        10 => GbColors::Red,
        11 => GbColors::Blue,
        12 => GbColors::GreysContrast,
        _ => GbColors::Dmg,
    }
}

fn map_gbc_colors(mode: u8) -> GbcLcdColors {
    match mode {
        0 => GbcLcdColors::Uncorrected,
        1 => GbcLcdColors::Bgb15,
        2 => GbcLcdColors::Bgb16,
        3 => GbcLcdColors::Gbc,
        _ => GbcLcdColors::Gbc,
    }
}

fn map_frame_blend(mode: u8) -> FrameBlend {
    match mode {
        0 => FrameBlend::Off,
        1 => FrameBlend::Simple,
        2 => FrameBlend::Dmg,
        3 => FrameBlend::Gbc,
        4 => FrameBlend::AutoLcd,
        5 => FrameBlend::Mgb,
        6 => FrameBlend::DmgPanel,
        7 => FrameBlend::Ghosting,
        _ => FrameBlend::Off,
    }
}

fn build_gamma_lut(mode: GbcLcdColors) -> [[u8; 32]; 3] {
    let mut lut = [[0u8; 32]; 3];
    for v in 0..32u16 {
        let raw = video::expand5(v);
        match mode {
            GbcLcdColors::Uncorrected | GbcLcdColors::CustomLut => {
                lut[0][v as usize] = raw;
                lut[1][v as usize] = raw;
                lut[2][v as usize] = raw;
            }
            GbcLcdColors::Bgb15 => {
                let c = ((raw as f32 / 255.0).powf(1.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                lut[0][v as usize] = c;
                lut[1][v as usize] = c;
                lut[2][v as usize] = c;
            }
            GbcLcdColors::Bgb16 => {
                let rg = ((raw as f32 / 255.0).powf(1.6) * 255.0).round().clamp(0.0, 255.0) as u8;
                let b = (((raw as f32 / 255.0) * 0.92).powf(1.6) * 255.0).round().clamp(0.0, 255.0) as u8;
                lut[0][v as usize] = rg;
                lut[1][v as usize] = rg;
                lut[2][v as usize] = b;
            }
            GbcLcdColors::Gbc => {
                let c = ((raw as f32 / 255.0).powf(1.8) * 255.0).round().clamp(0.0, 255.0) as u8;
                lut[0][v as usize] = c;
                lut[1][v as usize] = c;
                lut[2][v as usize] = c;
            }
        }
    }
    lut
}

#[inline]
fn correct_rgb555_fast(px: u16, mode: GbcLcdColors, lut: &[[u8; 32]; 3]) -> [u8; 3] {
    let r = lut[0][(px & 0x1F) as usize];
    let g = lut[1][((px >> 5) & 0x1F) as usize];
    let b = lut[2][((px >> 10) & 0x1F) as usize];
    if mode == GbcLcdColors::Gbc {
        let luma = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
        [
            (r as f32 * 0.85 + luma * 0.15).round().clamp(0.0, 255.0) as u8,
            (g as f32 * 0.85 + luma * 0.15).round().clamp(0.0, 255.0) as u8,
            (b as f32 * 0.85 + luma * 0.15).round().clamp(0.0, 255.0) as u8,
        ]
    } else {
        [r, g, b]
    }
}

pub struct FrontendCore {
    cpu: Cpu,
    bus: MemoryBus,
    rom: Vec<u8>,
    hardware_mode: u8,
    boot_mode: u8,
    sample_rate_hz: u64,
    gb_colors: GbColors,
    gbc_colors: GbcLcdColors,
    frame_blend: FrameBlend,
    sgb_border: bool,
    width: usize,
    height: usize,
    rgba: Vec<u8>,
    sgb_buf: Vec<u16>,
    blend_state: Vec<f32>,
    blend_ready: bool,
    gamma_lut: [[u8; 32]; 3],
    gamma_lut_mode: GbcLcdColors,
}

impl FrontendCore {
    pub fn new(rom_bytes: &[u8], hardware_mode: u8, boot_mode: u8) -> Result<Self, String> {
        let rom = extract_rom(rom_bytes)?;
        if rom.len() < 0x150 {
            return Err("ROM file is too small".to_string());
        }
        let (cpu, mut bus) = build_core(rom.clone(), hardware_mode, boot_mode);
        let sample_rate_hz = 48_000;
        bus.set_apu_sample_rate(sample_rate_hz);
        Ok(Self {
            cpu,
            bus,
            rom,
            hardware_mode,
            boot_mode,
            sample_rate_hz,
            gb_colors: GbColors::Dmg,
            gbc_colors: GbcLcdColors::Gbc,
            frame_blend: FrameBlend::Off,
            sgb_border: false,
            width: SCREEN_WIDTH,
            height: SCREEN_HEIGHT,
            rgba: vec![255u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4],
            sgb_buf: vec![0u16; SGB_WIDTH * SGB_HEIGHT],
            blend_state: Vec::new(),
            blend_ready: false,
            gamma_lut: build_gamma_lut(GbcLcdColors::Gbc),
            gamma_lut_mode: GbcLcdColors::Gbc,
        })
    }

    pub fn run_frame(&mut self) {
        let start = self.bus.m_cycles();
        while !self.bus.take_frame_ready() && self.bus.m_cycles() - start < MAX_FRAME_M_CYCLES {
            self.cpu.step(&mut self.bus);
        }
        self.render_rgba();
    }

    pub fn redraw(&mut self) {
        self.blend_ready = false;
        self.render_rgba();
    }

    fn render_rgba(&mut self) {
        if self.gamma_lut_mode != self.gbc_colors {
            self.gamma_lut = build_gamma_lut(self.gbc_colors);
            self.gamma_lut_mode = self.gbc_colors;
        }
        let lut = &self.gamma_lut;
        let gbc_mode = self.gbc_colors;

        if self.bus.is_sgb() {
            self.bus.sgb_render_frame(&mut self.sgb_buf);
            if self.sgb_border {
                self.width = SGB_WIDTH;
                self.height = SGB_HEIGHT;
                let needed = SGB_WIDTH * SGB_HEIGHT * 4;
                if self.rgba.len() != needed {
                    self.rgba.resize(needed, 255);
                }
                for (dst, &px) in self.rgba.chunks_exact_mut(4).zip(self.sgb_buf.iter()) {
                    let rgb = correct_rgb555_fast(px, gbc_mode, lut);
                    dst[0] = rgb[0];
                    dst[1] = rgb[1];
                    dst[2] = rgb[2];
                    dst[3] = 255;
                }
            } else {
                self.width = SCREEN_WIDTH;
                self.height = SCREEN_HEIGHT;
                let needed = SCREEN_WIDTH * SCREEN_HEIGHT * 4;
                if self.rgba.len() != needed {
                    self.rgba.resize(needed, 255);
                }
                for y in 0..SCREEN_HEIGHT {
                    let src_row = (y + 40) * SGB_WIDTH + 48;
                    let dst_row = y * SCREEN_WIDTH * 4;
                    for x in 0..SCREEN_WIDTH {
                        let rgb = correct_rgb555_fast(self.sgb_buf[src_row + x], gbc_mode, lut);
                        let i = dst_row + x * 4;
                        self.rgba[i] = rgb[0];
                        self.rgba[i + 1] = rgb[1];
                        self.rgba[i + 2] = rgb[2];
                        self.rgba[i + 3] = 255;
                    }
                }
            }
        } else {
            self.width = SCREEN_WIDTH;
            self.height = SCREEN_HEIGHT;
            let needed = SCREEN_WIDTH * SCREEN_HEIGHT * 4;
            if self.rgba.len() != needed {
                self.rgba.resize(needed, 255);
            }
            if self.bus.is_cgb() || self.bus.is_compat() {
                let fb = self.bus.framebuffer_rgb();
                for (dst, &px) in self.rgba.chunks_exact_mut(4).zip(fb.iter()) {
                    let rgb = correct_rgb555_fast(px, gbc_mode, lut);
                    dst[0] = rgb[0];
                    dst[1] = rgb[1];
                    dst[2] = rgb[2];
                    dst[3] = 255;
                }
            } else {
                let pal = video::gb_palette(self.gb_colors, None);
                let fb = self.bus.framebuffer();
                for (dst, &shade) in self.rgba.chunks_exact_mut(4).zip(fb.iter()) {
                    let c = pal[(shade & 0x03) as usize];
                    dst[0] = (c >> 16) as u8;
                    dst[1] = (c >> 8) as u8;
                    dst[2] = c as u8;
                    dst[3] = 255;
                }
            }
        }
        video::apply_blend(
            &mut self.blend_state,
            &mut self.blend_ready,
            &mut self.rgba,
            self.frame_blend,
        );
    }

    pub fn frame_buffer_ptr(&self) -> *const u8 {
        self.rgba.as_ptr()
    }

    pub fn frame_buffer_len(&self) -> usize {
        self.rgba.len()
    }

    pub fn frame_width(&self) -> u32 {
        self.width as u32
    }

    pub fn frame_height(&self) -> u32 {
        self.height as u32
    }

    pub fn take_audio_samples(&mut self) -> Vec<f32> {
        self.bus.take_audio_samples()
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: u32) {
        self.sample_rate_hz = sample_rate_hz.max(8_000) as u64;
        self.bus.set_apu_sample_rate(self.sample_rate_hz);
    }

    pub fn set_button(&mut self, button: u8, pressed: bool) {
        if let Some(btn) = map_button(button) {
            self.bus.set_joypad_button(btn, pressed);
        }
    }

    pub fn set_highpass_mode(&mut self, mode: u8) {
        let hp = match mode {
            0 => HighPassMode::Accurate,
            1 => HighPassMode::PreserveWaveform,
            _ => HighPassMode::Off,
        };
        self.bus.set_apu_highpass_mode(hp);
    }

    pub fn set_gb_palette(&mut self, mode: u8) {
        self.gb_colors = map_gb_colors(mode);
    }

    pub fn set_gbc_color_correction(&mut self, mode: u8) {
        self.gbc_colors = map_gbc_colors(mode);
    }

    pub fn set_frame_blend(&mut self, mode: u8) {
        self.frame_blend = map_frame_blend(mode);
    }

    pub fn set_sgb_border(&mut self, enabled: bool) {
        self.sgb_border = enabled;
    }

    pub fn save_sram(&self) -> Vec<u8> {
        self.bus.cartridge_save_data()
    }

    pub fn load_sram(&mut self, data: &[u8]) {
        self.bus.load_cartridge_save_data(data);
    }

    pub fn sram_dirty(&self) -> bool {
        self.bus.cartridge_ram_dirty()
    }

    pub fn clear_sram_dirty(&mut self) {
        self.bus.clear_cartridge_ram_dirty();
    }

    pub fn save_state(&self) -> Vec<u8> {
        self.bus.snapshot_bytes(&self.cpu)
    }

    pub fn load_state(&mut self, data: &[u8]) -> bool {
        self.blend_ready = false;
        self.bus.restore_snapshot_bytes(&mut self.cpu, data)
    }

    pub fn export_bess(&self) -> Vec<u8> {
        let model = if self.bus.is_cgb() {
            b"CGB "
        } else if self.bus.is_sgb() {
            b"SGB "
        } else {
            b"DMG "
        };
        bess::build_bess(&self.cpu, &self.bus, model)
    }

    pub fn import_bess(&mut self, data: &[u8]) -> bool {
        self.blend_ready = false;
        bess::apply_bess(&mut self.cpu, &mut self.bus, data)
    }

    pub fn reset(&mut self) {
        let sram = self.bus.cartridge_save_data();
        let (cpu, mut bus) = build_core(self.rom.clone(), self.hardware_mode, self.boot_mode);
        bus.set_apu_sample_rate(self.sample_rate_hz);
        if !sram.is_empty() {
            bus.load_cartridge_save_data(&sram);
        }
        self.cpu = cpu;
        self.bus = bus;
        self.blend_ready = false;
    }

    pub fn title(&self) -> String {
        self.bus.cartridge_title()
    }

    pub fn is_cgb(&self) -> bool {
        self.bus.is_cgb()
    }

    pub fn is_sgb(&self) -> bool {
        self.bus.is_sgb()
    }

    pub fn is_pocket_camera(&self) -> bool {
        self.bus.is_pocket_camera()
    }

    pub fn set_camera_frame(&mut self, frame: Vec<u8>) {
        self.bus.set_camera_frame(frame);
    }

    #[cfg(feature = "mobile")]
    pub fn set_accelerometer(&mut self, x_g: f32, y_g: f32) {
        self.bus.set_accelerometer_values(x_g, y_g);
    }

    #[cfg(feature = "mobile")]
    pub fn set_light_level(&mut self, level: u8) {
        self.bus.set_light_level(level);
    }

    pub fn rumble_on(&self) -> bool {
        self.bus.rumble_on()
    }

    pub fn set_workboy_enabled(&mut self, enabled: bool) {
        self.bus.set_workboy_enabled(enabled);
    }

    pub fn workboy_enabled(&self) -> bool {
        self.bus.workboy_enabled()
    }

    pub fn workboy_set_key(&mut self, key: u8) {
        self.bus.workboy_set_key(key);
    }

    pub fn take_print_jobs(&mut self) -> Vec<u8> {
        let jobs = self.bus.take_print_jobs();
        if jobs.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        out.extend_from_slice(&(jobs.len() as u32).to_le_bytes());
        for job in jobs {
            out.extend_from_slice(&job.width.to_le_bytes());
            out.extend_from_slice(&job.height.to_le_bytes());
            out.extend_from_slice(&(job.pixels.len() as u32).to_le_bytes());
            out.extend_from_slice(&job.pixels);
        }
        out
    }
}
