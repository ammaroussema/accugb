// the main entry point for the emulator!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod timer_resolution {
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn timeBeginPeriod(period: u32) -> u32;
    }

    pub fn raise() {
        unsafe {
            timeBeginPeriod(1);
        }
    }
}

#[cfg(windows)]
mod keyboard_state {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetKeyboardState(state: *mut u8) -> i32;
    }

    pub fn poll(bindings: &[String; 8]) -> [bool; 8] {
        let vks: [(u8, u8); 8] = std::array::from_fn(|i| {
            crate::bindable_keys()
                .iter()
                .find(|d| d.id == bindings[i])
                .map_or((0, 0), |d| (d.vk, d.vk_alt))
        });
        poll_vks(&vks)
    }

    pub fn poll_vks(vks: &[(u8, u8); 8]) -> [bool; 8] {
        let mut state = [0u8; 256];
        if unsafe { GetKeyboardState(state.as_mut_ptr()) } == 0 {
            return [false; 8];
        }
        let ui: [bool; 8] = std::array::from_fn(|i| {
            let (vk, vk_alt) = vks[i];
            (vk != 0 && state[vk as usize] & 0x80 != 0)
                || (vk_alt != 0 && state[vk_alt as usize] & 0x80 != 0)
        });
        [ui[3], ui[2], ui[0], ui[1], ui[4], ui[5], ui[6], ui[7]]
    }
}

struct BindableKey {
    id: String,
    key: egui::Key,
    vk: u8,
    vk_alt: u8,
}

fn bindable_keys() -> &'static Vec<BindableKey> {
    static TABLE: std::sync::OnceLock<Vec<BindableKey>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut v: Vec<BindableKey> = Vec::new();
        let letters: [(char, egui::Key); 26] = [
            ('A', egui::Key::A),
            ('B', egui::Key::B),
            ('C', egui::Key::C),
            ('D', egui::Key::D),
            ('E', egui::Key::E),
            ('F', egui::Key::F),
            ('G', egui::Key::G),
            ('H', egui::Key::H),
            ('I', egui::Key::I),
            ('J', egui::Key::J),
            ('K', egui::Key::K),
            ('L', egui::Key::L),
            ('M', egui::Key::M),
            ('N', egui::Key::N),
            ('O', egui::Key::O),
            ('P', egui::Key::P),
            ('Q', egui::Key::Q),
            ('R', egui::Key::R),
            ('S', egui::Key::S),
            ('T', egui::Key::T),
            ('U', egui::Key::U),
            ('V', egui::Key::V),
            ('W', egui::Key::W),
            ('X', egui::Key::X),
            ('Y', egui::Key::Y),
            ('Z', egui::Key::Z),
        ];
        for (i, (ch, key)) in letters.iter().enumerate() {
            v.push(BindableKey {
                id: ch.to_string(),
                key: *key,
                vk: 0x41 + i as u8,
                vk_alt: 0,
            });
        }
        let digit_keys = [
            egui::Key::Num0,
            egui::Key::Num1,
            egui::Key::Num2,
            egui::Key::Num3,
            egui::Key::Num4,
            egui::Key::Num5,
            egui::Key::Num6,
            egui::Key::Num7,
            egui::Key::Num8,
            egui::Key::Num9,
        ];
        for (d, key) in digit_keys.iter().enumerate() {
            v.push(BindableKey {
                id: d.to_string(),
                key: *key,
                vk: 0x30 + d as u8,
                vk_alt: 0x60 + d as u8,
            });
        }
        let f_keys = [
            egui::Key::F1,
            egui::Key::F2,
            egui::Key::F3,
            egui::Key::F4,
            egui::Key::F5,
            egui::Key::F6,
            egui::Key::F7,
            egui::Key::F8,
            egui::Key::F9,
            egui::Key::F10,
            egui::Key::F11,
            egui::Key::F12,
        ];
        for (i, key) in f_keys.iter().enumerate() {
            v.push(BindableKey {
                id: format!("F{}", i + 1),
                key: *key,
                vk: 0x70 + i as u8,
                vk_alt: 0,
            });
        }
        for (id, key, vk) in [
            ("ArrowUp", egui::Key::ArrowUp, 0x26u8),
            ("ArrowDown", egui::Key::ArrowDown, 0x28),
            ("ArrowLeft", egui::Key::ArrowLeft, 0x25),
            ("ArrowRight", egui::Key::ArrowRight, 0x27),
            ("Space", egui::Key::Space, 0x20),
            ("Enter", egui::Key::Enter, 0x0D),
            ("Backspace", egui::Key::Backspace, 0x08),
            ("Tab", egui::Key::Tab, 0x09),
            ("ShiftLeft", egui::Key::ShiftLeft, 0xA0),
            ("ShiftRight", egui::Key::ShiftRight, 0xA1),
        ] {
            v.push(BindableKey {
                id: id.to_owned(),
                key,
                vk,
                vk_alt: 0,
            });
        }
        v
    })
}

fn egui_key_for_id(id: &str) -> Option<egui::Key> {
    bindable_keys().iter().find(|d| d.id == id).map(|d| d.key)
}

const INPUT_ACTION_IDS: [&str; 8] = [
    "up", "down", "left", "right", "a", "b", "select", "start",
];
const STATES_FROM_UI: [usize; 8] = [2, 3, 1, 0, 4, 5, 6, 7];

fn default_input_bindings() -> [[String; 8]; 4] {
    let raw: [[&str; 8]; 4] = [
        ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "X", "Z", "Backspace", "Enter"],
        ["T", "G", "F", "H", "Y", "R", "C", "V"],
        ["I", "K", "J", "L", "P", "O", "N", "M"],
        ["8", "5", "4", "6", "2", "1", "0", "Space"],
    ];
    std::array::from_fn(|p| std::array::from_fn(|a| raw[p][a].to_owned()))
}

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use accugb::bus::MemoryBus;
use accugb::cartridge::Cartridge;
use accugb::cpu::Cpu;
use accugb::ppu::{SCREEN_HEIGHT, SCREEN_WIDTH};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::Stream;
use eframe::egui;

const M_CYCLES_PER_FRAME: u64 = 17_556;
const FRAME_DURATION: Duration = Duration::from_nanos(16_742_706);
const MAX_CATCHUP_FRAMES: u32 = 4;
const MENU_LABELS: [&str; 5] = ["FILE", "GB", "OPTIONS", "TOOLS", "HELP"];
const BASE_UI_FONT_SIZE: f32 = 13.0;
const BASE_WINDOW_WIDTH: f32 = 960.0;
const MENU_BUTTON_HEIGHT: f32 = 48.0;
const MENU_BUTTON_GAP: f32 = 0.0;
const SETTINGS_LABEL_WIDTH: f32 = 360.0;
const SETTINGS_FIELD_WIDTH: f32 = 300.0;
const SETTINGS_ROW_GAP: f32 = 12.0;
const DIRECTORY_PATH_WIDTH: f32 = 460.0;

fn save_battery_ram(sav_path: &std::path::Path, bus: &mut MemoryBus) {
    if !bus.cartridge_ram_dirty() {
        return;
    }
    let tmp_path = sav_path.with_extension("sav.tmp");
    let result = fs::write(&tmp_path, bus.cartridge_save_data())
        .and_then(|()| fs::rename(&tmp_path, sav_path));
    match result {
        Ok(()) => bus.clear_cartridge_ram_dirty(),
        Err(e) => eprintln!("failed to save battery RAM to '{}': {e}", sav_path.display()),
    }
}

fn save_print_job(job: &accugb::printer::PrintJob, settings: &Settings) {
    let dir = if settings.screenshots_directory.is_empty() {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("prints")))
            .unwrap_or_else(|| PathBuf::from("prints"))
    } else {
        PathBuf::from(&settings.screenshots_directory)
    };
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let mut n = 1u32;
    let path = loop {
        let p = dir.join(format!("print_{n:03}.png"));
        if !p.exists() {
            break p;
        }
        n += 1;
    };
    if let Some(img) = image::GrayImage::from_raw(job.width, job.height, job.pixels.clone()) {
        if let Err(e) = img.save(&path) {
            eprintln!("failed to save print to '{}': {e}", path.display());
        }
    }
}

fn load_battery_ram(sav_path: &std::path::Path, bus: &mut MemoryBus) {
    if let Ok(data) = fs::read(sav_path) {
        bus.load_cartridge_save_data(&data);
    }
}

// frame scheduling and pacing!
fn schedule_frames(
    next_frame: Instant,
    now: Instant,
    frame_duration: Duration,
    max_catchup: u32,
) -> (u32, Instant, bool) {
    if now < next_frame {
        return (0, next_frame, false);
    }
    let behind = now.duration_since(next_frame);
    let due = 1 + (behind.as_nanos() / frame_duration.as_nanos()) as u32;
    if due > max_catchup {
        (max_catchup, now + frame_duration, true)
    } else {
        (due, next_frame + frame_duration * due, false)
    }
}

fn resample_for_speed(samples: &[f32], speed_percent: u32) -> Vec<f32> {
    let frames = samples.len() / 2;
    if frames == 0 || speed_percent == 100 {
        return samples.to_vec();
    }
    let out_frames = ((frames as f64 * 100.0 / speed_percent as f64).round() as usize).max(1);
    let mut out = Vec::with_capacity(out_frames * 2);
    if speed_percent > 100 {
        let step = speed_percent as f64 / 100.0;
        for i in 0..out_frames {
            let start = (i as f64 * step) as usize;
            let end = (((i + 1) as f64 * step) as usize)
                .min(frames)
                .max((start + 1).min(frames));
            for c in 0..2 {
                let mut sum = 0.0f32;
                for f in start..end {
                    sum += samples[f * 2 + c];
                }
                out.push(sum / (end - start) as f32);
            }
        }
    } else {
        let step = speed_percent as f64 / 100.0;
        for i in 0..out_frames {
            let pos = i as f64 * step;
            let base = (pos.floor() as usize).min(frames - 1);
            let frac = (pos - base as f64) as f32;
            let next = (base + 1).min(frames - 1);
            for c in 0..2 {
                let a = samples[base * 2 + c];
                let b = samples[next * 2 + c];
                out.push(a + (b - a) * frac);
            }
        }
    }
    out
}

fn frame_duration_for_clock(clock_hz: u64) -> Duration {
    if clock_hz == 0 {
        FRAME_DURATION
    } else {
        Duration::from_nanos(70_224 * 1_000_000_000 / clock_hz)
    }
}

// per frame stepping!
fn step_frame(cpu: &mut Cpu, bus: &mut MemoryBus, serial_cursor: &mut usize) {
    let start_m = bus.m_cycles();
    while !bus.take_frame_ready()
        && (bus.m_cycles() - start_m) < M_CYCLES_PER_FRAME * 4 / bus.cycles_per_m() as u64
    {
        cpu.step(bus);
    }

    let serial = bus.serial_output();
    if serial.len() > *serial_cursor {
        let _ = io::stdout().write_all(&serial[*serial_cursor..]);
        let _ = io::stdout().flush();
        *serial_cursor = serial.len();
    }
}

fn requested_sample_rate(sample_rate: u64) -> Option<u64> {
    if sample_rate == 0 {
        None
    } else {
        Some(sample_rate)
    }
}

fn quantize_sample(value: f32, depth: u32) -> f32 {
    match depth {
        8 => (value.clamp(-1.0, 1.0) * 127.0).round() / 127.0,
        16 => (value.clamp(-1.0, 1.0) * 32767.0).round() / 32767.0,
        24 => (value.clamp(-1.0, 1.0) * 8388607.0).round() / 8388607.0,
        _ => value,
    }
}

// audio thread and stream setup!
fn start_audio_stream(
    requested_rate: Option<u64>,
) -> Option<(Stream, Arc<Mutex<VecDeque<f32>>>, u64)> {
    let host = cpal::default_host();
    let device = host.default_output_device()?;
    let supported = match requested_rate {
        Some(rate) => device
            .supported_output_configs()
            .ok()
            .and_then(|configs| {
                configs
                    .filter(|c| c.sample_format() == cpal::SampleFormat::F32)
                    .find_map(|c| c.try_with_sample_rate(rate as u32))
            })
            .or_else(|| device.default_output_config().ok())?,
        None => device.default_output_config().ok()?,
    };
    let sample_rate = supported.sample_rate() as u64;
    let config = supported.config();

    let mut queue_data = VecDeque::<f32>::with_capacity(32_768);
    queue_data.extend(std::iter::repeat(0.0).take(8_192));
    let queue = Arc::new(Mutex::new(queue_data));
    let q_clone = Arc::clone(&queue);
    let mut last = [0.0f32; 2];

    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [f32], _| {
                if let Ok(mut q) = q_clone.lock() {
                    let mut channel = 0usize;
                    for sample in data.iter_mut() {
                        match q.pop_front() {
                            Some(v) => {
                                *sample = v;
                                last[channel] = v;
                            }
                            None => {
                                *sample = last[channel];
                            }
                        }
                        channel = (channel + 1) % 2;
                    }
                } else {
                    data.fill(0.0);
                }
            },
            |err| eprintln!("audio stream error: {err}"),
            None,
        )
        .ok()?;

    stream.play().ok()?;
    Some((stream, queue, sample_rate))
}

fn write_framebuffer_rgba(
    src: &[u8; SCREEN_WIDTH * SCREEN_HEIGHT],
    dst: &mut [u8],
    palette: [u32; 4],
) {
    for (out, &shade) in dst.chunks_exact_mut(4).zip(src.iter()) {
        let c = palette[(shade & 0x03) as usize];
        out[0] = (c >> 16) as u8;
        out[1] = (c >> 8) as u8;
        out[2] = c as u8;
        out[3] = 255;
    }
}

fn ppu_decode_tile(
    vram: &[u8; 0x4000],
    offset: usize,
    flip_x: bool,
    flip_y: bool,
    out: &mut [u8; 64],
) {
    for y in 0..8usize {
        let sy = if flip_y { 7 - y } else { y };
        let lo = vram.get(offset + sy * 2).copied().unwrap_or(0);
        let hi = vram.get(offset + sy * 2 + 1).copied().unwrap_or(0);
        for x in 0..8usize {
            let sx = if flip_x { 7 - x } else { x };
            out[y * 8 + x] = (((hi >> (7 - sx)) & 1) << 1) | ((lo >> (7 - sx)) & 1);
        }
    }
}

fn ppu_tile_data_offset(id: u8, unsigned: bool) -> usize {
    if unsigned {
        id as usize * 16
    } else {
        (0x1000i32 + (id as i8 as i32) * 16) as usize
    }
}

fn build_ppu_viewer_image(
    mode: u8,
    tilemap: u8,
    vram_bank: u8,
    vram: &[u8; 0x4000],
    oam: &[u8; 0xA0],
    lcdc: u8,
    cgb: bool,
    palette: [u32; 4],
) -> egui::ColorImage {
    let set_px = |pixels: &mut [u8], w: usize, x: usize, y: usize, c: u32| {
        let idx = (y * w + x) * 4;
        pixels[idx] = (c >> 16) as u8;
        pixels[idx + 1] = (c >> 8) as u8;
        pixels[idx + 2] = c as u8;
        pixels[idx + 3] = 255;
    };
    match mode {
        1 => {
            let mut pixels = vec![0u8; 256 * 256 * 4];
            let map_base = if tilemap == 0 { 0x1800 } else { 0x1C00 };
            let unsigned = lcdc & 0x10 != 0;
            let mut ids = [0u8; 64];
            for ty in 0..32usize {
                for tx in 0..32usize {
                    let map_off = map_base + ty * 32 + tx;
                    let id = vram[map_off];
                    let attr = if cgb { vram[0x2000 + map_off] } else { 0 };
                    let bank = if cgb { (attr & 1) as usize } else { 0 };
                    let off = bank * 0x2000 + ppu_tile_data_offset(id, unsigned);
                    ppu_decode_tile(
                        vram,
                        off,
                        cgb && attr & 0x20 != 0,
                        cgb && attr & 0x40 != 0,
                        &mut ids,
                    );
                    for y in 0..8usize {
                        for x in 0..8usize {
                            set_px(
                                &mut pixels,
                                256,
                                tx * 8 + x,
                                ty * 8 + y,
                                palette[ids[y * 8 + x] as usize],
                            );
                        }
                    }
                }
            }
            egui::ColorImage::from_rgba_unmultiplied([256, 256], &pixels)
        }
        2 => {
            let height = if lcdc & 0x04 != 0 { 16usize } else { 8 };
            let w = 128usize;
            let h = 5 * height * 2;
            let mut pixels = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    set_px(&mut pixels, w, x, y, palette[0]);
                }
            }
            for s in 0..40usize {
                let tile = oam[s * 4 + 2];
                let attr = oam[s * 4 + 3];
                let bank = if cgb { (attr & 1) as usize } else { 0 };
                let flip_x = cgb && attr & 0x20 != 0;
                let flip_y = cgb && attr & 0x40 != 0;
                let col = (s % 8) * 16;
                let row = (s / 8) * (height * 2);
                for yy in 0..height {
                    let src_row = if flip_y { height - 1 - yy } else { yy };
                    let tile_idx = if height == 8 {
                        tile as usize
                    } else {
                        (tile & 0xFE) as usize + src_row / 8
                    };
                    let off = bank * 0x2000 + tile_idx * 16 + (src_row % 8) * 2;
                    let lo = vram.get(off).copied().unwrap_or(0);
                    let hi = vram.get(off + 1).copied().unwrap_or(0);
                    for xx in 0..8usize {
                        let sx = if flip_x { 7 - xx } else { xx };
                        let id = (((hi >> (7 - sx)) & 1) << 1) | ((lo >> (7 - sx)) & 1);
                        let c = palette[id as usize];
                        for dy in 0..2usize {
                            for dx in 0..2usize {
                                set_px(
                                    &mut pixels,
                                    w,
                                    col + xx * 2 + dx,
                                    row + yy * 2 + dy,
                                    c,
                                );
                            }
                        }
                    }
                }
            }
            egui::ColorImage::from_rgba_unmultiplied([w, h], &pixels)
        }
        _ => {
            let mut pixels = vec![0u8; 256 * 256 * 4];
            let mut ids = [0u8; 64];
            for tile in 0..256usize {
                let off = (vram_bank as usize & 1) * 0x2000 + tile * 16;
                ppu_decode_tile(vram, off, false, false, &mut ids);
                let base_x = (tile % 16) * 16;
                let base_y = (tile / 16) * 16;
                for y in 0..8usize {
                    for x in 0..8usize {
                        let c = palette[ids[y * 8 + x] as usize];
                        for dy in 0..2usize {
                            for dx in 0..2usize {
                                set_px(
                                    &mut pixels,
                                    256,
                                    base_x + x * 2 + dx,
                                    base_y + y * 2 + dy,
                                    c,
                                );
                            }
                        }
                    }
                }
            }
            egui::ColorImage::from_rgba_unmultiplied([256, 256], &pixels)
        }
    }
}

fn write_rgb555_rgba(src: &[u16], dst: &mut [u8]) {
    for (out, &px) in dst.chunks_exact_mut(4).zip(src.iter()) {
        let expand = |v: u16| -> u8 { ((v << 3) | (v >> 2)) as u8 };
        out[0] = expand(px & 0x1F);
        out[1] = expand((px >> 5) & 0x1F);
        out[2] = expand((px >> 10) & 0x1F);
        out[3] = 255;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConsoleKind {
    Auto,
    Dmg,
    Sgb,
    Cgb,
    Agb,
}

#[derive(Clone, Copy, PartialEq, Eq)]
// supported revisions!
enum RevisionKind {
    Dmg0,
    Dmg,
    Mgb,
    SgbNtsc,
    SgbPal,
    Sgb2,
    Cgb0,
    CgbA,
    CgbB,
    Cgb,
    CgbD,
    CgbE,
    Agb0,
    Agb,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ShowFps {
    Off,
    Window,
    Overlay,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FpsOverlayPosition {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ThemeKind {
    Dark,
    Light,
    GbOffWhite,
    GbWhite,
    GbRed,
    GbBlack,
    GbGreen,
    GbYellow,
    GbBlue,
    GbHotPink,
    GbPink,
    MgbSilver,
    MgbPurple,
    MgbIceBlue,
    MgbEmerald,
    MgbGold,
    MgbLightGreen,
    GbcAtomicPurple,
    GbcBerry,
    GbcDandelion,
    GbcGrape,
    GbcTeal,
    GbcKiwi,
    GbcOrange,
}

impl ThemeKind {
    fn all() -> &'static [ThemeKind] {
        &[
            ThemeKind::Dark,
            ThemeKind::Light,
            ThemeKind::GbOffWhite,
            ThemeKind::GbWhite,
            ThemeKind::GbRed,
            ThemeKind::GbBlack,
            ThemeKind::GbGreen,
            ThemeKind::GbYellow,
            ThemeKind::GbBlue,
            ThemeKind::GbHotPink,
            ThemeKind::GbPink,
            ThemeKind::MgbSilver,
            ThemeKind::MgbPurple,
            ThemeKind::MgbIceBlue,
            ThemeKind::MgbEmerald,
            ThemeKind::MgbGold,
            ThemeKind::MgbLightGreen,
            ThemeKind::GbcAtomicPurple,
            ThemeKind::GbcBerry,
            ThemeKind::GbcDandelion,
            ThemeKind::GbcGrape,
            ThemeKind::GbcTeal,
            ThemeKind::GbcKiwi,
            ThemeKind::GbcOrange,
        ]
    }

    fn label(&self) -> &'static str {
        match self {
            ThemeKind::Dark => "Dark",
            ThemeKind::Light => "Light",
            ThemeKind::GbOffWhite => "GB Off-White",
            ThemeKind::GbWhite => "GB White",
            ThemeKind::GbRed => "GB Red",
            ThemeKind::GbBlack => "GB Black",
            ThemeKind::GbGreen => "GB Green",
            ThemeKind::GbYellow => "GB Yellow",
            ThemeKind::GbBlue => "GB Blue",
            ThemeKind::GbHotPink => "GB Hot Pink",
            ThemeKind::GbPink => "GB Pink",
            ThemeKind::MgbSilver => "MGB Silver",
            ThemeKind::MgbPurple => "MGB Purple",
            ThemeKind::MgbIceBlue => "MGB Ice Blue",
            ThemeKind::MgbEmerald => "MGB Emerald",
            ThemeKind::MgbGold => "MGB Gold",
            ThemeKind::MgbLightGreen => "MGB Light Green",
            ThemeKind::GbcAtomicPurple => "GBC Atomic Purple",
            ThemeKind::GbcBerry => "GBC Berry",
            ThemeKind::GbcDandelion => "GBC Dandelion",
            ThemeKind::GbcGrape => "GBC Grape",
            ThemeKind::GbcTeal => "GBC Teal",
            ThemeKind::GbcKiwi => "GBC Kiwi",
            ThemeKind::GbcOrange => "GBC Orange",
        }
    }

    fn slug(&self) -> &'static str {
        match self {
            ThemeKind::Dark => "dark",
            ThemeKind::Light => "light",
            ThemeKind::GbOffWhite => "gb-off-white",
            ThemeKind::GbWhite => "gb-white",
            ThemeKind::GbRed => "gb-red",
            ThemeKind::GbBlack => "gb-black",
            ThemeKind::GbGreen => "gb-green",
            ThemeKind::GbYellow => "gb-yellow",
            ThemeKind::GbBlue => "gb-blue",
            ThemeKind::GbHotPink => "gb-hot-pink",
            ThemeKind::GbPink => "gb-pink",
            ThemeKind::MgbSilver => "mgb-silver",
            ThemeKind::MgbPurple => "mgb-purple",
            ThemeKind::MgbIceBlue => "mgb-ice-blue",
            ThemeKind::MgbEmerald => "mgb-emerald",
            ThemeKind::MgbGold => "mgb-gold",
            ThemeKind::MgbLightGreen => "mgb-light-green",
            ThemeKind::GbcAtomicPurple => "gbc-atomic-purple",
            ThemeKind::GbcBerry => "gbc-berry",
            ThemeKind::GbcDandelion => "gbc-dandelion",
            ThemeKind::GbcGrape => "gbc-grape",
            ThemeKind::GbcTeal => "gbc-teal",
            ThemeKind::GbcKiwi => "gbc-kiwi",
            ThemeKind::GbcOrange => "gbc-orange",
        }
    }

    fn from_slug(slug: &str) -> Option<ThemeKind> {
        ThemeKind::all().iter().copied().find(|theme| theme.slug() == slug)
    }

    fn palette(&self) -> Option<(bool, egui::Color32)> {
        let c = egui::Color32::from_rgb;
        Some(match self {
            ThemeKind::Dark | ThemeKind::Light => return None,
            ThemeKind::GbOffWhite => (false, c(214, 210, 196)),
            ThemeKind::GbWhite => (false, c(255, 255, 255)),
            ThemeKind::GbRed => (true, c(168, 50, 50)),
            ThemeKind::GbBlack => (true, c(10, 10, 10)),
            ThemeKind::GbGreen => (true, c(39, 128, 74)),
            ThemeKind::GbYellow => (false, c(242, 194, 48)),
            ThemeKind::GbBlue => (true, c(43, 76, 155)),
            ThemeKind::GbHotPink => (true, c(214, 51, 108)),
            ThemeKind::GbPink => (false, c(242, 167, 195)),
            ThemeKind::MgbSilver => (false, c(192, 196, 204)),
            ThemeKind::MgbPurple => (true, c(108, 74, 176)),
            ThemeKind::MgbIceBlue => (false, c(168, 204, 232)),
            ThemeKind::MgbEmerald => (true, c(14, 122, 95)),
            ThemeKind::MgbGold => (false, c(207, 165, 58)),
            ThemeKind::MgbLightGreen => (false, c(168, 216, 168)),
            ThemeKind::GbcAtomicPurple => (true, c(124, 107, 217)),
            ThemeKind::GbcBerry => (true, c(184, 31, 77)),
            ThemeKind::GbcDandelion => (false, c(255, 201, 7)),
            ThemeKind::GbcGrape => (true, c(134, 46, 156)),
            ThemeKind::GbcTeal => (true, c(23, 133, 130)),
            ThemeKind::GbcKiwi => (false, c(168, 194, 86)),
            ThemeKind::GbcOrange => (true, c(217, 123, 34)),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RtcMode {
    Accurate,
    SyncToSystemClock,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BootMode {
    BuiltIn,
    Custom,
    BootRom,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CameraSource {
    Synthetic,
    Webcam,
    Image,
}

#[derive(Clone)]
// accugb.cfg settings!
struct Settings {
    pause_on_lost_focus: bool,
    show_fps: ShowFps,
    fps_overlay_position: FpsOverlayPosition,
    confirm_on_exit: bool,
    autosave_sram: bool,
    check_updates_on_startup: bool,
    theme: ThemeKind,
    rtc: RtcMode,
    boot: BootMode,
    boot_directory: String,
    roms_directory: String,
    saves_directory: String,
    savestates_directory: String,
    screenshots_directory: String,
    link_ip: String,
    link_port: String,
    workboy: bool,
    camera_source: CameraSource,
    camera_image: String,
    input: [[String; 8]; 4],
    allow_opposites: bool,
    mouse_tilt: bool,
    hotkeys: Vec<HotkeyBinding>,
    audio_enabled: bool,
    hp_filter: accugb::apu::HighPassMode,
    volume: u32,
    interference_volume: u32,
    audio_depth: u32,
    sample_rate: u64,
    enable_intro: bool,
    fullscreen: bool,
    disable_sgb_colors: bool,
    sgb_border: bool,
    frame_blend: accugb::video::FrameBlend,
    pixel_aspect: accugb::video::PixelAspect,
    gbc_lcd_colors: accugb::video::GbcLcdColors,
    borders: accugb::video::BorderSource,
    gb_colors: accugb::video::GbColors,
    borders_directory: String,
    gb_colors_file: String,
    gbc_lut_file: String,
    speed_percent: u32,
    debug_profile: bool,
    breakpoints: Vec<u16>,
    watchpoints: Vec<(u16, u16)>,
}

fn load_camera_image(path: &str) -> Option<(String, Vec<u8>)> {
    let img = image::open(path).ok()?;
    let gray = img
        .grayscale()
        .resize_exact(128, 120, image::imageops::FilterType::Triangle)
        .to_luma8();
    Some((path.to_owned(), gray.as_raw().to_vec()))
}

// gameboy webcam accessory support! (experimental)
fn spawn_camera_thread() -> Option<std::sync::mpsc::Receiver<Vec<u8>>> {
    let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(1);
    std::thread::spawn(move || {
        use nokhwa::pixel_format::RgbFormat;
        use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
        let mut cam = nokhwa::Camera::new(
            CameraIndex::Index(0),
            RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate),
        )
        .ok()?;
        cam.open_stream().ok()?;
        loop {
            let frame = match cam.frame() {
                Ok(f) => f,
                Err(_) => {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    continue;
                }
            };
            let w = frame.resolution().width() as usize;
            let h = frame.resolution().height() as usize;
            let buf = frame.buffer();
            if w == 0 || h == 0 || buf.len() < w * h * 3 {
                continue;
            }
            let mut gray = vec![0u8; 128 * 120];
            for y in 0..120usize {
                let sy = y * h / 120;
                for x in 0..128usize {
                    let sx = x * w / 128;
                    let i = (sy * w + sx) * 3;
                    let (r, g, b) = (buf[i] as u32, buf[i + 1] as u32, buf[i + 2] as u32);
                    gray[y * 128 + x] = ((r * 299 + g * 587 + b * 114) / 1000) as u8;
                }
            }
            if let Err(std::sync::mpsc::TrySendError::Disconnected(_)) = tx.try_send(gray) {
                break;
            }
        }
        #[allow(unreachable_code)]
        Some(())
    });
    Some(rx)
}

fn parse_cheat_entries(text: &str) -> Vec<CheatEntry> {
    let mut cheats: Vec<CheatEntry> = Vec::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        let Some(rest) = key.strip_prefix("cheat_") else {
            continue;
        };
        let Some((idx_str, field)) = rest.split_once('_') else {
            continue;
        };
        let Ok(idx) = idx_str.parse::<usize>() else {
            continue;
        };
        while cheats.len() <= idx {
            cheats.push(CheatEntry {
                name: String::new(),
                code: String::new(),
                enabled: true,
            });
        }
        match field {
            "name" => cheats[idx].name = value.to_owned(),
            "code" => cheats[idx].code = value.to_owned(),
            "enabled" => match value {
                "true" => cheats[idx].enabled = true,
                "false" => cheats[idx].enabled = false,
                _ => {}
            },
            _ => {}
        }
    }
    cheats
}

fn load_cheat_file(path: &std::path::Path) -> Vec<CheatEntry> {
    match fs::read_to_string(path) {
        Ok(text) => parse_cheat_entries(&text),
        Err(_) => Vec::new(),
    }
}

fn save_cheat_file(path: &std::path::Path, cheats: &[CheatEntry]) {
    let mut text = format!("cheat_count={}\n", cheats.len());
    for (idx, cheat) in cheats.iter().enumerate() {
        text.push_str(&format!(
            "cheat_{}_name={}\ncheat_{}_code={}\ncheat_{}_enabled={}\n",
            idx, cheat.name, idx, cheat.code, idx, cheat.enabled,
        ));
    }
    let _ = fs::write(path, text);
}

fn legacy_cheats() -> Vec<CheatEntry> {
    let text = match fs::read_to_string(settings_path()) {
        Ok(text) => text,
        Err(_) => match fs::read_to_string(settings_path().with_file_name("settings.txt")) {
            Ok(text) => text,
            Err(_) => return Vec::new(),
        },
    };
    parse_cheat_entries(&text)
}

#[derive(Clone, Debug, PartialEq)]
struct CheatEntry {
    name: String,
    code: String,
    enabled: bool,
}

#[derive(Clone)]
struct DebugSearchResult {
    label: String,
    code: String,
    addr: u16,
    value: u8,
    bank: u8,
    kind: u8,
}

#[derive(Clone, Debug, PartialEq)]
enum ParsedCheat {
    Write { addr: u16, value: u8 },
    WriteSramBank { bank: u8, addr: u16, value: u8 },
    WriteWramBank { bank: u8, addr: u16, value: u8 },
    RomPatch { addr: u16, value: u8, check: Option<u8> },
}

fn parse_cheat(code: &str) -> Option<ParsedCheat> {
    let normalized: String = code
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_ascii_uppercase();
    if normalized.len() == 8 {
        let op = u32::from_str_radix(&normalized, 16).ok()?;
        let ty = ((op >> 24) & 0xFF) as u8;
        let value = ((op >> 16) & 0xFF) as u8;
        let addr = (((op & 0xFF) << 8) | ((op >> 8) & 0xFF)) as u16;
        if addr < 0x8000 {
            return None;
        }
        return match ty {
            0x01 => Some(ParsedCheat::Write { addr, value }),
            0x80..=0x8F => Some(ParsedCheat::WriteSramBank {
                bank: ty & 0x0F,
                addr,
                value,
            }),
            0x90..=0x9F => Some(ParsedCheat::WriteWramBank {
                bank: ty & 0x0F,
                addr,
                value,
            }),
            _ => None,
        };
    }
    if normalized.len() == 6 || normalized.len() == 9 {
        let op1 = u16::from_str_radix(normalized.get(0..3)?, 16).ok()?;
        let op2 = u16::from_str_radix(normalized.get(3..6)?, 16).ok()?;
        let addr = (((op1 & 0xF) << 8)
            | ((op2 >> 4) & 0xFF)
            | (((op2 & 0xF) ^ 0xF) << 12)) as u16;
        let value = (op1 >> 4) as u8;
        let check = if normalized.len() == 9 {
            let op3 = u32::from_str_radix(normalized.get(6..9)?, 16).ok()?;
            let mut v = ((op3 & 0xF00) << 20) | (op3 & 0xF);
            v = v.rotate_right(2);
            v |= v >> 24;
            Some(((v ^ 0xBA) & 0xFF) as u8)
        } else {
            None
        };
        return Some(ParsedCheat::RomPatch { addr, value, check });
    }
    None
}

#[derive(Clone, Debug)]
struct HotkeyStep {
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: String,
}

type HotkeyBinding = Vec<HotkeyStep>;

const SPEED_PRESETS: [u32; 15] = [
    10, 20, 25, 30, 40, 50, 60, 70, 75, 80, 90, 100, 150, 200, 300,
];

const HOTKEY_IDS: [&str; 19] = [
    "open",
    "close",
    "recent",
    "quick_save",
    "quick_load",
    "save_state",
    "load_state",
    "undo_state",
    "screenshot",
    "exit",
    "pause",
    "reset",
    "console",
    "revision",
    "fps",
    "fps_position",
    "fullscreen",
    "frame_advance",
    "speed_cycle",
];

fn is_grouped_hotkey(action: usize) -> bool {
    matches!(action, 2 | 5 | 6)
}

fn grouped_digit_valid(action: usize, digit: usize) -> bool {
    match action {
        2 => digit <= 9,
        5 | 6 => (1..=9).contains(&digit),
        _ => false,
    }
}

fn hotkey_step(ctrl: bool, key: &str) -> HotkeyStep {
    HotkeyStep {
        ctrl,
        alt: false,
        shift: false,
        key: key.to_owned(),
    }
}

fn default_hotkeys() -> Vec<HotkeyBinding> {
    vec![
        vec![hotkey_step(true, "O")],
        vec![hotkey_step(true, "C")],
        vec![hotkey_step(true, "O")],
        vec![hotkey_step(true, "S")],
        vec![hotkey_step(true, "L")],
        vec![hotkey_step(true, "S")],
        vec![hotkey_step(true, "L")],
        vec![hotkey_step(true, "U")],
        vec![hotkey_step(false, "F1")],
        vec![hotkey_step(false, "Escape")],
        vec![hotkey_step(true, "P")],
        vec![hotkey_step(true, "R")],
        vec![hotkey_step(false, "F2")],
        vec![hotkey_step(false, "F3")],
        vec![hotkey_step(false, "F4")],
        vec![hotkey_step(false, "F5")],
        vec![hotkey_step(false, "F11")],
        vec![hotkey_step(false, "F6")],
        vec![hotkey_step(false, "F7")],
    ]
}

fn hotkey_display(binding: &[HotkeyStep]) -> String {
    binding
        .iter()
        .map(|s| {
            let mut parts: Vec<&str> = Vec::new();
            if s.ctrl {
                parts.push("Ctrl");
            }
            if s.alt {
                parts.push("Alt");
            }
            if s.shift {
                parts.push("Shift");
            }
            parts.push(s.key.as_str());
            parts.join("+")
        })
        .collect::<Vec<_>>()
        .join(">")
}

fn hotkey_display_for(action: usize, binding: &[HotkeyStep]) -> String {
    let base = hotkey_display(binding);
    match action {
        2 => format!("{}+0-9", base),
        5 | 6 => format!("{}+1-9", base),
        _ => base,
    }
}

fn parse_hotkey(s: &str) -> Option<HotkeyBinding> {
    if s.is_empty() {
        return Some(Vec::new());
    }
    let mut steps = Vec::new();
    for step_str in s.split('>') {
        let toks: Vec<&str> = step_str.split('+').collect();
        let (key_tok, mods) = toks.split_last()?;
        let mut step = HotkeyStep {
            ctrl: false,
            alt: false,
            shift: false,
            key: (*key_tok).to_owned(),
        };
        for m in mods {
            match *m {
                "Ctrl" => step.ctrl = true,
                "Alt" => step.alt = true,
                "Shift" => step.shift = true,
                _ => return None,
            }
        }
        if step.key != "Escape" && egui_key_for_id(&step.key).is_none() {
            return None;
        }
        steps.push(step);
    }
    if steps.is_empty() {
        None
    } else {
        Some(steps)
    }
}

fn hotkey_label(idx: usize) -> String {
    match idx {
        0 => "Open:".to_owned(),
        1 => "Close:".to_owned(),
        2 => "Recent:".to_owned(),
        3 => "Quick Save:".to_owned(),
        4 => "Quick Load:".to_owned(),
        5 => "Save State:".to_owned(),
        6 => "Load State:".to_owned(),
        7 => "Undo State:".to_owned(),
        8 => "Screenshot:".to_owned(),
        9 => "Exit:".to_owned(),
        10 => "Pause:".to_owned(),
        11 => "Reset:".to_owned(),
        12 => "Console:".to_owned(),
        13 => "Revision:".to_owned(),
        14 => "FPS:".to_owned(),
        15 => "FPS Position:".to_owned(),
        16 => "Fullscreen:".to_owned(),
        17 => "Frame Advance:".to_owned(),
        _ => "Speed:".to_owned(),
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pause_on_lost_focus: true,
            show_fps: ShowFps::Off,
            fps_overlay_position: FpsOverlayPosition::TopRight,
            confirm_on_exit: true,
            autosave_sram: true,
            check_updates_on_startup: false,
            theme: ThemeKind::Dark,
            rtc: RtcMode::Accurate,
            boot: BootMode::BuiltIn,
            boot_directory: String::new(),
            roms_directory: String::new(),
            saves_directory: String::new(),
            savestates_directory: String::new(),
            screenshots_directory: String::new(),
            link_ip: "127.0.0.1".to_owned(),
            link_port: "6789".to_owned(),
            workboy: false,
            camera_source: CameraSource::Synthetic,
            camera_image: String::new(),
            input: default_input_bindings(),
            allow_opposites: true,
            mouse_tilt: true,
            hotkeys: default_hotkeys(),
            audio_enabled: true,
            hp_filter: accugb::apu::HighPassMode::Accurate,
            volume: 100,
            interference_volume: 0,
            audio_depth: 16,
            sample_rate: 0,
            enable_intro: false,
            fullscreen: false,
            disable_sgb_colors: false,
            sgb_border: true,
            frame_blend: accugb::video::FrameBlend::Off,
            pixel_aspect: accugb::video::PixelAspect::Ratio1To1,
            gbc_lcd_colors: accugb::video::GbcLcdColors::Uncorrected,
            borders: accugb::video::BorderSource::BuiltIn,
            gb_colors: accugb::video::GbColors::Dmg,
            borders_directory: String::new(),
            gb_colors_file: String::new(),
            gbc_lut_file: String::new(),
            speed_percent: 100,
            debug_profile: false,
            breakpoints: Vec::new(),
            watchpoints: Vec::new(),
        }
    }
}

#[derive(Clone)]
struct Emulation {
    cpu: Cpu,
    bus: MemoryBus,
}

struct SaveStates {
    quick: Option<Emulation>,
    slots: Vec<Option<Emulation>>,
}

impl SaveStates {
    fn new() -> Self {
        Self {
            quick: None,
            slots: (0..9).map(|_| None).collect(),
        }
    }
}

struct App {
    emu: Option<Emulation>,
    sav_path: PathBuf,
    serial_cursor: usize,
    audio: Option<(Stream, Arc<Mutex<VecDeque<f32>>>, u64)>,
    texture: Option<egui::TextureHandle>,
    rgba: Vec<u8>,
    sgb_frame: Vec<u16>,
    disp_w: usize,
    disp_h: usize,
    gb_palette: [u32; 4],
    gbc_lut: Option<Vec<[u8; 3]>>,
    custom_border: Option<Vec<u8>>,
    video_cache_key: String,
    blend_prev: Vec<f32>,
    blend_ready: bool,
    presented_frames: u64,
    blended_frames: u64,
    video_dirty: bool,
    focused: Arc<AtomicBool>,
    key_snap: Arc<[AtomicBool; 8]>,
    window_title: String,
    rom_path: Option<PathBuf>,
    recent_roms: Vec<PathBuf>,
    save_states: HashMap<PathBuf, SaveStates>,
    undo_snapshot: Option<(PathBuf, Emulation)>,
    paused: bool,
    show_updates_window: bool,
    show_about_window: bool,
    center_updates_window: bool,
    center_about_window: bool,
    show_general_window: bool,
    show_directories_window: bool,
    show_input_window: bool,
    show_audio_window: bool,
    show_video_window: bool,
    center_general_window: bool,
    center_directories_window: bool,
    center_input_window: bool,
    center_audio_window: bool,
    center_video_window: bool,
    show_link_window: bool,
    center_link_window: bool,
    show_cheats_window: bool,
    center_cheats_window: bool,
    show_debug_window: bool,
    center_debug_window: bool,
    show_disasm_window: bool,
    center_disasm_window: bool,
    disasm_addr: u16,
    disasm_addr_text: String,
    show_ppu_window: bool,
    center_ppu_window: bool,
    ppu_viewer_mode: u8,
    ppu_tilemap: u8,
    ppu_texture: Option<egui::TextureHandle>,
    ppu_tex_key: u64,
    breakpoint_skip_once: bool,
    debug_bp_text: String,
    debug_search_text: String,
    debug_search_results: Vec<DebugSearchResult>,
    debug_search_unknown: bool,
    debug_write_text: String,
    debug_watch_end_text: String,
    trace_on: bool,
    trace_lines: VecDeque<String>,
    rewind_states: VecDeque<Vec<u8>>,
    rewind_last_presented: u64,
    debug_addr: u16,
    debug_addr_text: String,
    debug_rom_bank: usize,
    debug_rom_bank_text: String,
    debug_vram_bank: u8,
    debug_wram_bank: u8,
    debug_sram_bank: usize,
    debug_sram_bank_text: String,
    gg_installed: Vec<(u16, u8, Option<u8>)>,
    cheats: Vec<CheatEntry>,
    cheats_path: Option<PathBuf>,
    legacy_cheats: Vec<CheatEntry>,
    input_bindings_shared: Arc<Mutex<[[String; 8]; 4]>>,
    gamepad_hub: accugb::gamepad::GamepadHub,
    emu_image_rect: Option<egui::Rect>,
    input_player: usize,
    input_listening: Option<(usize, usize)>,
    show_hotkeys_window: bool,
    center_hotkeys_window: bool,
    hotkey_listening: Option<usize>,
    hotkey_pending: Option<(usize, usize, Instant, Option<usize>)>,
    link_endpoint: Option<std::sync::Arc<accugb::bus::LinkEndpoint>>,
    link_thread: Option<std::thread::JoinHandle<()>>,
    link_status: std::sync::Arc<std::sync::Mutex<String>>,
    camera_rx: Option<std::sync::mpsc::Receiver<Vec<u8>>>,
    camera_image_cache: Option<(String, Vec<u8>)>,
    icon_texture: Option<egui::TextureHandle>,
    icon_size: egui::Vec2,
    console_setting: ConsoleKind,
    revision_setting: RevisionKind,
    settings: Settings,
    fps_value: f32,
    ui_font_size: f32,
    exit_requested: bool,
    exit_confirmed: bool,
    show_confirm_exit_window: bool,
    center_confirm_exit_window: bool,
    next_frame: Instant,
    frame_duration: Duration,
    prof_on: bool,
    prof_emu_ns: u128,
    prof_logic_ns: u128,
    prof_period_ns: u128,
    prof_ticks: u64,
    prof_resyncs: u64,
    prof_prev_tick: Instant,
    prof_last_log: Instant,
    prof_prev_presented: u64,
    fps_start: Instant,
    fps_frames: u32,
    frame_counter: u64,
}

impl Drop for App {
    fn drop(&mut self) {
        if self.settings.autosave_sram {
            if let Some(emu) = &mut self.emu {
                save_battery_ram(&self.sav_path, &mut emu.bus);
            }
        }
    }
}

impl App {
    fn open_rom(&mut self) -> bool {
        let Some(rom_path) = pick_rom_file(&self.settings.roms_directory) else {
            return false;
        };
        self.load_rom_path(rom_path)
    }

    fn load_rom_path(&mut self, rom_path: PathBuf) -> bool {
        let rom = match read_rom_bytes(&rom_path) {
            Some(rom) => rom,
            None => {
                eprintln!("failed to read ROM '{}'", rom_path.display());
                return false;
            }
        };
        if self.settings.autosave_sram {
            if let Some(emu) = &mut self.emu {
                save_battery_ram(&self.sav_path, &mut emu.bus);
            }
        }

        let (cpu, mut bus) = make_emulation(
            Cartridge::from_rom(rom),
            self.console_setting,
            self.revision_setting,
            &self.settings,
            &self.key_snap,
        );
        install_input_poller(
            &mut bus,
            &self.focused,
            &self.key_snap,
            &self.input_bindings_shared,
            &self.gamepad_hub.state,
        );
        if let Some(ep) = &self.link_endpoint {
            bus.set_link(Some(std::sync::Arc::clone(ep)));
        }
        bus.set_allow_opposites(self.settings.allow_opposites);
        bus.set_watchpoints(self.settings.watchpoints.clone());
        bus.set_apu_highpass_mode(self.settings.hp_filter);
        bus.set_apu_interference_volume(self.settings.interference_volume as f32 / 100.0);
        if let Some((_, _, sample_rate)) = &self.audio {
            bus.set_apu_sample_rate(*sample_rate);
        }
        let sgb_mode = bus.is_sgb();
        let sav_path = if self.settings.saves_directory.is_empty() {
            rom_path.with_extension("sav")
        } else {
            let mut sav_path = PathBuf::from(&self.settings.saves_directory);
            sav_path.push(
                rom_path
                    .file_name()
                    .unwrap_or_default()
                    .to_owned(),
            );
            sav_path.set_extension("sav");
            sav_path
        };
        load_battery_ram(&sav_path, &mut bus);

        let frame_duration = frame_duration_for_clock(bus.clock_hz());
        self.drain_audio_queue();
        self.emu = Some(Emulation { cpu, bus });
        self.frame_duration = frame_duration;
        self.rom_path = Some(rom_path.clone());
        self.undo_snapshot = None;
        self.sav_path = sav_path;
        self.window_title = window_title_for(Some(&rom_path));
        (self.disp_w, self.disp_h) = display_size(sgb_mode, self.settings.sgb_border);
        self.rgba = vec![0; self.disp_w * self.disp_h * 4];
        self.blend_ready = false;
        self.video_dirty = true;
        self.sgb_frame = if sgb_mode {
            vec![0; 256 * 224]
        } else {
            Vec::new()
        };
        self.paused = false;
        self.texture = None;
        self.serial_cursor = 0;
        self.fps_start = Instant::now();
        self.fps_frames = 0;
        self.next_frame = Instant::now() + self.frame_duration;
        self.recent_roms.retain(|p| p != &rom_path);
        self.recent_roms.insert(0, rom_path.clone());
        self.recent_roms.truncate(10);
        save_recent_roms(&self.recent_roms);
        self.cheats_path = Some(rom_path.with_extension("cheats"));
        let loaded_cheats = match &self.cheats_path {
            Some(path) => load_cheat_file(path),
            None => Vec::new(),
        };
        if loaded_cheats.is_empty() && !self.legacy_cheats.is_empty() {
            self.cheats = std::mem::take(&mut self.legacy_cheats);
            if let Some(path) = self.cheats_path.clone() {
                let cheats = self.cheats.clone();
                save_cheat_file(&path, &cheats);
            }
        } else {
            self.cheats = loaded_cheats;
        }
        self.gg_installed.clear();
        self.rewind_states.clear();
        self.rewind_last_presented = self.presented_frames;
        self.sync_game_genie_patches();
        self.load_persisted_slots(&rom_path);
        true
    }

    fn close_rom(&mut self) {
        if let Some(mut emu) = self.emu.take() {
            if self.settings.autosave_sram {
                save_battery_ram(&self.sav_path, &mut emu.bus);
            }
        }
        self.rom_path = None;
        self.undo_snapshot = None;
        self.cheats.clear();
        self.cheats_path = None;
        self.gg_installed.clear();
        self.rewind_states.clear();
        self.rewind_last_presented = self.presented_frames;
        self.drain_audio_queue();
        self.paused = false;
        self.texture = None;
        self.window_title = window_title_for(None);
        self.serial_cursor = 0;
        self.fps_start = Instant::now();
        self.fps_frames = 0;
        self.frame_duration = FRAME_DURATION;
        self.next_frame = Instant::now() + self.frame_duration;
    }

    fn title_with_fps(&self) -> String {
        if self.settings.show_fps == ShowFps::Window && self.emu.is_some() {
            format!("{} - {:.0} fps", self.window_title, self.fps_value)
        } else {
            self.window_title.clone()
        }
    }

    fn restore_snapshot(&mut self, mut snapshot: Emulation) {
        install_input_poller(
            &mut snapshot.bus,
            &self.focused,
            &self.key_snap,
            &self.input_bindings_shared,
            &self.gamepad_hub.state,
        );
        snapshot.bus.set_allow_opposites(self.settings.allow_opposites);
        snapshot.bus.set_watchpoints(self.settings.watchpoints.clone());
        snapshot.bus.set_apu_highpass_mode(self.settings.hp_filter);
        snapshot
            .bus
            .set_apu_interference_volume(self.settings.interference_volume as f32 / 100.0);
        if let Some((_, _, sample_rate)) = &self.audio {
            snapshot.bus.set_apu_sample_rate(*sample_rate);
        }
        self.drain_audio_queue();
        snapshot.bus.take_frame_ready();
        let _ = snapshot.bus.take_audio_samples();
        self.serial_cursor = snapshot.bus.serial_output().len();
        let frame_duration = frame_duration_for_clock(snapshot.bus.clock_hz());
        let (disp_w, disp_h) = display_size(snapshot.bus.is_sgb(), self.settings.sgb_border);
        let sgb_mode = snapshot.bus.is_sgb();
        self.emu = Some(snapshot);
        self.rewind_states.clear();
        self.rewind_last_presented = self.presented_frames;
        self.frame_duration = frame_duration;
        if (disp_w, disp_h) != (self.disp_w, self.disp_h) {
            self.disp_w = disp_w;
            self.disp_h = disp_h;
            self.rgba = vec![0; disp_w * disp_h * 4];
        }
        if sgb_mode && self.sgb_frame.len() != 256 * 224 {
            self.sgb_frame = vec![0; 256 * 224];
        }
        self.blend_ready = false;
        self.video_dirty = true;
        self.paused = false;
        self.texture = None;
        self.fps_start = Instant::now();
        self.fps_frames = 0;
        self.next_frame = Instant::now() + self.frame_duration;
    }

    fn quick_save(&mut self) {
        let (Some(path), Some(snapshot)) = (self.rom_path.clone(), self.emu.clone()) else {
            return;
        };
        self.save_states
            .entry(path)
            .or_insert_with(SaveStates::new)
            .quick = Some(snapshot);
    }

    fn quick_load(&mut self) {
        let Some(path) = self.rom_path.clone() else {
            return;
        };
        let Some(current) = self.emu.clone() else {
            return;
        };
        let Some(snapshot) = self
            .save_states
            .get(&path)
            .and_then(|states| states.quick.clone())
        else {
            return;
        };
        self.undo_snapshot = Some((path, current));
        self.restore_snapshot(snapshot);
    }

    fn save_slot(&mut self, index: usize) {
        let (Some(path), Some(snapshot)) = (self.rom_path.clone(), self.emu.clone()) else {
            return;
        };
        let bytes = snapshot.bus.snapshot_bytes(&snapshot.cpu);
        let states = self.save_states.entry(path.clone()).or_insert_with(SaveStates::new);
        if let Some(slot) = states.slots.get_mut(index) {
            *slot = Some(snapshot);
        }
        save_slot_file(&path, index, &bytes, &self.settings.savestates_directory);
    }

    fn load_slot(&mut self, index: usize) {
        let Some(path) = self.rom_path.clone() else {
            return;
        };
        let Some(current) = self.emu.clone() else {
            return;
        };
        let snapshot = match self
            .save_states
            .get(&path)
            .and_then(|states| states.slots.get(index).cloned())
            .flatten()
        {
            Some(snapshot) => snapshot,
            None => {
                let Ok(bytes) =
                    fs::read(slot_path(&path, index, &self.settings.savestates_directory))
                else {
                    return;
                };
                let mut candidate = current.clone();
                if !candidate.bus.restore_snapshot_bytes(&mut candidate.cpu, &bytes) {
                    return;
                }
                candidate
            }
        };
        self.undo_snapshot = Some((path, current));
        self.restore_snapshot(snapshot);
    }

    fn load_persisted_slots(&mut self, rom_path: &std::path::Path) {
        let Some(template) = self.emu.clone() else {
            return;
        };
        let savestates_directory = self.settings.savestates_directory.clone();
        let states = self
            .save_states
            .entry(rom_path.to_path_buf())
            .or_insert_with(SaveStates::new);
        for i in 0..9 {
            let Ok(bytes) = fs::read(slot_path(rom_path, i, &savestates_directory)) else {
                continue;
            };
            let mut candidate = template.clone();
            if candidate.bus.restore_snapshot_bytes(&mut candidate.cpu, &bytes) {
                states.slots[i] = Some(candidate);
            }
        }
    }

    fn undo_last_load(&mut self) {
        let Some(path) = self.rom_path.clone() else {
            return;
        };
        let Some(current) = self.emu.clone() else {
            return;
        };
        let Some((undo_path, snapshot)) = self.undo_snapshot.take() else {
            return;
        };
        if undo_path != path {
            self.undo_snapshot = Some((undo_path, snapshot));
            return;
        }
        self.undo_snapshot = Some((path, current));
        self.restore_snapshot(snapshot);
    }

    fn toggle_pause(&mut self) {
        if self.emu.is_none() {
            return;
        }
        self.paused = !self.paused;
        if self.paused {
            if let Some((_, queue, _)) = &self.audio {
                if let Ok(mut q) = queue.lock() {
                    q.clear();
                    q.extend(std::iter::repeat(0.0).take(8192));
                }
            }
        }
    }

    fn reload_current_rom(&mut self) {
        if let Some(path) = self.rom_path.clone() {
            self.load_rom_path(path);
        }
    }

    fn set_console(&mut self, console: ConsoleKind) {
        if self.console_setting == console {
            return;
        }
        self.console_setting = console;
        self.revision_setting = match console {
            ConsoleKind::Dmg => RevisionKind::Dmg,
            ConsoleKind::Sgb => RevisionKind::SgbNtsc,
            ConsoleKind::Cgb => RevisionKind::Cgb,
            ConsoleKind::Agb => RevisionKind::Agb,
            ConsoleKind::Auto => self.revision_setting,
        };
        self.reload_current_rom();
    }

    fn set_revision(&mut self, revision: RevisionKind) {
        if self.revision_setting == revision {
            return;
        }
        self.revision_setting = revision;
        self.reload_current_rom();
    }

    fn drain_audio_queue(&self) {
        if let Some((_, queue, _)) = &self.audio {
            if let Ok(mut q) = queue.lock() {
                q.clear();
            }
        }
    }

    fn process_hotkeys(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if let Some((_, _, deadline, pending_deferred)) = self.hotkey_pending {
            if now > deadline {
                self.hotkey_pending = None;
                if let Some(single) = pending_deferred {
                    self.execute_hotkey(single, ctx);
                }
            }
        }
        let (pressed_id, mods) = ctx.input(|i| {
            let id = if i.key_pressed(egui::Key::Escape) {
                Some("Escape".to_owned())
            } else {
                bindable_keys().iter().find_map(|d| {
                    if i.key_pressed(d.key) {
                        Some(d.id.clone())
                    } else {
                        None
                    }
                })
            };
            (id, (i.modifiers.ctrl, i.modifiers.alt, i.modifiers.shift))
        });
        let Some(id) = pressed_id else {
            return;
        };
        let (ctrl, alt, shift) = mods;
        let step_matches = |step: &HotkeyStep| -> bool {
            step.key == id
                && (!step.ctrl || ctrl)
                && (!step.alt || alt)
                && (!step.shift || shift)
        };
        let mut deferred_single: Option<usize> = None;
        if let Some((action, step_idx, _deadline, pending_deferred)) = self.hotkey_pending.take()
        {
            let binding = self
                .settings
                .hotkeys
                .get(action)
                .cloned()
                .unwrap_or_default();
            let mut handled = false;
            if is_grouped_hotkey(action) {
                if let Ok(digit) = id.parse::<usize>() {
                    if grouped_digit_valid(action, digit) {
                        self.execute_grouped_hotkey(action, digit, ctx);
                        handled = true;
                    }
                }
            }
            if !handled && binding.get(step_idx).map_or(false, |s| step_matches(s)) {
                if step_idx + 1 >= binding.len() {
                    self.execute_hotkey(action, ctx);
                } else {
                    self.hotkey_pending = Some((
                        action,
                        step_idx + 1,
                        now + Duration::from_secs(1),
                        pending_deferred,
                    ));
                }
                handled = true;
            }
            if handled {
                return;
            }
            deferred_single = pending_deferred;
        }
        if let Some(single) = deferred_single {
            let single_binding = self
                .settings
                .hotkeys
                .get(single)
                .cloned()
                .unwrap_or_default();
            let repeats_single = single_binding
                .first()
                .map_or(false, |s| step_matches(s));
            self.execute_hotkey(single, ctx);
            if repeats_single {
                return;
            }
        }
        let bindings = self.settings.hotkeys.clone();
        let mut first_single: Option<usize> = None;
        let mut first_grouped: Option<usize> = None;
        let mut first_multi: Option<usize> = None;
        for (action, binding) in bindings.iter().enumerate() {
            let Some(first) = binding.first() else {
                continue;
            };
            if !step_matches(first) {
                continue;
            }
            if is_grouped_hotkey(action) {
                if first_grouped.is_none() {
                    first_grouped = Some(action);
                }
            } else if binding.len() == 1 {
                if first_single.is_none() {
                    first_single = Some(action);
                }
            } else if first_multi.is_none() {
                first_multi = Some(action);
            }
        }
        if let Some(grouped) = first_grouped {
            let wait = if first_single.is_some() {
                Duration::from_millis(800)
            } else {
                Duration::from_secs(1)
            };
            self.hotkey_pending = Some((grouped, 1, now + wait, first_single));
            return;
        }
        if let Some(multi) = first_multi {
            let wait = if first_single.is_some() {
                Duration::from_millis(800)
            } else {
                Duration::from_secs(1)
            };
            self.hotkey_pending = Some((multi, 1, now + wait, first_single));
            return;
        }
        if let Some(single) = first_single {
            self.execute_hotkey(single, ctx);
        }
    }

    fn execute_grouped_hotkey(&mut self, action: usize, digit: usize, ctx: &egui::Context) {
        match action {
            2 => {
                if let Some(path) = self.recent_roms.get(digit).cloned() {
                    if self.load_rom_path(path.clone()) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                            self.window_title.clone(),
                        ));
                    } else {
                        self.recent_roms.retain(|p| p != &path);
                        save_recent_roms(&self.recent_roms);
                    }
                }
            }
            5 => self.save_slot(digit - 1),
            6 => self.load_slot(digit - 1),
            _ => {}
        }
    }

    fn execute_hotkey(&mut self, action: usize, ctx: &egui::Context) {
        match action {
            0 => {
                if self.open_rom() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                        self.window_title.clone(),
                    ));
                }
            }
            1 => {
                self.close_rom();
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                    self.window_title.clone(),
                ));
            }
            3 => self.quick_save(),
            4 => self.quick_load(),
            7 => self.undo_last_load(),
            8 => self.save_screenshot_dialog(),
            9 => {
                self.exit_requested = true;
            }
            10 => self.toggle_pause(),
            11 => {
                self.reload_current_rom();
                if self.emu.is_some() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                        self.window_title.clone(),
                    ));
                }
            }
            12 => {
                let order = [
                    ConsoleKind::Auto,
                    ConsoleKind::Dmg,
                    ConsoleKind::Sgb,
                    ConsoleKind::Cgb,
                    ConsoleKind::Agb,
                ];
                let cur = order.iter().position(|&k| k == self.console_setting).unwrap_or(0);
                self.set_console(order[(cur + 1) % order.len()]);
                if self.emu.is_some() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                        self.window_title.clone(),
                    ));
                }
            }
            13 => {
                let revisions: &[RevisionKind] = match self.console_setting {
                    ConsoleKind::Dmg => &[RevisionKind::Dmg0, RevisionKind::Dmg, RevisionKind::Mgb],
                    ConsoleKind::Sgb => &[
                        RevisionKind::SgbNtsc,
                        RevisionKind::SgbPal,
                        RevisionKind::Sgb2,
                    ],
                    ConsoleKind::Cgb => &[
                        RevisionKind::Cgb0,
                        RevisionKind::CgbA,
                        RevisionKind::CgbB,
                        RevisionKind::Cgb,
                        RevisionKind::CgbD,
                        RevisionKind::CgbE,
                    ],
                    ConsoleKind::Agb => &[RevisionKind::Agb0, RevisionKind::Agb],
                    ConsoleKind::Auto => &[],
                };
                if !revisions.is_empty() {
                    let cur = revisions
                        .iter()
                        .position(|&r| r == self.revision_setting)
                        .unwrap_or(0);
                    self.set_revision(revisions[(cur + 1) % revisions.len()]);
                    if self.emu.is_some() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                            self.window_title.clone(),
                        ));
                    }
                }
            }
            14 => {
                self.settings.show_fps = match self.settings.show_fps {
                    ShowFps::Off => ShowFps::Window,
                    ShowFps::Window => ShowFps::Overlay,
                    ShowFps::Overlay => ShowFps::Off,
                };
                save_settings(&self.settings);
                let title = if self.settings.show_fps == ShowFps::Window && self.emu.is_some() {
                    format!("{} - {:.0} fps", self.window_title, self.fps_value)
                } else {
                    self.window_title.clone()
                };
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
            }
            15 => {
                self.settings.fps_overlay_position = match self.settings.fps_overlay_position {
                    FpsOverlayPosition::TopLeft => FpsOverlayPosition::TopRight,
                    FpsOverlayPosition::TopRight => FpsOverlayPosition::BottomRight,
                    FpsOverlayPosition::BottomRight => FpsOverlayPosition::BottomLeft,
                    FpsOverlayPosition::BottomLeft => FpsOverlayPosition::TopLeft,
                };
                save_settings(&self.settings);
            }
            16 => {
                self.settings.fullscreen = !self.settings.fullscreen;
                save_settings(&self.settings);
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(
                    self.settings.fullscreen,
                ));
            }
            17 => {
                self.paused = true;
                self.debug_step_frame();
            }
            18 => {
                let next = SPEED_PRESETS
                    .iter()
                    .copied()
                    .find(|&s| s > self.settings.speed_percent)
                    .unwrap_or(SPEED_PRESETS[0]);
                self.settings.speed_percent = next;
                save_settings(&self.settings);
            }
            _ => {}
        }
    }

    fn save_cheats_sidecar(&self) {
        if let Some(path) = self.cheats_path.clone() {
            let cheats = self.cheats.clone();
            save_cheat_file(&path, &cheats);
        }
    }

    fn run_debug_search(&mut self) {
        self.debug_search_results.clear();
        let unknown = self.debug_search_unknown;
        let value_opt: Option<u8> = if unknown {
            None
        } else {
            match u8::from_str_radix(
                self.debug_search_text.trim().trim_start_matches("0x"),
                16,
            ) {
                Ok(v) => Some(v),
                Err(_) => return,
            }
        };
        let current_wram_bank = self.debug_wram_bank;
        let Some(emu) = &self.emu else {
            return;
        };
        let bus = &emu.bus;
        let push_result = |label: String,
                           ty: u8,
                           addr: u16,
                           val: u8,
                           bank: u8,
                           kind: u8,
                           results: &mut Vec<DebugSearchResult>| {
            let code = format!(
                "{:02X}{:02X}{:02X}{:02X}",
                ty,
                val,
                addr & 0xFF,
                (addr >> 8) & 0xFF
            );
            results.push(DebugSearchResult {
                label,
                code,
                addr,
                value: val,
                bank,
                kind,
            });
        };
        for addr in 0xC000..0xD000u16 {
            let current = bus.debug_read(addr, 0, 0, 1, 0);
            if unknown || Some(current) == value_opt {
                push_result(
                    format!("{:04X} WRAM", addr),
                    0x01,
                    addr,
                    current,
                    0,
                    0,
                    &mut self.debug_search_results,
                );
                if !unknown && self.debug_search_results.len() >= 256 {
                    return;
                }
            }
        }
        let wram_banks: Vec<u8> = if unknown {
            vec![if current_wram_bank == 0 {
                1
            } else {
                current_wram_bank
            }]
        } else {
            (1..=7u8).collect()
        };
        for bank in wram_banks {
            for addr in 0xD000..0xE000u16 {
                let current = bus.debug_read(addr, 0, 0, bank, 0);
                if unknown || Some(current) == value_opt {
                    push_result(
                        format!("{:04X} WRAM bank {}", addr, bank),
                        0x90 | bank,
                        addr,
                        current,
                        bank,
                        0,
                        &mut self.debug_search_results,
                    );
                    if !unknown && self.debug_search_results.len() >= 256 {
                        return;
                    }
                }
            }
        }
        let sram_banks = (bus.cartridge_ram().len() / 0x2000).max(1);
        let sram_count = if unknown { 1 } else { sram_banks };
        for bank in 0..sram_count {
            let ty = if bank == 0 { 0x01 } else { 0x80 | bank as u8 };
            for addr in 0xA000..0xC000u16 {
                let current = bus.debug_read(addr, 0, 0, 1, bank);
                if unknown || Some(current) == value_opt {
                    push_result(
                        format!("{:04X} SRAM bank {}", addr, bank),
                        ty,
                        addr,
                        current,
                        bank as u8,
                        1,
                        &mut self.debug_search_results,
                    );
                    if !unknown && self.debug_search_results.len() >= 256 {
                        return;
                    }
                }
            }
        }
    }

    fn filter_debug_search(&mut self, changed: bool) {
        let Some(emu) = &self.emu else {
            return;
        };
        let bus = &emu.bus;
        self.debug_search_results.retain(|result| {
            let current = if result.kind == 0 {
                bus.debug_read(result.addr, 0, 0, result.bank, 0)
            } else {
                bus.debug_read(result.addr, 0, 0, 1, result.bank as usize)
            };
            (current != result.value) == changed
        });
    }

    fn debug_step_frame(&mut self) {
        if let Some(emu) = &mut self.emu {
            step_frame(&mut emu.cpu, &mut emu.bus, &mut self.serial_cursor);
            self.presented_frames += 1;
            self.video_dirty = true;
        }
    }

    fn debug_step_instruction(&mut self) {
        if let Some(emu) = &mut self.emu {
            if self.trace_on {
                let pc = emu.cpu.pc;
                let read = |a: u16| {
                    emu.bus.debug_read(
                        a,
                        self.debug_rom_bank,
                        self.debug_vram_bank,
                        self.debug_wram_bank,
                        self.debug_sram_bank,
                    )
                };
                let (text, len) = accugb::disasm::disassemble_one(pc, &read);
                let mut bytes_hex = String::new();
                for i in 0..len as u16 {
                    bytes_hex.push_str(&format!("{:02X} ", read(pc.wrapping_add(i))));
                }
                self.trace_lines
                    .push_back(format!("{:04X} {:<11} {}", pc, bytes_hex, text));
                while self.trace_lines.len() > 1000 {
                    self.trace_lines.pop_front();
                }
            }
            emu.cpu.step(&mut emu.bus);
            self.video_dirty = true;
        }
    }

    fn sync_game_genie_patches(&mut self) {
        let mut desired: Vec<(u16, u8, Option<u8>)> = Vec::new();
        for entry in &self.cheats {
            if entry.enabled {
                if let Some(ParsedCheat::RomPatch { addr, value, check }) =
                    parse_cheat(&entry.code)
                {
                    desired.push((addr, value, check));
                }
            }
        }
        if desired == self.gg_installed {
            return;
        }
        self.gg_installed = desired.clone();
        if let Some(emu) = &mut self.emu {
            emu.bus.set_rom_patches(desired);
        }
    }

    fn sync_input_bindings(&self) {
        if let Ok(mut b) = self.input_bindings_shared.lock() {
            *b = self.settings.input.clone();
        }
    }

    fn link_disconnect(&mut self) {
        if let Some(ep) = &self.link_endpoint {
            ep.stop.store(true, Ordering::Relaxed);
        }
        if let Some(emu) = &mut self.emu {
            emu.bus.set_link(None);
        }
        if let Some(handle) = self.link_thread.take() {
            let _ = handle.join();
        }
        self.link_endpoint = None;
        if let Ok(mut s) = self.link_status.lock() {
            *s = "Disconnected".to_owned();
        }
    }

    fn link_start(&mut self, listen: bool) {
        self.link_disconnect();
        let ip = self.settings.link_ip.clone();
        let port: u16 = self.settings.link_port.trim().parse().unwrap_or(6789);
        let (endpoint, rx) = accugb::bus::LinkEndpoint::channel();
        let status = std::sync::Arc::clone(&self.link_status);
        {
            let mut s = status.lock().unwrap();
            *s = if listen {
                "Listening...".to_owned()
            } else {
                "Connecting...".to_owned()
            };
        }
        let endpoint_for_thread = std::sync::Arc::clone(&endpoint);
        self.link_thread = Some(std::thread::spawn(move || {
            let stream = if listen {
                let listener = match std::net::TcpListener::bind((ip.as_str(), port)) {
                    Ok(l) => l,
                    Err(e) => {
                        *status.lock().unwrap() = format!("Bind failed: {e}");
                        return;
                    }
                };
                let _ = listener.set_nonblocking(true);
                loop {
                    if endpoint_for_thread.stop.load(Ordering::Relaxed) {
                        return;
                    }
                    match listener.accept() {
                        Ok((s, _)) => break s,
                        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(std::time::Duration::from_millis(10));
                        }
                        Err(e) => {
                            *status.lock().unwrap() = format!("Accept failed: {e}");
                            return;
                        }
                    }
                }
            } else {
                match std::net::TcpStream::connect((ip.as_str(), port)) {
                    Ok(s) => s,
                    Err(e) => {
                        *status.lock().unwrap() = format!("Connect failed: {e}");
                        return;
                    }
                }
            };
            *status.lock().unwrap() = "Connected".to_owned();
            let socket_thread =
                accugb::bus::spawn_link_socket(stream, endpoint_for_thread.clone(), rx);
            while !endpoint_for_thread.stop.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let _ = socket_thread.join();
            *status.lock().unwrap() = "Disconnected".to_owned();
        }));
        self.link_endpoint = Some(std::sync::Arc::clone(&endpoint));
        if let Some(emu) = &mut self.emu {
            emu.bus.set_link(Some(endpoint));
        }
    }

    fn bess_model_id(&self) -> [u8; 4] {
        let Some(emu) = &self.emu else {
            return *b"GD  ";
        };
        if emu.bus.is_sgb() {
            match self.revision_setting {
                RevisionKind::Sgb2 => *b"S2  ",
                RevisionKind::SgbPal => *b"SP  ",
                _ => *b"SN  ",
            }
        } else if emu.bus.is_cgb() || emu.bus.is_compat() {
            match self.revision_setting {
                RevisionKind::Agb | RevisionKind::Agb0 => *b"CA  ",
                RevisionKind::Cgb0 => *b"CC0 ",
                RevisionKind::CgbA => *b"CCA ",
                RevisionKind::CgbB => *b"CCB ",
                RevisionKind::CgbD => *b"CCD ",
                RevisionKind::CgbE => *b"CCE ",
                _ => *b"CC  ",
            }
        } else {
            match self.revision_setting {
                RevisionKind::Mgb => *b"GM  ",
                RevisionKind::Dmg0 => *b"GD0 ",
                _ => *b"GD  ",
            }
        }
    }

    fn save_bess_dialog(&mut self) {
        let Some(emu) = &self.emu else {
            return;
        };
        let model = self.bess_model_id();
        let data = accugb::bess::build_bess(&emu.cpu, &emu.bus, &model);
        let mut dialog = rfd::FileDialog::new()
            .set_title("Save BESS State")
            .add_filter("BESS State", &["bess", "state"]);
        if let Some(rom_path) = &self.rom_path {
            dialog = dialog.set_directory(rom_path.parent().unwrap_or(rom_path.as_path()));
            if let Some(stem) = rom_path.file_stem() {
                dialog = dialog.set_file_name(format!("{}.bess", stem.to_string_lossy()));
            }
        }
        if let Some(path) = dialog.save_file() {
            let _ = fs::write(path, data);
        }
    }

    fn load_bess_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Load BESS State")
            .add_filter("BESS State", &["bess", "state"]);
        if !self.settings.savestates_directory.is_empty() {
            dialog = dialog.set_directory(&self.settings.savestates_directory);
        } else if let Some(rom_path) = &self.rom_path {
            dialog = dialog.set_directory(rom_path.parent().unwrap_or(rom_path.as_path()));
        }
        let Some(path) = dialog.pick_file() else {
            return;
        };
        let Ok(data) = fs::read(&path) else {
            return;
        };
        if let Some(emu) = &mut self.emu {
            if accugb::bess::apply_bess(&mut emu.cpu, &mut emu.bus, &data) {
                self.video_dirty = true;
                self.rewind_states.clear();
                self.rewind_last_presented = self.presented_frames;
            }
        }
    }

    fn save_screenshot_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Save Screenshot")
            .add_filter("PNG Image", &["png"])
            .add_filter("JPEG Image", &["jpg", "jpeg"])
            .add_filter("BMP Image", &["bmp"]);
        if !self.settings.screenshots_directory.is_empty() {
            dialog = dialog.set_directory(&self.settings.screenshots_directory);
        }
        let Some(path) = dialog.save_file() else {
            return;
        };
        let (path, format) = screenshot_path_format(&path);
        let Some(emu) = &mut self.emu else {
            return;
        };
        let width = self.disp_w;
        let height = self.disp_h;
        if emu.bus.is_sgb() || emu.bus.is_cgb() || emu.bus.is_compat() {
            self.video_dirty = true;
            self.blended_frames = self.presented_frames.wrapping_sub(1);
        }
        let mut img = image::RgbImage::new(width as u32, height as u32);
        for y in 0..height {
            for x in 0..width {
                let idx = (y * width + x) * 4;
                if idx + 2 < self.rgba.len() {
                    img.put_pixel(
                        x as u32,
                        y as u32,
                        image::Rgb([self.rgba[idx], self.rgba[idx + 1], self.rgba[idx + 2]]),
                    );
                }
            }
        }
        if let Err(e) = img.save_with_format(&path, format) {
            eprintln!("failed to save screenshot to '{}': {e}", path.display());
        }
    }
}

fn centered_dialog<'a>(
    ctx: &'a egui::Context,
    title: &'a str,
    open: &'a mut bool,
    center: &'a mut bool,
    offset: egui::Vec2,
) -> egui::Window<'a> {
    let mut window = egui::Window::new(title)
        .open(open)
        .pivot(egui::Align2::CENTER_CENTER)
        .resizable(false);
    if *center {
        window = window.current_pos(ctx.content_rect().center() + offset);
        *center = false;
    }
    window
}

fn directory_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    scale: f32,
    pick_file: bool,
) -> bool {
    let mut changed = false;
    ui.label(format!("{label}:"));
    let display = if value.is_empty() {
        "Default".to_owned()
    } else {
        value.clone()
    };
    let font_id = egui::FontId::new(
        BASE_UI_FONT_SIZE * scale,
        egui::FontFamily::Name("early_gameboy".into()),
    );
    let wrap_w = (DIRECTORY_PATH_WIDTH - 2.0 * ui.spacing().button_padding.x - 16.0).max(1.0);
    let galley = ui.fonts_mut(|fonts| {
        fonts.layout(display.clone(), font_id, egui::Color32::WHITE, wrap_w)
    });
    let button_h =
        (galley.size().y + 2.0 * ui.spacing().button_padding.y).max(ui.spacing().interact_size.y);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(DIRECTORY_PATH_WIDTH, button_h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                if ui
                    .add(
                        egui::Button::new(display)
                            .wrap_mode(egui::TextWrapMode::Wrap)
                            .min_size(egui::vec2(DIRECTORY_PATH_WIDTH, button_h)),
                    )
                    .clicked()
                {
                    let title = if pick_file {
                        format!("Select {label} File")
                    } else {
                        format!("Select {label} Directory")
                    };
                    let dialog = rfd::FileDialog::new().set_title(title);
                    let picked = if pick_file {
                        dialog.pick_file()
                    } else {
                        dialog.pick_folder()
                    };
                    if let Some(path) = picked {
                        *value = path.display().to_string();
                        changed = true;
                    }
                }
            },
        );
        if !value.is_empty() && ui.button("Clear").clicked() {
            value.clear();
            changed = true;
        }
    });
    changed
}

fn settings_row(
    ui: &mut egui::Ui,
    label: &str,
    scale: f32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let font_id = egui::FontId::new(
        BASE_UI_FONT_SIZE * scale,
        egui::FontFamily::Name("early_gameboy".into()),
    );
    let text_size = ui
        .fonts_mut(|fonts| fonts.layout_no_wrap(label.to_owned(), font_id, egui::Color32::WHITE))
        .size();
    let column_w = SETTINGS_LABEL_WIDTH * scale;
    let row_w = column_w + SETTINGS_ROW_GAP * scale + SETTINGS_FIELD_WIDTH * scale;
    let row_h =
        (text_size.y + 2.0 * ui.spacing().button_padding.y).max(ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(
        egui::vec2(row_w, row_h),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = SETTINGS_ROW_GAP * scale;
            ui.allocate_ui_with_layout(
                egui::vec2(column_w, row_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let _ = ui.add(egui::Label::new(label).wrap_mode(egui::TextWrapMode::Wrap));
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                add_contents(ui);
            });
        },
    );
}

fn mix_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    egui::Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

fn square_visuals(theme: ThemeKind) -> egui::Visuals {
    let mut visuals = match theme.palette() {
        None => match theme {
            ThemeKind::Dark => egui::Visuals::dark(),
            ThemeKind::Light => egui::Visuals::light(),
            _ => unreachable!(),
        },
        Some((base_dark, shell)) => {
            let mut visuals = if base_dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            };
            let towards = if base_dark {
                egui::Color32::WHITE
            } else {
                egui::Color32::BLACK
            };
            let intensity: f32 = match theme {
                ThemeKind::GbWhite | ThemeKind::GbBlack => 1.6,
                _ => 1.0,
            };
            visuals.panel_fill = shell;
            visuals.window_fill = mix_color(
                shell,
                egui::Color32::WHITE,
                ((if base_dark { 0.10 } else { 0.30 }) * intensity).min(0.7),
            );
            visuals.extreme_bg_color = mix_color(
                shell,
                if base_dark {
                    egui::Color32::BLACK
                } else {
                    egui::Color32::WHITE
                },
                if base_dark { 0.35 } else { 0.55 },
            );
            visuals.faint_bg_color = mix_color(shell, towards, 0.06 * intensity);
            for (state, t) in [
                (&mut visuals.widgets.noninteractive, 0.04),
                (&mut visuals.widgets.inactive, 0.10),
                (&mut visuals.widgets.hovered, 0.18),
                (&mut visuals.widgets.active, 0.24),
                (&mut visuals.widgets.open, 0.20),
            ] {
                state.weak_bg_fill = mix_color(shell, towards, (t * intensity).min(0.85));
                state.bg_fill = mix_color(shell, towards, ((t + 0.08) * intensity).min(0.9));
            }
            visuals.selection.bg_fill = mix_color(
                shell,
                towards,
                ((if base_dark { 0.25 } else { 0.18 }) * intensity).min(0.6),
            );
            visuals.selection.stroke = egui::Stroke::new(
                1.0,
                if base_dark {
                    egui::Color32::WHITE
                } else {
                    egui::Color32::BLACK
                },
            );
            visuals.hyperlink_color = mix_color(shell, towards, 0.45);
            visuals
        }
    };
    let base_dark = match theme.palette() {
        Some((dark, _)) => dark,
        None => theme == ThemeKind::Dark,
    };
    let ink = if base_dark {
        egui::Color32::from_rgb(245, 245, 245)
    } else {
        egui::Color32::from_rgb(20, 20, 20)
    };
    visuals.menu_corner_radius = egui::CornerRadius::ZERO;
    for state in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        state.corner_radius = egui::CornerRadius::ZERO;
        state.fg_stroke.color = ink;
    }
    visuals
}

// ui main thread!
impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let prof_tick_start = Instant::now();
        if self.prof_on {
            self.prof_period_ns += prof_tick_start
                .duration_since(self.prof_prev_tick)
                .as_nanos();
            self.prof_prev_tick = prof_tick_start;
        }
        ctx.set_visuals(square_visuals(self.settings.theme));
        let screen_width = ctx.content_rect().width();
        let desired_font_size =
            (BASE_UI_FONT_SIZE * screen_width / BASE_WINDOW_WIDTH).clamp(8.0, 20.0);
        let desired_font_size = (desired_font_size * 2.0).round() / 2.0;
        if (desired_font_size - self.ui_font_size).abs() > 0.01 {
            self.ui_font_size = desired_font_size;
            let font_id = egui::FontId::new(
                desired_font_size,
                egui::FontFamily::Name("early_gameboy".into()),
            );
            ctx.all_styles_mut(|style| {
                style.override_font_id = Some(font_id.clone());
                style
                    .text_styles
                    .insert(egui::TextStyle::Button, font_id.clone());
            });
        }
        let focused_now = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        self.focused.store(focused_now, Ordering::Relaxed);
        let all_bindings = self
            .input_bindings_shared
            .lock()
            .map(|b| (*b).clone())
            .unwrap_or_else(|_| default_input_bindings());
        let p1_keys: [Option<egui::Key>; 8] =
            std::array::from_fn(|i| egui_key_for_id(&all_bindings[0][i]));
        ctx.input(|i| {
            let down = |k: Option<egui::Key>| k.map_or(false, |key| i.keys_down.contains(&key));
            let vals = [
                down(p1_keys[3]),
                down(p1_keys[2]),
                down(p1_keys[0]),
                down(p1_keys[1]),
                down(p1_keys[4]),
                down(p1_keys[5]),
                down(p1_keys[6]),
                down(p1_keys[7]),
            ];
            for (slot, v) in self.key_snap.iter().zip(vals) {
                slot.store(v, Ordering::Relaxed);
            }
        });
        let mut tilt_x = (self.key_snap[0].load(Ordering::Relaxed) as i32
            - self.key_snap[1].load(Ordering::Relaxed) as i32) as f32;
        let mut tilt_y = (self.key_snap[3].load(Ordering::Relaxed) as i32
            - self.key_snap[2].load(Ordering::Relaxed) as i32) as f32;
        if let Ok(g) = self.gamepad_hub.state.lock() {
            if g[0].present {
                if g[0].stick_x.abs() > 0.1 {
                    tilt_x = g[0].stick_x;
                } else {
                    tilt_x = (tilt_x
                        + (g[0].buttons[0] as i32 - g[0].buttons[1] as i32) as f32)
                        .clamp(-1.0, 1.0);
                }
                if g[0].stick_y.abs() > 0.1 {
                    tilt_y = -g[0].stick_y;
                } else {
                    tilt_y = (tilt_y
                        + (g[0].buttons[3] as i32 - g[0].buttons[2] as i32) as f32)
                        .clamp(-1.0, 1.0);
                }
            }
        }
        if self.settings.mouse_tilt {
            if let Some(rect) = self.emu_image_rect {
            if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
                if rect.contains(pos) {
                    let center = rect.center();
                    tilt_x =
                        ((pos.x - center.x) / (rect.width() * 0.5).max(1.0)).clamp(-1.0, 1.0);
                    tilt_y =
                        ((pos.y - center.y) / (rect.height() * 0.5).max(1.0)).clamp(-1.0, 1.0);
                }
            }
            }
        }
        if let Some(emu) = &mut self.emu {
            emu.bus.set_accelerometer_values(tilt_x, tilt_y);
        }
        let rumble_on = self.emu.as_ref().map_or(false, |emu| emu.bus.rumble_on());
        if let Ok(mut r) = self.gamepad_hub.rumble.lock() {
            r[0] = rumble_on;
        }
        let mut extra_players: [[bool; 8]; 3] = [[false; 8]; 3];
        ctx.input(|i| {
            for (slot, player_bindings) in extra_players
                .iter_mut()
                .zip(all_bindings.iter().skip(1))
            {
                for (ui_idx, id) in player_bindings.iter().enumerate() {
                    if let Some(key) = egui_key_for_id(id) {
                        if i.keys_down.contains(&key) {
                            slot[STATES_FROM_UI[ui_idx]] = true;
                        }
                    }
                }
            }
        });
        if let Ok(g) = self.gamepad_hub.state.lock() {
            for (i, states) in extra_players.iter_mut().enumerate() {
                for b in 0..8 {
                    states[b] |= g[i + 1].buttons[b];
                }
            }
        }
        if let Some(emu) = &mut self.emu {
            for (i, states) in extra_players.iter().enumerate() {
                emu.bus.set_player_buttons(i + 1, *states);
            }
        }
        if let Some(emu) = &mut self.emu {
            if emu.bus.workboy_enabled() != self.settings.workboy {
                emu.bus.set_workboy_enabled(self.settings.workboy);
            }
            if self.settings.workboy && emu.bus.workboy_enabled() {
                let keys: Vec<u8> = ctx.input(|i| {
                    let mut out = Vec::new();
                    for ev in &i.events {
                        match ev {
                            egui::Event::Text(s) => {
                                for ch in s.chars() {
                                    if let Some(c) = accugb::workboy::key_code_for_char(ch) {
                                        out.push(c);
                                    }
                                }
                            }
                            egui::Event::Key {
                                key, pressed: true, ..
                            } => {
                                let code = match key {
                                    egui::Key::Escape => Some(10u8),
                                    egui::Key::Backspace => Some(11),
                                    egui::Key::Enter => Some(38),
                                    egui::Key::ArrowUp => Some(54),
                                    egui::Key::ArrowDown => Some(55),
                                    egui::Key::ArrowLeft => Some(13),
                                    egui::Key::ArrowRight => Some(56),
                                    egui::Key::Space => Some(52),
                                    _ => None,
                                };
                                if let Some(c) = code {
                                    out.push(c);
                                }
                            }
                            _ => {}
                        }
                    }
                    out
                });
                for k in keys {
                    emu.bus.workboy_set_key(k);
                }
            }
        }
        if let Some(emu) = &mut self.emu {
            if emu.bus.is_pocket_camera() {
                match self.settings.camera_source {
                    CameraSource::Synthetic => {
                        emu.bus.set_camera_frame(Vec::new());
                    }
                    CameraSource::Image => {
                        let path = self.settings.camera_image.clone();
                        if !path.is_empty() {
                            let stale = match &self.camera_image_cache {
                                Some((p, _)) => *p != path,
                                None => true,
                            };
                            if stale {
                                self.camera_image_cache = load_camera_image(&path);
                            }
                            if let Some((_, frame)) = &self.camera_image_cache {
                                let frame = frame.clone();
                                emu.bus.set_camera_frame(frame);
                            }
                        }
                    }
                    CameraSource::Webcam => {
                        if self.camera_rx.is_none() {
                            self.camera_rx = spawn_camera_thread();
                        }
                        if let Some(rx) = &self.camera_rx {
                            if let Ok(frame) = rx.try_recv() {
                                emu.bus.set_camera_frame(frame);
                            }
                        }
                    }
                }
            }
        }
        let mut skip_hotkeys = false;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.input_listening.is_some() {
                self.input_listening = None;
                skip_hotkeys = true;
            } else if self.hotkey_listening.is_some() {
                self.hotkey_listening = None;
                skip_hotkeys = true;
            } else if self.show_confirm_exit_window {
                self.show_confirm_exit_window = false;
                skip_hotkeys = true;
            }
        }
        let was_listening = self.input_listening.is_some() || self.hotkey_listening.is_some();
        if let Some(action) = self.hotkey_listening {
            if !skip_hotkeys {
                let mut chosen: Option<HotkeyStep> = None;
                ctx.input(|i| {
                    for def in bindable_keys().iter() {
                        if i.key_pressed(def.key) {
                            chosen = Some(HotkeyStep {
                                ctrl: i.modifiers.ctrl,
                                alt: i.modifiers.alt,
                                shift: i.modifiers.shift,
                                key: def.id.clone(),
                            });
                        }
                    }
                });
                if let Some(step) = chosen {
                    if action < self.settings.hotkeys.len() {
                        self.settings.hotkeys[action] = vec![step];
                    }
                    save_settings(&self.settings);
                    self.hotkey_listening = None;
                }
            }
        }
        if !skip_hotkeys && !was_listening {
            self.process_hotkeys(&ctx);
        }
        if let Some((player, action)) = self.input_listening {
            let mut chosen: Option<&'static str> = None;
            ctx.input(|i| {
                for def in bindable_keys().iter() {
                    if i.key_pressed(def.key) {
                        chosen = Some(def.id.as_str());
                    }
                }
            });
            if let Some(id) = chosen {
                self.settings.input[player][action] = id.to_owned();
                self.sync_input_bindings();
                save_settings(&self.settings);
                self.input_listening = None;
            }
        }
        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested || self.exit_requested {
            self.exit_requested = false;
            if self.exit_confirmed {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if self.settings.confirm_on_exit {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if !self.show_confirm_exit_window {
                    self.show_confirm_exit_window = true;
                    self.center_confirm_exit_window = true;
                }
            } else if !close_requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        let dropped_path = ctx.input(|i| {
            i.raw.dropped_files
                .first()
                .and_then(|f| f.path.clone())
        });
        if let Some(path) = dropped_path {
            self.load_rom_path(path);
        }

        let now = Instant::now();
        let effective_frame_duration = Duration::from_nanos(
            (self.frame_duration.as_nanos() * 100
                / self.settings.speed_percent.max(1) as u128) as u64,
        );
        let max_catchup =
            MAX_CATCHUP_FRAMES.max(self.settings.speed_percent / 100 * 8);
        let (frames_to_run, next_frame, resynced) = schedule_frames(
            self.next_frame,
            now,
            effective_frame_duration,
            max_catchup,
        );
        self.next_frame = next_frame;
        if self.prof_on && resynced {
            self.prof_resyncs += 1;
        }
        let effective_paused = self.paused
            || (self.settings.pause_on_lost_focus && !focused_now && self.emu.is_some());
        let mut frames_run = if self.emu.is_some() && !effective_paused {
            frames_to_run
        } else {
            0
        };
        if !effective_paused {
            if let Some(emu) = &mut self.emu {
                let prof_emu_t0 = Instant::now();
                let mut scheduled = frames_to_run;
                let mut ran = 0u32;
                let emu_budget = Duration::from_millis(12) + effective_frame_duration * 2;
                let mut timeboxed = false;
                while ran < max_catchup {
                    if ran >= scheduled && Instant::now() < self.next_frame {
                        break;
                    }
                    if ran > 0 && prof_emu_t0.elapsed() > emu_budget {
                        timeboxed = true;
                        break;
                    }
                    let frame_start_m = emu.bus.m_cycles();
                    let mut hit_breakpoint = false;
                    let mut hit_watchpoint = false;
                    while !emu.bus.take_frame_ready()
                        && (emu.bus.m_cycles() - frame_start_m)
                            < 17_556 * 4 / emu.bus.cycles_per_m() as u64
                    {
                        if self.breakpoint_skip_once {
                            self.breakpoint_skip_once = false;
                        } else if !self.settings.breakpoints.is_empty()
                            && self.settings.breakpoints.contains(&emu.cpu.pc)
                        {
                            hit_breakpoint = true;
                            break;
                        }
                        if self.trace_on {
                            let pc = emu.cpu.pc;
                            let read = |a: u16| {
                                emu.bus.debug_read(
                                    a,
                                    self.debug_rom_bank,
                                    self.debug_vram_bank,
                                    self.debug_wram_bank,
                                    self.debug_sram_bank,
                                )
                            };
                            let (text, len) =
                                accugb::disasm::disassemble_one(pc, &read);
                            let mut bytes_hex = String::new();
                            for i in 0..len as u16 {
                                bytes_hex.push_str(&format!(
                                    "{:02X} ",
                                    read(pc.wrapping_add(i))
                                ));
                            }
                            self.trace_lines
                                .push_back(format!("{:04X} {:<11} {}", pc, bytes_hex, text));
                            while self.trace_lines.len() > 1000 {
                                self.trace_lines.pop_front();
                            }
                        }
                        emu.cpu.step(&mut emu.bus);
                        if emu.bus.take_watch_hit().is_some() {
                            hit_watchpoint = true;
                            break;
                        }
                    }
                    {
                        let serial = emu.bus.serial_output();
                        if serial.len() > self.serial_cursor {
                            let start = self.serial_cursor;
                            let _ = io::stdout().write_all(&serial[start..]);
                            let _ = io::stdout().flush();
                            self.serial_cursor = serial.len();
                        }
                    }
                    ran += 1;
                    self.presented_frames += 1;
                    if ran > scheduled {
                        self.next_frame += effective_frame_duration;
                        scheduled = ran;
                    }
                    if hit_breakpoint {
                        self.breakpoint_skip_once = true;
                        self.paused = true;
                        break;
                    }
                    if hit_watchpoint {
                        self.paused = true;
                        break;
                    }
                }
                if timeboxed {
                    self.next_frame = Instant::now() + effective_frame_duration;
                }
                frames_run = ran;
                if self.prof_on {
                    self.prof_emu_ns += prof_emu_t0.elapsed().as_nanos();
                }
                for entry in &self.cheats {
                    if !entry.enabled {
                        continue;
                    }
                    match parse_cheat(&entry.code) {
                        Some(ParsedCheat::Write { addr, value }) => {
                            emu.bus.cheat_write(addr, value);
                        }
                        Some(ParsedCheat::WriteSramBank { bank, addr, value }) => {
                            emu.bus.cheat_write_sram(bank, addr, value);
                        }
                        Some(ParsedCheat::WriteWramBank { bank, addr, value }) => {
                            emu.bus.cheat_write_wram(bank, addr, value);
                        }
                        _ => {}
                    }
                }
                if self.settings.autosave_sram {
                    save_battery_ram(&self.sav_path, &mut emu.bus);
                }
                if self.presented_frames != self.rewind_last_presented {
                    let snap = emu.bus.snapshot_bytes(&emu.cpu);
                    self.rewind_states.push_back(snap);
                    while self.rewind_states.len() > 360 {
                        self.rewind_states.pop_front();
                    }
                    self.rewind_last_presented = self.presented_frames;
                }
            }
            self.sync_game_genie_patches();
        }

        let print_jobs = match &mut self.emu {
            Some(emu) => emu.bus.take_print_jobs(),
            None => Vec::new(),
        };
        for job in &print_jobs {
            save_print_job(job, &self.settings);
        }

        let mut new_samples = match &mut self.emu {
            Some(emu) => emu.bus.take_audio_samples(),
            None => Vec::new(),
        };
        if self.settings.audio_enabled && !new_samples.is_empty() {
            let gain = self.settings.volume as f32 / 100.0;
            let depth = self.settings.audio_depth;
            for sample in new_samples.iter_mut() {
                *sample = quantize_sample(*sample * gain, depth);
            }
            new_samples = resample_for_speed(&new_samples, self.settings.speed_percent);
            let audio_sink = self
                .audio
                .as_ref()
                .map(|(_, queue, rate)| (Arc::clone(queue), *rate));
            if let Some((queue, base_rate)) = audio_sink {
                let mut target_rate = None;
                if let Ok(mut q) = queue.lock() {
                    let len = q.len();
                    if len + new_samples.len() > 32_768 {
                        let drop_count = (len + new_samples.len()) - 32_768;
                        q.drain(..drop_count.min(len));
                    }
                    q.extend(new_samples);
                    let target = 8192.0f64;
                    let err = ((target - q.len() as f64) / target).clamp(-1.0, 1.0);
                    target_rate = Some((base_rate as f64 * (1.0 + err * 0.03)) as u64);
                }
                if let (Some(rate), Some(emu)) = (target_rate, &mut self.emu) {
                    emu.bus.set_apu_sample_rate(rate);
                }
            }
        }

        {
            self.fps_frames += frames_run;
            let elapsed = self.fps_start.elapsed();
            if elapsed >= Duration::from_secs(1) {
                if self.emu.is_some() {
                    self.fps_value = self.fps_frames as f32 / elapsed.as_secs_f32();
                    if self.settings.show_fps == ShowFps::Window {
                        let title = self.title_with_fps();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
                    }
                }
                self.fps_start = Instant::now();
                self.fps_frames = 0;
            }
        }
        let remaining = self.next_frame.saturating_duration_since(Instant::now());
        ctx.request_repaint_after(remaining);
        if self.prof_on {
            self.prof_logic_ns += prof_tick_start.elapsed().as_nanos();
            self.prof_ticks += 1;
            if self.prof_last_log.elapsed() >= Duration::from_secs(2) {
                let window_secs = self.prof_last_log.elapsed().as_secs_f64();
                let frames_delta = self.presented_frames - self.prof_prev_presented;
                let win = ctx.content_rect();
                let line = format!(
                    "ticks={} frames={} fps_exec={:.1} resyncs={} win={}x{} period_ms={:.2} emu_ms_per_frame={:.2} logic_ms_per_tick={:.2} rest_ms_per_tick={:.2}\n",
                    self.prof_ticks,
                    frames_delta,
                    frames_delta as f64 / window_secs,
                    self.prof_resyncs,
                    win.width() as i32,
                    win.height() as i32,
                    self.prof_period_ns as f64 / 1e6 / self.prof_ticks.max(1) as f64,
                    self.prof_emu_ns as f64 / 1e6 / frames_delta.max(1) as f64,
                    self.prof_logic_ns as f64 / 1e6 / self.prof_ticks.max(1) as f64,
                    (self.prof_period_ns.saturating_sub(self.prof_logic_ns)) as f64
                        / 1e6
                        / self.prof_ticks.max(1) as f64,
                );
                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(settings_path().with_file_name("accugb_profile.log"))
                {
                    use std::io::Write;
                    let _ = file.write_all(line.as_bytes());
                }
                self.prof_emu_ns = 0;
                self.prof_logic_ns = 0;
                self.prof_period_ns = 0;
                self.prof_ticks = 0;
                self.prof_resyncs = 0;
                self.prof_prev_presented = self.presented_frames;
                self.prof_last_log = Instant::now();
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame_counter = self.frame_counter.wrapping_add(1);
        let ctx = ui.ctx().clone();
        {
            let cart_title = self
                .emu
                .as_ref()
                .map(|emu| emu.bus.cartridge_title())
                .unwrap_or_default();
            let cart_is_sgb = self.emu.as_ref().map_or(false, |emu| emu.bus.is_sgb());
            let key = format!(
                "{:?}|{:?}|{:?}|{:?}|{}|{:?}|{}|{}|{}|{}|{}",
                self.settings.gb_colors,
                self.settings.gb_colors_file,
                self.settings.gbc_lcd_colors,
                self.settings.gbc_lut_file,
                self.settings.borders_directory,
                self.settings.borders,
                self.settings.sgb_border,
                cart_is_sgb,
                cart_title,
                self.disp_w,
                self.disp_h,
            );
            if key != self.video_cache_key {
                self.video_cache_key = key;
                let custom_palette = if self.settings.gb_colors
                    == accugb::video::GbColors::Custom
                {
                    accugb::video::load_gb_custom_palette(&self.settings.gb_colors_file)
                } else {
                    None
                };
                self.gb_palette =
                    accugb::video::gb_palette(self.settings.gb_colors, custom_palette);
                self.gbc_lut = if self.settings.gbc_lcd_colors
                    == accugb::video::GbcLcdColors::CustomLut
                {
                    accugb::video::load_gbc_lut(&self.settings.gbc_lut_file)
                } else {
                    None
                };
                self.custom_border =
                    if cart_is_sgb && self.settings.sgb_border
                        && self.settings.borders == accugb::video::BorderSource::Custom
                    {
                        accugb::video::load_custom_border(
                            &self.settings.borders_directory,
                            &cart_title,
                        )
                    } else {
                        None
                    };
                self.blend_ready = false;
                self.video_dirty = true;
            }
        }
        egui::Panel::top("top_bar")
            .show_separator_line(false)
            .frame(
                egui::Frame::side_top_panel(ui.style())
                    .inner_margin(egui::Margin::symmetric(0, 2)),
            )
            .show(ui, |ui| {
            let has_quick_state = self
                .rom_path
                .as_ref()
                .and_then(|path| self.save_states.get(path))
                .is_some_and(|states| states.quick.is_some());
            let slot_filled: Vec<bool> = self
                .rom_path
                .as_ref()
                .and_then(|path| self.save_states.get(path))
                .map(|states| states.slots.iter().map(|slot| slot.is_some()).collect())
                .unwrap_or_else(|| vec![false; 9]);
            let undo_available = match (&self.rom_path, &self.undo_snapshot) {
                (Some(path), Some((undo_path, _))) => path == undo_path,
                _ => false,
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = MENU_BUTTON_GAP;
                let segment_w = ((ui.available_width()
                    - MENU_BUTTON_GAP * (MENU_LABELS.len() - 1) as f32)
                    .max(0.0))
                    / MENU_LABELS.len() as f32;
                for label in MENU_LABELS {
                    let button = egui::Button::new(label)
                        .min_size(egui::vec2(segment_w, MENU_BUTTON_HEIGHT));
                    let response = ui.add(button);
                    egui::Popup::menu(&response)
                        .width(segment_w)
                        .id(egui::Id::new((
                            "top_menu",
                            label,
                            segment_w.round() as i64,
                        )))
                        .show(|ui| {
                        let item_width = ui.available_width();
                        if label == "FILE" {
                            if ui
                                .add(
                                    egui::Button::new("Open")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                if self.open_rom() {
                                    ui.ctx()
                                        .send_viewport_cmd(egui::ViewportCommand::Title(
                                            self.window_title.clone(),
                                        ));
                                }
                                ui.close();
                            }
                            if ui
                                .add_enabled(
                                    self.emu.is_some(),
                                    egui::Button::new("Close")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.close_rom();
                                ui.ctx()
                                    .send_viewport_cmd(egui::ViewportCommand::Title(
                                        self.window_title.clone(),
                                    ));
                                ui.close();
                            }
                            ui.menu_button("Recent", |ui| {
                                if self.recent_roms.is_empty() {
                                    let _ = ui.add_enabled(
                                        false,
                                        egui::Button::new("No recent ROMs"),
                                    );
                                } else {
                                    let recents = self.recent_roms.clone();
                                    for path in recents {
                                        let label = recent_display_name(&path);
                                        if ui.button(label).clicked() {
                                            if self.load_rom_path(path.clone()) {
                                                ui.ctx().send_viewport_cmd(
                                                    egui::ViewportCommand::Title(
                                                        self.window_title.clone(),
                                                    ),
                                                );
                                                egui::Popup::close_all(ui.ctx());
                                            } else {
                                                self.recent_roms.retain(|p| p != &path);
                                                save_recent_roms(&self.recent_roms);
                                            }
                                        }
                                    }
                                }
                            });
                            if ui
                                .add_enabled(
                                    self.emu.is_some(),
                                    egui::Button::new("Quick Save")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.quick_save();
                                ui.close();
                            }
                            if ui
                                .add_enabled(
                                    has_quick_state,
                                    egui::Button::new("Quick Load")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.quick_load();
                                ui.close();
                            }
                            ui.menu_button("Save State", |ui| {
                                for i in 0..9 {
                                    if ui
                                        .add_enabled(
                                            self.emu.is_some(),
                                            egui::Button::new(format!("Slot {}", i + 1)),
                                        )
                                        .clicked()
                                    {
                                        self.save_slot(i);
                                        egui::Popup::close_all(ui.ctx());
                                    }
                                }
                            });
                            ui.menu_button("Load State", |ui| {
                                for i in 0..9 {
                                    if ui
                                        .add_enabled(
                                            slot_filled[i],
                                            egui::Button::new(format!("Slot {}", i + 1)),
                                        )
                                        .clicked()
                                    {
                                        self.load_slot(i);
                                        egui::Popup::close_all(ui.ctx());
                                    }
                                }
                            });
                            if ui
                                .add_enabled(
                                    undo_available,
                                    egui::Button::new("Undo State")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.undo_last_load();
                                ui.close();
                            }
                            if ui
                                .add_enabled(
                                    self.emu.is_some(),
                                    egui::Button::new("Save BESS State...")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.save_bess_dialog();
                                ui.close();
                            }
                            if ui
                                .add_enabled(
                                    self.emu.is_some(),
                                    egui::Button::new("Load BESS State...")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.load_bess_dialog();
                                ui.close();
                            }
                            if ui
                                .add_enabled(
                                    self.emu.is_some(),
                                    egui::Button::new("Screenshot")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.save_screenshot_dialog();
                                ui.close();
                            }
                            if ui
                                .add(
                                    egui::Button::new("Exit")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.exit_requested = true;
                                ui.close();
                            }
                        }
                        if label == "GB" {
                            if ui
                                .add_enabled(
                                    self.emu.is_some(),
                                    egui::Button::new(if self.paused {
                                        "Resume"
                                    } else {
                                        "Pause"
                                    })
                                    .wrap_mode(egui::TextWrapMode::Wrap)
                                    .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.toggle_pause();
                                ui.close();
                            }
                            if ui
                                .add_enabled(
                                    self.emu.is_some(),
                                    egui::Button::new("Reset")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.reload_current_rom();
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(
                                    self.window_title.clone(),
                                ));
                                ui.close();
                            }
                            ui.menu_button("Console", |ui| {
                                for (kind, name) in [
                                    (ConsoleKind::Auto, "Auto"),
                                    (ConsoleKind::Dmg, "DMG"),
                                    (ConsoleKind::Sgb, "SGB"),
                                    (ConsoleKind::Cgb, "CGB"),
                                    (ConsoleKind::Agb, "AGB"),
                                ] {
                                    if ui
                                        .selectable_label(self.console_setting == kind, name)
                                        .clicked()
                                    {
                                        self.set_console(kind);
                                        if self.emu.is_some() {
                                            ui.ctx().send_viewport_cmd(
                                                egui::ViewportCommand::Title(
                                                    self.window_title.clone(),
                                                ),
                                            );
                                        }
                                        egui::Popup::close_all(ui.ctx());
                                    }
                                }
                            });
                            ui.menu_button("Revision", |ui| {
                                if self.console_setting == ConsoleKind::Auto {
                                    let _ = ui.add_enabled(
                                        false,
                                        egui::Button::new("Auto"),
                                    );
                                } else {
                                    let revisions: &[(RevisionKind, &str)] =
                                        match self.console_setting {
                                            ConsoleKind::Dmg => &[
                                                (RevisionKind::Dmg0, "DMG0"),
                                                (RevisionKind::Dmg, "DMG"),
                                                (RevisionKind::Mgb, "MGB"),
                                            ],
                                            ConsoleKind::Sgb => &[
                                                (RevisionKind::SgbNtsc, "SGB NTSC"),
                                                (RevisionKind::SgbPal, "SGB PAL"),
                                                (RevisionKind::Sgb2, "SGB2"),
                                            ],
                                            ConsoleKind::Cgb => &[
                                                (RevisionKind::Cgb0, "CGB0"),
                                                (RevisionKind::CgbA, "CGB-A"),
                                                (RevisionKind::CgbB, "CGB-B"),
                                                (RevisionKind::Cgb, "CGB-C"),
                                                (RevisionKind::CgbD, "CGB-D"),
                                                (RevisionKind::CgbE, "CGB-E"),
                                            ],
                                            ConsoleKind::Agb => &[
                                                (RevisionKind::Agb0, "AGB0"),
                                                (RevisionKind::Agb, "AGB"),
                                            ],
                                            ConsoleKind::Auto => &[],
                                        };
                                    for &(revision, name) in revisions {
                                        if ui
                                            .selectable_label(
                                                self.revision_setting == revision,
                                                name,
                                            )
                                            .clicked()
                                        {
                                            self.set_revision(revision);
                                            if self.emu.is_some() {
                                                ui.ctx().send_viewport_cmd(
                                                    egui::ViewportCommand::Title(
                                                        self.window_title.clone(),
                                                    ),
                                                );
                                            }
                                            egui::Popup::close_all(ui.ctx());
                                        }
                                    }
                                }
                            });
                        }
                        if label == "TOOLS" {
                            ui.menu_button("Debug", |ui| {
                                if ui.button("Memory Viewer").clicked() {
                                    if let Some(emu) = &self.emu {
                                        self.debug_vram_bank = emu.bus.debug_vram_bank();
                                        self.debug_wram_bank = emu.bus.debug_wram_bank();
                                        let sram_bank = emu.bus.debug_ram_bank();
                                        self.debug_sram_bank = sram_bank;
                                        self.debug_sram_bank_text = sram_bank.to_string();
                                    }
                                    self.show_debug_window = true;
                                    self.center_debug_window = true;
                                    ui.close();
                                }
                                if ui.button("Disassembler").clicked() {
                                    if let Some(emu) = &self.emu {
                                        self.debug_vram_bank = emu.bus.debug_vram_bank();
                                        self.debug_wram_bank = emu.bus.debug_wram_bank();
                                        let sram_bank = emu.bus.debug_ram_bank();
                                        self.debug_sram_bank = sram_bank;
                                        self.debug_sram_bank_text = sram_bank.to_string();
                                    }
                                    self.show_disasm_window = true;
                                    self.center_disasm_window = true;
                                    ui.close();
                                }
                                if ui.button("PPU Viewer").clicked() {
                                    if let Some(emu) = &self.emu {
                                        self.debug_vram_bank = emu.bus.debug_vram_bank();
                                        self.debug_wram_bank = emu.bus.debug_wram_bank();
                                        let sram_bank = emu.bus.debug_ram_bank();
                                        self.debug_sram_bank = sram_bank;
                                        self.debug_sram_bank_text = sram_bank.to_string();
                                    }
                                    self.show_ppu_window = true;
                                    self.center_ppu_window = true;
                                    ui.close();
                                }
                                if ui
                                    .selectable_label(self.prof_on, "Profiler Log")
                                    .clicked()
                                {
                                    self.prof_on = !self.prof_on;
                                    self.settings.debug_profile = self.prof_on;
                                    save_settings(&self.settings);
                                    self.prof_emu_ns = 0;
                                    self.prof_logic_ns = 0;
                                    self.prof_period_ns = 0;
                                    self.prof_ticks = 0;
                                    self.prof_resyncs = 0;
                                    self.prof_prev_tick = Instant::now();
                                    self.prof_last_log = Instant::now();
                                    self.prof_prev_presented = self.presented_frames;
                                    ui.close();
                                }
                                if ui
                                    .add_enabled(
                                        self.paused && self.emu.is_some(),
                                        egui::Button::new("Frame Advance"),
                                    )
                                    .clicked()
                                {
                                    self.debug_step_frame();
                                    ui.close();
                                }
                            });
                            ui.menu_button("Speed", |ui| {
                                for speed in SPEED_PRESETS {
                                    if ui
                                        .selectable_label(
                                            self.settings.speed_percent == speed,
                                            format!("{}%", speed),
                                        )
                                        .clicked()
                                    {
                                        self.settings.speed_percent = speed;
                                        save_settings(&self.settings);
                                        ui.close();
                                    }
                                }
                            });
                            if ui
                                .add(
                                    egui::Button::new("Cheats")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_cheats_window = true;
                                self.center_cheats_window = true;
                                ui.close();
                            }
                            if ui
                                .add(
                                    egui::Button::new("Link Cable")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_link_window = true;
                                self.center_link_window = true;
                                ui.close();
                            }
                        }
                        if label == "HELP" {
                            if ui
                                .add(
                                    egui::Button::new("Check for Updates")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_updates_window = true;
                                self.center_updates_window = true;
                                ui.close();
                            }
                            if ui
                                .add(
                                    egui::Button::new("About")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_about_window = true;
                                self.center_about_window = true;
                                ui.close();
                            }
                        }
                        if label == "OPTIONS" {
                            if ui
                                .add(
                                    egui::Button::new("General")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_general_window = true;
                                self.center_general_window = true;
                                ui.close();
                            }
                            if ui
                                .add(
                                    egui::Button::new("Directories")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_directories_window = true;
                                self.center_directories_window = true;
                                ui.close();
                            }
                            if ui
                                .add(
                                    egui::Button::new("Input")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_input_window = true;
                                self.center_input_window = true;
                                ui.close();
                            }
                            if ui
                                .add(
                                    egui::Button::new("Audio")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_audio_window = true;
                                self.center_audio_window = true;
                                ui.close();
                            }
                            if ui
                                .add(
                                    egui::Button::new("Video")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_video_window = true;
                                self.center_video_window = true;
                                ui.close();
                            }
                        }
                    });
                }
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(emu) = &mut self.emu {
                let panel_avail = ui.available_rect_before_wrap();
                let mut converted = false;
                let pending_frames = self.presented_frames - self.blended_frames;
                let min_pending = if self.settings.speed_percent >= 400 {
                    4
                } else {
                    1
                };
                let throttled = pending_frames < min_pending && !self.video_dirty;
                if !throttled
                    && (self.presented_frames != self.blended_frames || self.video_dirty)
                {
                    let mut effective_blend = self.settings.frame_blend;
                    if emu.bus.is_sgb() {
                        emu.bus.sgb_render_frame(&mut self.sgb_frame);
                        if self.settings.sgb_border {
                            if let Some(border) = &self.custom_border {
                                for y in 0..224usize {
                                    for x in 0..256usize {
                                        let gi = (y * 256 + x) * 4;
                                        let px = self.sgb_frame[y * 256 + x];
                                        let game = [
                                            accugb::video::expand5(px & 0x1F),
                                            accugb::video::expand5((px >> 5) & 0x1F),
                                            accugb::video::expand5((px >> 10) & 0x1F),
                                        ];
                                        let in_game = (48..208).contains(&x)
                                            && (40..184).contains(&y);
                                        let a = border[gi + 3] as f32 / 255.0;
                                        for c in 0..3 {
                                            let base = if in_game { game[c] as f32 } else { 0.0 };
                                            self.rgba[gi + c] = (border[gi + c] as f32 * a
                                                + base * (1.0 - a))
                                                .round()
                                                .clamp(0.0, 255.0)
                                                as u8;
                                        }
                                        self.rgba[gi + 3] = 255;
                                    }
                                }
                                if self.settings.disable_sgb_colors {
                                    accugb::video::posterize_to_gb(
                                        &mut self.rgba,
                                        self.disp_w,
                                        self.gb_palette,
                                        Some((48, 40, 160, 144)),
                                    );
                                }
                            } else {
                                let frame = &self.sgb_frame;
                                write_rgb555_rgba(frame, &mut self.rgba);
                                if self.settings.disable_sgb_colors {
                                    accugb::video::posterize_to_gb(
                                        &mut self.rgba,
                                        self.disp_w,
                                        self.gb_palette,
                                        None,
                                    );
                                }
                            }
                        } else {
                            for y in 0..SCREEN_HEIGHT {
                                for x in 0..SCREEN_WIDTH {
                                    let px = self.sgb_frame[(40 + y) * 256 + 48 + x];
                                    let di = (y * SCREEN_WIDTH + x) * 4;
                                    self.rgba[di] = accugb::video::expand5(px & 0x1F);
                                    self.rgba[di + 1] =
                                        accugb::video::expand5((px >> 5) & 0x1F);
                                    self.rgba[di + 2] =
                                        accugb::video::expand5((px >> 10) & 0x1F);
                                    self.rgba[di + 3] = 255;
                                }
                            }
                            if self.settings.disable_sgb_colors {
                                accugb::video::posterize_to_gb(
                                    &mut self.rgba,
                                    self.disp_w,
                                    self.gb_palette,
                                    None,
                                );
                            }
                        }
                        if effective_blend == accugb::video::FrameBlend::AutoLcd {
                            effective_blend = accugb::video::FrameBlend::Gbc;
                        }
                    } else if emu.bus.is_cgb() || emu.bus.is_compat() {
                        let src = emu.bus.framebuffer_rgb();
                        for (out, &px) in self.rgba.chunks_exact_mut(4).zip(src.iter()) {
                            let c = accugb::video::correct_rgb555(
                                px,
                                self.settings.gbc_lcd_colors,
                                self.gbc_lut.as_deref(),
                            );
                            out[0] = c[0];
                            out[1] = c[1];
                            out[2] = c[2];
                            out[3] = 255;
                        }
                        if effective_blend == accugb::video::FrameBlend::AutoLcd {
                            effective_blend = accugb::video::FrameBlend::Gbc;
                        }
                    } else {
                        let src = emu.bus.framebuffer();
                        let palette = self.gb_palette;
                        write_framebuffer_rgba(src, &mut self.rgba, palette);
                        if effective_blend == accugb::video::FrameBlend::AutoLcd {
                            effective_blend = if self.revision_setting == RevisionKind::Mgb {
                                accugb::video::FrameBlend::Mgb
                            } else {
                                accugb::video::FrameBlend::Dmg
                            };
                        }
                    }
                    accugb::video::apply_blend(
                        &mut self.blend_prev,
                        &mut self.blend_ready,
                        &mut self.rgba,
                        effective_blend,
                    );
                    self.blended_frames = self.presented_frames;
                    self.video_dirty = false;
                    converted = true;
                }
                if converted || self.texture.is_none() {
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [self.disp_w, self.disp_h],
                        &self.rgba,
                    );
                    match &mut self.texture {
                        None => {
                            self.texture = Some(ctx.load_texture(
                                "frame",
                                egui::ImageData::Color(Arc::new(image)),
                                egui::TextureOptions::NEAREST,
                            ));
                        }
                        Some(texture) => texture.set(image, egui::TextureOptions::NEAREST),
                    }
                }
                if let Some(texture) = &self.texture {
                    let avail = ui.available_rect_before_wrap();
                    let aspect_w = self.disp_w as f32 * self.settings.pixel_aspect.multiplier();
                    let fit_scale = (avail.width() / aspect_w)
                        .min(avail.height() / self.disp_h as f32);
                    let ppp = ui.pixels_per_point();
                    let crisp_scale = (fit_scale * ppp).floor();
                    let size = if crisp_scale.is_finite() && crisp_scale >= 1.0 {
                        egui::vec2(
                            aspect_w * crisp_scale / ppp,
                            self.disp_h as f32 * crisp_scale / ppp,
                        )
                    } else if fit_scale.is_finite() && fit_scale > 0.0 {
                        egui::vec2(
                            aspect_w * fit_scale,
                            self.disp_h as f32 * fit_scale,
                        )
                    } else {
                        egui::vec2(aspect_w, self.disp_h as f32)
                    };
                    let rumble_offset = if emu.bus.rumble_on() {
                        if self.frame_counter % 2 == 0 {
                            egui::vec2(1.5, -1.0)
                        } else {
                            egui::vec2(-1.5, 1.0)
                        }
                    } else {
                        egui::Vec2::ZERO
                    };
                    let rect = egui::Rect::from_center_size(avail.center() + rumble_offset, size);
                    self.emu_image_rect = Some(rect);
                    let sized = egui::load::SizedTexture::new(texture.id(), size);
                    ui.put(rect, egui::Image::new(sized));
                }
                if self.settings.show_fps == ShowFps::Overlay {
                    let text = format!("{:.0} fps", self.fps_value);
                    let font_id = egui::FontId::new(
                        14.0 * self.ui_font_size / BASE_UI_FONT_SIZE,
                        egui::FontFamily::Name("early_gameboy".into()),
                    );
                    let galley = ui.fonts_mut(|fonts| {
                        fonts.layout(
                            text.clone(),
                            font_id.clone(),
                            egui::Color32::WHITE,
                            f32::INFINITY,
                        )
                    });
                    let text_size = galley.size();
                    let avail = panel_avail;
                    let (pos, anchor) = match self.settings.fps_overlay_position {
                        FpsOverlayPosition::TopLeft => (
                            egui::pos2(avail.min.x + 8.0, avail.min.y + 8.0),
                            egui::Align2::LEFT_TOP,
                        ),
                        FpsOverlayPosition::TopRight => (
                            egui::pos2(avail.max.x - 8.0, avail.min.y + 8.0),
                            egui::Align2::RIGHT_TOP,
                        ),
                        FpsOverlayPosition::BottomLeft => (
                            egui::pos2(avail.min.x + 8.0, avail.max.y - 8.0),
                            egui::Align2::LEFT_BOTTOM,
                        ),
                        FpsOverlayPosition::BottomRight => (
                            egui::pos2(avail.max.x - 8.0, avail.max.y - 8.0),
                            egui::Align2::RIGHT_BOTTOM,
                        ),
                    };
                    let origin_x = match anchor.x() {
                        egui::Align::Min => pos.x,
                        egui::Align::Center => pos.x - text_size.x / 2.0,
                        egui::Align::Max => pos.x - text_size.x,
                    };
                    let origin_y = match anchor.y() {
                        egui::Align::Min => pos.y,
                        egui::Align::Center => pos.y - text_size.y / 2.0,
                        egui::Align::Max => pos.y - text_size.y,
                    };
                    let bg_rect = egui::Rect::from_min_size(
                        egui::pos2(origin_x - 4.0, origin_y - 2.0),
                        text_size + egui::vec2(8.0, 4.0),
                    );
                    ui.painter().rect_filled(
                        bg_rect,
                        egui::CornerRadius::ZERO,
                        egui::Color32::from_black_alpha(160),
                    );
                    ui.painter()
                        .text(pos, anchor, text, font_id, egui::Color32::WHITE);
                }
            }
        });

        let open_windows = [
            self.show_updates_window,
            self.show_about_window,
            self.show_general_window,
            self.show_directories_window,
            self.show_input_window,
            self.show_audio_window,
            self.show_video_window,
            self.show_confirm_exit_window,
            self.show_link_window,
            self.show_hotkeys_window,
            self.show_cheats_window,
            self.show_debug_window,
            self.show_disasm_window,
            self.show_ppu_window,
        ]
        .iter()
        .filter(|&&open| open)
        .count();
        let cascade_offset =
            egui::vec2(28.0, 28.0) * open_windows.saturating_sub(1) as f32;

        centered_dialog(
            &ctx,
            "Check for Updates",
            &mut self.show_updates_window,
            &mut self.center_updates_window,
            cascade_offset,
        )
        .show(&ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.label("You are on the latest version.");
            });
        });

        if self.show_about_window && self.icon_texture.is_none() {
            if let Ok(img) = image::load_from_memory(include_bytes!("../assets/accugb.png")) {
                let rgba = img.to_rgba8();
                let (width, height) = rgba.dimensions();
                self.icon_size = egui::vec2(width as f32, height as f32);
                self.icon_texture = Some(ctx.load_texture(
                    "app_icon",
                    egui::ImageData::Color(Arc::new(
                        egui::ColorImage::from_rgba_unmultiplied(
                            [width as usize, height as usize],
                            rgba.as_raw(),
                        ),
                    )),
                    egui::TextureOptions::LINEAR,
                ));
            }
        }

        centered_dialog(
            &ctx,
            "About",
            &mut self.show_about_window,
            &mut self.center_about_window,
            cascade_offset,
        )
        .show(&ctx, |ui| {
                ui.vertical_centered(|ui| {
                    if let Some(texture) = &self.icon_texture {
                        let display_w = 128.0;
                        let display_h =
                            display_w * self.icon_size.y / self.icon_size.x.max(1.0);
                        let sized = egui::load::SizedTexture::new(
                            texture.id(),
                            egui::vec2(display_w, display_h),
                        );
                        ui.add(egui::Image::new(sized));
                    }
                    ui.label(
                        egui::RichText::new("ACCUGB").font(egui::FontId::new(
                            24.0 * self.ui_font_size / BASE_UI_FONT_SIZE,
                            egui::FontFamily::Name("early_gameboy".into()),
                        )),
                    );
                    ui.label("Accurate GB-GBC-SGB-AGB Emulator");
                    ui.label("Created by: Oussema Ammar");
                    ui.label(format!("Version: {}", env!("CARGO_PKG_VERSION")));
                });
            });

        let mut boot_changed = false;
        centered_dialog(
            &ctx,
            "General",
            &mut self.show_general_window,
            &mut self.center_general_window,
            cascade_offset,
        )
        .auto_sized()
        .show(&ctx, |ui| {
            let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
            ui.set_min_size(egui::vec2(
                (SETTINGS_LABEL_WIDTH + SETTINGS_ROW_GAP + SETTINGS_FIELD_WIDTH) * scale,
                0.0,
            ));
            ui.spacing_mut().item_spacing.y = 16.0 * scale;
            let mut show_fps_changed = false;
            settings_row(ui, "Pause on Lost Focus:", scale, |ui| {
                egui::ComboBox::from_id_salt("pause_on_lost_focus")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(if self.settings.pause_on_lost_focus {
                        "On"
                    } else {
                        "Off"
                    })
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(
                                &mut self.settings.pause_on_lost_focus,
                                true,
                                "On",
                            )
                            .clicked()
                        {
                            save_settings(&self.settings);
                        }
                        if ui
                            .selectable_value(
                                &mut self.settings.pause_on_lost_focus,
                                false,
                                "Off",
                            )
                            .clicked()
                        {
                            save_settings(&self.settings);
                        }
                    });
            });
            settings_row(ui, "Show FPS:", scale, |ui| {
                let show_fps_before = self.settings.show_fps;
                egui::ComboBox::from_id_salt("show_fps")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(match self.settings.show_fps {
                        ShowFps::Off => "Off",
                        ShowFps::Window => "Window",
                        ShowFps::Overlay => "Overlay",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.settings.show_fps, ShowFps::Off, "Off");
                        ui.selectable_value(
                            &mut self.settings.show_fps,
                            ShowFps::Window,
                            "Window",
                        );
                        ui.selectable_value(
                            &mut self.settings.show_fps,
                            ShowFps::Overlay,
                            "Overlay",
                        );
                    });
                if self.settings.show_fps != show_fps_before {
                    show_fps_changed = true;
                }
            });
            settings_row(ui, "FPS Overlay:", scale, |ui| {
                egui::ComboBox::from_id_salt("fps_overlay_position")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(match self.settings.fps_overlay_position {
                        FpsOverlayPosition::TopLeft => "Top Left",
                        FpsOverlayPosition::TopRight => "Top Right",
                        FpsOverlayPosition::BottomLeft => "Bottom Left",
                        FpsOverlayPosition::BottomRight => "Bottom Right",
                    })
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(
                                &mut self.settings.fps_overlay_position,
                                FpsOverlayPosition::TopLeft,
                                "Top Left",
                            )
                            .clicked()
                        {
                            save_settings(&self.settings);
                        }
                        if ui
                            .selectable_value(
                                &mut self.settings.fps_overlay_position,
                                FpsOverlayPosition::TopRight,
                                "Top Right",
                            )
                            .clicked()
                        {
                            save_settings(&self.settings);
                        }
                        if ui
                            .selectable_value(
                                &mut self.settings.fps_overlay_position,
                                FpsOverlayPosition::BottomLeft,
                                "Bottom Left",
                            )
                            .clicked()
                        {
                            save_settings(&self.settings);
                        }
                        if ui
                            .selectable_value(
                                &mut self.settings.fps_overlay_position,
                                FpsOverlayPosition::BottomRight,
                                "Bottom Right",
                            )
                            .clicked()
                        {
                            save_settings(&self.settings);
                        }
                    });
            });
            settings_row(ui, "Confirm on Exit:", scale, |ui| {
                egui::ComboBox::from_id_salt("confirm_on_exit")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(if self.settings.confirm_on_exit {
                        "On"
                    } else {
                        "Off"
                    })
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut self.settings.confirm_on_exit, true, "On")
                            .clicked()
                        {
                            save_settings(&self.settings);
                        }
                        if ui
                            .selectable_value(&mut self.settings.confirm_on_exit, false, "Off")
                            .clicked()
                        {
                            save_settings(&self.settings);
                        }
                    });
            });
            settings_row(ui, "Autosave SRAM:", scale, |ui| {
                egui::ComboBox::from_id_salt("autosave_sram")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(if self.settings.autosave_sram {
                        "On"
                    } else {
                        "Off"
                    })
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut self.settings.autosave_sram, true, "On")
                            .clicked()
                        {
                            save_settings(&self.settings);
                        }
                        if ui
                            .selectable_value(&mut self.settings.autosave_sram, false, "Off")
                            .clicked()
                        {
                            save_settings(&self.settings);
                        }
                    });
            });
            settings_row(ui, "Check for Updates on Startup:", scale, |ui| {
                egui::ComboBox::from_id_salt("check_updates_on_startup")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(if self.settings.check_updates_on_startup {
                        "On"
                    } else {
                        "Off"
                    })
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(
                                &mut self.settings.check_updates_on_startup,
                                true,
                                "On",
                            )
                            .clicked()
                        {
                            save_settings(&self.settings);
                        }
                        if ui
                            .selectable_value(
                                &mut self.settings.check_updates_on_startup,
                                false,
                                "Off",
                            )
                            .clicked()
                        {
                            save_settings(&self.settings);
                        }
                    });
            });
            settings_row(ui, "RTC:", scale, |ui| {
                egui::ComboBox::from_id_salt("rtc")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(match self.settings.rtc {
                        RtcMode::Accurate => "Accurate",
                        RtcMode::SyncToSystemClock => "Sync to System Clock",
                    })
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut self.settings.rtc, RtcMode::Accurate, "Accurate")
                            .clicked()
                        {
                            save_settings(&self.settings);
                            if let Some(emu) = &mut self.emu {
                                emu.bus
                                    .set_rtc_sync_to_system(
                                        self.settings.rtc == RtcMode::SyncToSystemClock,
                                    );
                            }
                        }
                        if ui
                            .selectable_value(
                                &mut self.settings.rtc,
                                RtcMode::SyncToSystemClock,
                                "Sync to System Clock",
                            )
                            .clicked()
                        {
                            save_settings(&self.settings);
                            if let Some(emu) = &mut self.emu {
                                emu.bus
                                    .set_rtc_sync_to_system(
                                        self.settings.rtc == RtcMode::SyncToSystemClock,
                                    );
                            }
                        }
                    });
            });
            settings_row(ui, "Boot:", scale, |ui| {
                egui::ComboBox::from_id_salt("boot")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(match self.settings.boot {
                        BootMode::BuiltIn => "Built-in",
                        BootMode::Custom => "Custom",
                        BootMode::BootRom => "Boot ROMs",
                    })
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut self.settings.boot, BootMode::BuiltIn, "Built-in")
                            .clicked()
                        {
                            save_settings(&self.settings);
                            boot_changed = true;
                        }
                        if ui
                            .selectable_value(&mut self.settings.boot, BootMode::Custom, "Custom")
                            .clicked()
                        {
                            save_settings(&self.settings);
                            boot_changed = true;
                        }
                        if ui
                            .selectable_value(&mut self.settings.boot, BootMode::BootRom, "Boot ROMs")
                            .clicked()
                        {
                            save_settings(&self.settings);
                            boot_changed = true;
                        }
                    });
            });
            settings_row(ui, "Theme:", scale, |ui| {
                egui::ComboBox::from_id_salt("theme")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(self.settings.theme.label())
                    .show_ui(ui, |ui| {
                        for theme in ThemeKind::all() {
                            if ui
                                .selectable_value(
                                    &mut self.settings.theme,
                                    *theme,
                                    theme.label(),
                                )
                                .clicked()
                            {
                                save_settings(&self.settings);
                            }
                        }
                    });
            });
            if show_fps_changed {
                save_settings(&self.settings);
                let title = if self.settings.show_fps == ShowFps::Window && self.emu.is_some() {
                    format!("{} - {:.0} fps", self.window_title, self.fps_value)
                } else {
                    self.window_title.clone()
                };
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Title(title));
            }
        });
        if boot_changed {
            self.reload_current_rom();
            if self.emu.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                    self.window_title.clone(),
                ));
            }
        }
        centered_dialog(
            &ctx,
            "Directories",
            &mut self.show_directories_window,
            &mut self.center_directories_window,
            cascade_offset,
        )
        .auto_sized()
        .show(&ctx, |ui| {
            let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
            ui.set_min_size(egui::vec2(DIRECTORY_PATH_WIDTH, 0.0));
            ui.spacing_mut().item_spacing.y = 16.0;
            if directory_row(ui, "ROMS", &mut self.settings.roms_directory, scale, false) {
                save_settings(&self.settings);
            }
            if directory_row(ui, "Saves", &mut self.settings.saves_directory, scale, false) {
                save_settings(&self.settings);
            }
            if directory_row(
                ui,
                "Savestates",
                &mut self.settings.savestates_directory,
                scale,
                false,
            ) {
                save_settings(&self.settings);
            }
            if directory_row(
                ui,
                "Screenshots",
                &mut self.settings.screenshots_directory,
                scale,
                false,
            ) {
                save_settings(&self.settings);
            }
            if directory_row(ui, "Boot ROMs", &mut self.settings.boot_directory, scale, false) {
                save_settings(&self.settings);
            }
            if directory_row(ui, "Borders", &mut self.settings.borders_directory, scale, false) {
                save_settings(&self.settings);
            }
            if directory_row(ui, "GB Colors", &mut self.settings.gb_colors_file, scale, true) {
                save_settings(&self.settings);
            }
            if directory_row(ui, "GBC LUT", &mut self.settings.gbc_lut_file, scale, true) {
                save_settings(&self.settings);
            }
        });
        let mut input_reset = false;
        let mut input_clear = false;
        let mut open_hotkeys = false;
        let prev_allow_opposites = self.settings.allow_opposites;
        let prev_mouse_tilt = self.settings.mouse_tilt;
        centered_dialog(
            &ctx,
            "Input",
            &mut self.show_input_window,
            &mut self.center_input_window,
            cascade_offset,
        )
        .auto_sized()
        .show(&ctx, |ui| {
            let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
            ui.set_min_size(egui::vec2(
                (SETTINGS_LABEL_WIDTH + SETTINGS_ROW_GAP + SETTINGS_FIELD_WIDTH) * scale,
                0.0,
            ));
            ui.spacing_mut().item_spacing.y = 16.0 * scale;
            settings_row(ui, "Player:", scale, |ui| {
                egui::ComboBox::from_id_salt("input_player")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(format!("{}", self.input_player + 1))
                    .show_ui(ui, |ui| {
                        for p in 0..4 {
                            ui.selectable_value(&mut self.input_player, p, format!("{}", p + 1));
                        }
                    });
            });
            let player = self.input_player;
            let listening = self.input_listening;
            let mut clicked_action: Option<usize> = None;
            let btn_w = 150.0 * scale;
            let btn_h = 30.0 * scale;
            let gap = 8.0 * scale;
            let cell_h = btn_h + 22.0 * scale;
            let bind = |ui: &mut egui::Ui,
                        action: usize,
                        label: &str,
                        key_text: String,
                        clicked: &mut Option<usize>| {
                ui.allocate_ui_with_layout(
                    egui::vec2(btn_w, cell_h),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        ui.label(label);
                        let text = if listening == Some((player, action)) {
                            "Press...".to_owned()
                        } else {
                            key_text
                        };
                        ui.scope(|ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            if ui
                                .add(egui::Button::new(text).min_size(egui::vec2(btn_w, btn_h)))
                                .clicked()
                            {
                                *clicked = Some(action);
                            }
                        });
                    },
                );
            };
            ui.vertical(|ui| {
                ui.horizontal_top(|ui| {
                    ui.add_space(12.0 * scale);
                    egui::Grid::new("input_dpad_grid")
                        .min_col_width(btn_w)
                        .min_row_height(cell_h)
                        .spacing([gap, gap])
                        .show(ui, |ui| {
                            ui.allocate_space(egui::vec2(btn_w, cell_h));
                            bind(
                                ui,
                                0,
                                "Up",
                                self.settings.input[player][0].clone(),
                                &mut clicked_action,
                            );
                            ui.allocate_space(egui::vec2(btn_w, cell_h));
                            ui.end_row();

                            bind(
                                ui,
                                2,
                                "Left",
                                self.settings.input[player][2].clone(),
                                &mut clicked_action,
                            );
                            ui.allocate_space(egui::vec2(btn_w, cell_h));
                            bind(
                                ui,
                                3,
                                "Right",
                                self.settings.input[player][3].clone(),
                                &mut clicked_action,
                            );
                            ui.end_row();

                            ui.allocate_space(egui::vec2(btn_w, cell_h));
                            bind(
                                ui,
                                1,
                                "Down",
                                self.settings.input[player][1].clone(),
                                &mut clicked_action,
                            );
                            ui.allocate_space(egui::vec2(btn_w, cell_h));
                            ui.end_row();
                        });
                    ui.add_space(56.0 * scale);
                    egui::Grid::new("input_ab_grid")
                        .min_col_width(btn_w)
                        .min_row_height(cell_h)
                        .spacing([gap, gap])
                        .show(ui, |ui| {
                            ui.allocate_space(egui::vec2(btn_w, cell_h));
                            bind(
                                ui,
                                4,
                                "A",
                                self.settings.input[player][4].clone(),
                                &mut clicked_action,
                            );
                            ui.end_row();
                            bind(
                                ui,
                                5,
                                "B",
                                self.settings.input[player][5].clone(),
                                &mut clicked_action,
                            );
                            ui.allocate_space(egui::vec2(btn_w, cell_h));
                            ui.end_row();
                        });
                });
                ui.add_space(18.0 * scale);
                ui.horizontal(|ui| {
                    ui.add_space(btn_w + 24.0 * scale);
                    egui::Grid::new("input_start_select_grid")
                        .min_col_width(btn_w)
                        .min_row_height(cell_h)
                        .spacing([gap * 2.0, 0.0])
                        .show(ui, |ui| {
                            bind(
                                ui,
                                6,
                                "Select",
                                self.settings.input[player][6].clone(),
                                &mut clicked_action,
                            );
                            bind(
                                ui,
                                7,
                                "Start",
                                self.settings.input[player][7].clone(),
                                &mut clicked_action,
                            );
                            ui.end_row();
                        });
                });
            });
            if let Some(action) = clicked_action {
                self.input_listening = Some((player, action));
            }
            settings_row(ui, "Allow L+R / U+D:", scale, |ui| {
                egui::ComboBox::from_id_salt("allow_opposites")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(if self.settings.allow_opposites {
                        "On"
                    } else {
                        "Off"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.settings.allow_opposites, true, "On");
                        ui.selectable_value(&mut self.settings.allow_opposites, false, "Off");
                    });
            });
            settings_row(ui, "Mouse Tilt Controls:", scale, |ui| {
                egui::ComboBox::from_id_salt("mouse_tilt")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(if self.settings.mouse_tilt {
                        "Allow"
                    } else {
                        "Block"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.settings.mouse_tilt, true, "Allow");
                        ui.selectable_value(&mut self.settings.mouse_tilt, false, "Block");
                    });
            });
            if ui.button("Hotkeys...").clicked() {
                open_hotkeys = true;
            }
            ui.horizontal(|ui| {
                if ui.button("Reset Defaults").clicked() {
                    input_reset = true;
                }
                if ui.button("Clear").clicked() {
                    input_clear = true;
                }
            });
        });
        if open_hotkeys {
            self.show_hotkeys_window = true;
            self.center_hotkeys_window = true;
        }
        if self.settings.allow_opposites != prev_allow_opposites {
            save_settings(&self.settings);
            if let Some(emu) = &mut self.emu {
                emu.bus.set_allow_opposites(self.settings.allow_opposites);
            }
        }
        if self.settings.mouse_tilt != prev_mouse_tilt {
            save_settings(&self.settings);
        }
        if input_reset {
            self.settings.input = default_input_bindings();
            self.sync_input_bindings();
            save_settings(&self.settings);
        }
        if input_clear {
            self.settings.input = std::array::from_fn(|_| std::array::from_fn(|_| String::new()));
            self.sync_input_bindings();
            save_settings(&self.settings);
        }
        let mut hotkeys_reset = false;
        let mut hotkeys_clear = false;
        centered_dialog(
            &ctx,
            "Hotkeys",
            &mut self.show_hotkeys_window,
            &mut self.center_hotkeys_window,
            cascade_offset,
        )
        .auto_sized()
        .show(&ctx, |ui| {
            let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
            ui.set_min_size(egui::vec2(
                (SETTINGS_LABEL_WIDTH + SETTINGS_ROW_GAP + SETTINGS_FIELD_WIDTH) * scale,
                0.0,
            ));
            egui::ScrollArea::vertical()
                .max_height(520.0 * scale)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 16.0 * scale;
                    for idx in 0..HOTKEY_IDS.len() {
                        let label = hotkey_label(idx);
                        let current = self
                            .settings
                            .hotkeys
                            .get(idx)
                            .map(|b| hotkey_display_for(idx, b))
                            .unwrap_or_default();
                        settings_row(ui, &label, scale, |ui| {
                            let text = if self.hotkey_listening == Some(idx) {
                                "Press a key...".to_owned()
                            } else {
                                current.clone()
                            };
                            if ui
                                .add(
                                    egui::Button::new(text).min_size(egui::vec2(
                                        SETTINGS_FIELD_WIDTH * scale,
                                        0.0,
                                    )),
                                )
                                .clicked()
                            {
                                self.hotkey_listening = Some(idx);
                            }
                        });
                    }
                });
            ui.horizontal(|ui| {
                if ui.button("Reset Defaults").clicked() {
                    hotkeys_reset = true;
                }
                if ui.button("Clear").clicked() {
                    hotkeys_clear = true;
                }
            });
        });
        if hotkeys_reset {
            self.settings.hotkeys = default_hotkeys();
            save_settings(&self.settings);
        }
        if hotkeys_clear {
            self.settings.hotkeys = vec![Vec::new(); HOTKEY_IDS.len()];
            save_settings(&self.settings);
        }
        let prev_audio_enabled = self.settings.audio_enabled;
        let prev_hp_filter = self.settings.hp_filter;
        let prev_volume = self.settings.volume;
        let prev_interference_volume = self.settings.interference_volume;
        let prev_audio_depth = self.settings.audio_depth;
        let prev_sample_rate = self.settings.sample_rate;
        centered_dialog(
            &ctx,
            "Audio",
            &mut self.show_audio_window,
            &mut self.center_audio_window,
            cascade_offset,
        )
        .auto_sized()
        .show(&ctx, |ui| {
            let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
            ui.set_min_size(egui::vec2(
                (SETTINGS_LABEL_WIDTH + SETTINGS_ROW_GAP + SETTINGS_FIELD_WIDTH) * scale,
                0.0,
            ));
            ui.spacing_mut().item_spacing.y = 16.0 * scale;
            settings_row(ui, "Enable Audio:", scale, |ui| {
                egui::ComboBox::from_id_salt("audio_enabled")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(if self.settings.audio_enabled {
                        "On"
                    } else {
                        "Off"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.settings.audio_enabled, true, "On");
                        ui.selectable_value(&mut self.settings.audio_enabled, false, "Off");
                    });
            });
            settings_row(ui, "HP Filter:", scale, |ui| {
                egui::ComboBox::from_id_salt("hp_filter")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(match self.settings.hp_filter {
                        accugb::apu::HighPassMode::Accurate => "Accurate",
                        accugb::apu::HighPassMode::PreserveWaveform => "Preserve Waveform",
                        accugb::apu::HighPassMode::Off => "None",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.settings.hp_filter,
                            accugb::apu::HighPassMode::Accurate,
                            "Accurate",
                        );
                        ui.selectable_value(
                            &mut self.settings.hp_filter,
                            accugb::apu::HighPassMode::PreserveWaveform,
                            "Preserve Waveform",
                        );
                        ui.selectable_value(
                            &mut self.settings.hp_filter,
                            accugb::apu::HighPassMode::Off,
                            "None",
                        );
                    });
            });
            settings_row(ui, "Volume:", scale, |ui| {
                ui.add(
                    egui::Slider::new(&mut self.settings.volume, 0..=100)
                        .suffix("%")
                        .clamping(egui::SliderClamping::Always),
                );
            });
            settings_row(ui, "Interference Volume:", scale, |ui| {
                ui.add(
                    egui::Slider::new(&mut self.settings.interference_volume, 0..=100)
                        .suffix("%")
                        .clamping(egui::SliderClamping::Always),
                );
            });
            settings_row(ui, "Depth:", scale, |ui| {
                egui::ComboBox::from_id_salt("audio_depth")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(format!("{}-bit", self.settings.audio_depth))
                    .show_ui(ui, |ui| {
                        for depth in [8, 16, 24, 32] {
                            ui.selectable_value(
                                &mut self.settings.audio_depth,
                                depth,
                                format!("{}-bit", depth),
                            );
                        }
                    });
            });
            settings_row(ui, "Sample Rate:", scale, |ui| {
                egui::ComboBox::from_id_salt("audio_sample_rate")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(if self.settings.sample_rate == 0 {
                        "Auto".to_owned()
                    } else {
                        self.settings.sample_rate.to_string()
                    })
                    .show_ui(ui, |ui| {
                        for rate in [0u64, 11025, 22050, 24000, 44100, 48000, 96000] {
                            ui.selectable_value(
                                &mut self.settings.sample_rate,
                                rate,
                                if rate == 0 {
                                    "Auto".to_owned()
                                } else {
                                    rate.to_string()
                                },
                            );
                        }
                    });
            });
        });
        let sample_rate_changed = self.settings.sample_rate != prev_sample_rate;
        if sample_rate_changed {
            if let Some(new_audio) =
                start_audio_stream(requested_sample_rate(self.settings.sample_rate))
            {
                self.audio = Some(new_audio);
            }
        }
        if self.settings.audio_enabled != prev_audio_enabled
            || self.settings.hp_filter != prev_hp_filter
            || self.settings.volume != prev_volume
            || self.settings.interference_volume != prev_interference_volume
            || self.settings.audio_depth != prev_audio_depth
            || sample_rate_changed
        {
            save_settings(&self.settings);
            if let Some(emu) = &mut self.emu {
                emu.bus.set_apu_highpass_mode(self.settings.hp_filter);
                emu.bus.set_apu_interference_volume(
                    self.settings.interference_volume as f32 / 100.0,
                );
                if sample_rate_changed {
                    if let Some((_, _, rate)) = &self.audio {
                        emu.bus.set_apu_sample_rate(*rate);
                    }
                }
            }
        }
        if prev_audio_enabled && !self.settings.audio_enabled {
            if let Some((_, queue, _)) = &self.audio {
                if let Ok(mut q) = queue.lock() {
                    q.clear();
                    q.extend(std::iter::repeat(0.0).take(8192));
                }
            }
        }
        let prev_enable_intro = self.settings.enable_intro;
        let prev_fullscreen = self.settings.fullscreen;
        let prev_disable_sgb_colors = self.settings.disable_sgb_colors;
        let prev_sgb_border = self.settings.sgb_border;
        let prev_frame_blend = self.settings.frame_blend;
        let prev_pixel_aspect = self.settings.pixel_aspect;
        let prev_gbc_lcd_colors = self.settings.gbc_lcd_colors;
        let prev_borders = self.settings.borders;
        let prev_gb_colors = self.settings.gb_colors;
        centered_dialog(
            &ctx,
            "Video",
            &mut self.show_video_window,
            &mut self.center_video_window,
            cascade_offset,
        )
        .auto_sized()
        .show(&ctx, |ui| {
            let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
            ui.set_min_size(egui::vec2(
                (SETTINGS_LABEL_WIDTH + SETTINGS_ROW_GAP + SETTINGS_FIELD_WIDTH) * scale,
                0.0,
            ));
            ui.spacing_mut().item_spacing.y = 16.0 * scale;
            settings_row(ui, "Enable Intro:", scale, |ui| {
                egui::ComboBox::from_id_salt("enable_intro")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(if self.settings.enable_intro {
                        "On"
                    } else {
                        "Off"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.settings.enable_intro, true, "On");
                        ui.selectable_value(&mut self.settings.enable_intro, false, "Off");
                    });
            });
            settings_row(ui, "Fullscreen:", scale, |ui| {
                egui::ComboBox::from_id_salt("fullscreen")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(if self.settings.fullscreen {
                        "On"
                    } else {
                        "Off"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.settings.fullscreen, true, "On");
                        ui.selectable_value(&mut self.settings.fullscreen, false, "Off");
                    });
            });
            settings_row(ui, "Disable SGB Colors:", scale, |ui| {
                egui::ComboBox::from_id_salt("disable_sgb_colors")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(if self.settings.disable_sgb_colors {
                        "On"
                    } else {
                        "Off"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.settings.disable_sgb_colors, true, "On");
                        ui.selectable_value(&mut self.settings.disable_sgb_colors, false, "Off");
                    });
            });
            settings_row(ui, "SGB Border:", scale, |ui| {
                egui::ComboBox::from_id_salt("sgb_border")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(if self.settings.sgb_border {
                        "On"
                    } else {
                        "Off"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.settings.sgb_border, true, "On");
                        ui.selectable_value(&mut self.settings.sgb_border, false, "Off");
                    });
            });
            settings_row(ui, "Frame Blend:", scale, |ui| {
                let options = [
                    (accugb::video::FrameBlend::Off, "Off"),
                    (accugb::video::FrameBlend::Simple, "Simple"),
                    (accugb::video::FrameBlend::Dmg, "DMG"),
                    (accugb::video::FrameBlend::Gbc, "GBC"),
                    (accugb::video::FrameBlend::AutoLcd, "Auto LCD"),
                    (accugb::video::FrameBlend::Mgb, "MGB"),
                ];
                egui::ComboBox::from_id_salt("frame_blend")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(
                        options
                            .iter()
                            .find(|(value, _)| *value == self.settings.frame_blend)
                            .map_or("Off", |(_, label)| label),
                    )
                    .show_ui(ui, |ui| {
                        for (value, label) in options {
                            ui.selectable_value(&mut self.settings.frame_blend, value, label);
                        }
                    });
            });
            settings_row(ui, "Pixel Aspect Ratio:", scale, |ui| {
                let options = [
                    (accugb::video::PixelAspect::Ratio1To1, "1:1"),
                    (accugb::video::PixelAspect::Ratio8To7, "8:7"),
                    (accugb::video::PixelAspect::Ratio3To2, "3:2"),
                ];
                egui::ComboBox::from_id_salt("pixel_aspect_ratio")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(
                        options
                            .iter()
                            .find(|(value, _)| *value == self.settings.pixel_aspect)
                            .map_or("1:1", |(_, label)| label),
                    )
                    .show_ui(ui, |ui| {
                        for (value, label) in options {
                            ui.selectable_value(&mut self.settings.pixel_aspect, value, label);
                        }
                    });
            });
            settings_row(ui, "GBC LCD Colors:", scale, |ui| {
                let options = [
                    (accugb::video::GbcLcdColors::Uncorrected, "Uncorrected"),
                    (accugb::video::GbcLcdColors::Bgb15, "BGB 1.5"),
                    (accugb::video::GbcLcdColors::Bgb16, "BGB 1.6"),
                    (accugb::video::GbcLcdColors::Gbc, "GBC"),
                    (accugb::video::GbcLcdColors::CustomLut, "Custom LUT"),
                ];
                egui::ComboBox::from_id_salt("gbc_lcd_colors")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(
                        options
                            .iter()
                            .find(|(value, _)| *value == self.settings.gbc_lcd_colors)
                            .map_or("Uncorrected", |(_, label)| label),
                    )
                    .show_ui(ui, |ui| {
                        for (value, label) in options {
                            ui.selectable_value(&mut self.settings.gbc_lcd_colors, value, label);
                        }
                    });
            });
            settings_row(ui, "Borders:", scale, |ui| {
                egui::ComboBox::from_id_salt("borders")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(match self.settings.borders {
                        accugb::video::BorderSource::BuiltIn => "Built-in",
                        accugb::video::BorderSource::Custom => "Custom",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.settings.borders,
                            accugb::video::BorderSource::BuiltIn,
                            "Built-in",
                        );
                        ui.selectable_value(
                            &mut self.settings.borders,
                            accugb::video::BorderSource::Custom,
                            "Custom",
                        );
                    });
            });
            settings_row(ui, "GB Colors:", scale, |ui| {
                let options = [
                    (accugb::video::GbColors::Bgb03, "BGB 0.3"),
                    (accugb::video::GbColors::Bgb, "BGB"),
                    (accugb::video::GbColors::Monochrome, "Monochrome"),
                    (accugb::video::GbColors::NoGmb, "no$gmb"),
                    (accugb::video::GbColors::GbLight, "GB Light"),
                    (accugb::video::GbColors::GbKiosk, "GB Kiosk"),
                    (accugb::video::GbColors::KiGb, "KiGB"),
                    (accugb::video::GbColors::Yellow, "Yellow"),
                    (accugb::video::GbColors::Red, "Red"),
                    (accugb::video::GbColors::Blue, "Blue"),
                    (accugb::video::GbColors::GreysContrast, "Greys Contrast"),
                    (accugb::video::GbColors::Dmg, "DMG"),
                    (accugb::video::GbColors::Mgb, "MGB"),
                    (accugb::video::GbColors::Custom, "Custom"),
                ];
                egui::ComboBox::from_id_salt("gb_colors")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(
                        options
                            .iter()
                            .find(|(value, _)| *value == self.settings.gb_colors)
                            .map_or("DMG", |(_, label)| label),
                    )
                    .show_ui(ui, |ui| {
                        for (value, label) in options {
                            ui.selectable_value(&mut self.settings.gb_colors, value, label);
                        }
                    });
            });
        });
        if self.settings.enable_intro != prev_enable_intro
            || self.settings.fullscreen != prev_fullscreen
            || self.settings.disable_sgb_colors != prev_disable_sgb_colors
            || self.settings.sgb_border != prev_sgb_border
            || self.settings.frame_blend != prev_frame_blend
            || self.settings.pixel_aspect != prev_pixel_aspect
            || self.settings.gbc_lcd_colors != prev_gbc_lcd_colors
            || self.settings.borders != prev_borders
            || self.settings.gb_colors != prev_gb_colors
        {
            save_settings(&self.settings);
            self.video_dirty = true;
        }
        if self.settings.fullscreen != prev_fullscreen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(
                self.settings.fullscreen,
            ));
        }
        if self.settings.sgb_border != prev_sgb_border {
            let is_sgb = self
                .emu
                .as_ref()
                .map_or(false, |emu| emu.bus.is_sgb());
            if is_sgb {
                let (disp_w, disp_h) =
                    display_size(true, self.settings.sgb_border);
                if (disp_w, disp_h) != (self.disp_w, self.disp_h) {
                    self.disp_w = disp_w;
                    self.disp_h = disp_h;
                    self.rgba = vec![0; disp_w * disp_h * 4];
                    self.texture = None;
                    self.blend_ready = false;
                }
            }
        }

        let prev_cheats = self.cheats.clone();
        let mut cheat_add = false;
        let mut cheat_delete: Option<usize> = None;
        let mut cheat_import = false;
        centered_dialog(
            &ctx,
            "Cheats",
            &mut self.show_cheats_window,
            &mut self.center_cheats_window,
            cascade_offset,
        )
        .auto_sized()
        .show(&ctx, |ui| {
            let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
            ui.set_min_size(egui::vec2(680.0 * scale, 0.0));
            if self.cheats_path.is_none() {
                ui.label("Load a ROM to manage its cheats.");
            } else if self.cheats.is_empty() {
                ui.label("No cheats.");
            }
            egui::ScrollArea::vertical()
                .max_height(420.0 * scale)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0 * scale;
                    for (idx, cheat) in self.cheats.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut cheat.enabled, "");
                            ui.add(
                                egui::TextEdit::singleline(&mut cheat.name)
                                    .desired_width(220.0 * scale)
                                    .hint_text("Name"),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut cheat.code)
                                    .desired_width(180.0 * scale)
                                    .hint_text("Code"),
                            );
                            if ui.button("X").clicked() {
                                cheat_delete = Some(idx);
                            }
                        });
                    }
                });
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.cheats_path.is_some(), egui::Button::new("Add Cheat"))
                    .clicked()
                {
                    cheat_add = true;
                }
                if ui
                    .add_enabled(self.cheats_path.is_some(), egui::Button::new("Import..."))
                    .clicked()
                {
                    cheat_import = true;
                }
            });
        });
        if cheat_add {
            self.cheats.push(CheatEntry {
                name: String::new(),
                code: String::new(),
                enabled: true,
            });
        }
        if let Some(idx) = cheat_delete {
            if idx < self.cheats.len() {
                self.cheats.remove(idx);
            }
        }
        if cheat_import {
            let picked = rfd::FileDialog::new()
                .set_title("Import Cheats")
                .add_filter("Cheat Files", &["cheats", "cht", "txt"])
                .pick_file();
            if let Some(path) = picked {
                if let Ok(text) = fs::read_to_string(&path) {
                    let imported: Vec<CheatEntry> = if text.contains("cheat_") {
                        parse_cheat_entries(&text)
                    } else {
                        text.lines()
                            .filter_map(|line| {
                                let t = line.trim();
                                if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
                                    None
                                } else {
                                    Some(CheatEntry {
                                        name: String::new(),
                                        code: t.to_owned(),
                                        enabled: true,
                                    })
                                }
                            })
                            .collect()
                    };
                    for entry in imported {
                        if !self.cheats.iter().any(|c| c.code == entry.code) {
                            self.cheats.push(entry);
                        }
                    }
                }
            }
        }
        if self.cheats != prev_cheats {
            self.save_cheats_sidecar();
        }

        let mut debug_toggle_pause = false;
        let mut debug_do_step_frame = false;
        let mut debug_do_step_instruction = false;
        let mut debug_add_bp: Option<u16> = None;
        let mut debug_del_bp: Option<usize> = None;
        let mut debug_do_search = false;
        let mut debug_add_cheat: Option<usize> = None;
        let mut debug_disasm_pc = false;
        let mut debug_do_write: Option<u8> = None;
        let mut debug_add_watch = false;
        let mut debug_del_watch: Option<usize> = None;
        let mut debug_select_addr: Option<u16> = None;
        let mut debug_rewind_held = false;
        let mut debug_disasm_goto: Option<u16> = None;
        let mut debug_disasm_setpc: Option<u16> = None;
        let mut debug_filter: Option<bool> = None;
        centered_dialog(
            &ctx,
            "Memory Viewer",
            &mut self.show_debug_window,
            &mut self.center_debug_window,
            cascade_offset,
        )
        .auto_sized()
        .show(&ctx, |ui| {
            let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
            ui.set_min_size(egui::vec2(920.0 * scale, 0.0));
            if self.emu.is_none() {
                ui.label("No ROM loaded.");
                return;
            }
            if let Ok(v) =
                u16::from_str_radix(self.debug_addr_text.trim().trim_start_matches("0x"), 16)
            {
                self.debug_addr = v;
            }
            if let Ok(v) = self.debug_rom_bank_text.trim().parse::<usize>() {
                self.debug_rom_bank = v;
            }
            if let Ok(v) = self.debug_sram_bank_text.trim().parse::<usize>() {
                self.debug_sram_bank = v;
            }
            let rom_bank = self.debug_rom_bank;
            let vram_bank = self.debug_vram_bank;
            let wram_bank = self.debug_wram_bank;
            let sram_bank = self.debug_sram_bank;
            let base_addr = self.debug_addr;
            ui.horizontal(|ui| {
                if ui.button(if self.paused { "Resume" } else { "Pause" }).clicked() {
                    debug_toggle_pause = true;
                }
                if ui
                    .add_enabled(self.paused, egui::Button::new("Frame Advance"))
                    .clicked()
                {
                    debug_do_step_frame = true;
                }
                if ui
                    .add_enabled(self.paused, egui::Button::new("Step Instruction"))
                    .clicked()
                {
                    debug_do_step_instruction = true;
                }
                let rew_resp = ui.add_enabled(
                    !self.rewind_states.is_empty(),
                    egui::Button::new("Rewind"),
                );
                if rew_resp.is_pointer_button_down_on() {
                    debug_rewind_held = true;
                }
                ui.label(format!(
                    "Profiler: {}",
                    if self.prof_on { "On" } else { "Off" }
                ));
            });
            if let Some(emu) = &self.emu {
                let cpu = &emu.cpu;
                ui.label(format!(
                    "PC:{:04X} SP:{:04X} AF:{:02X}{:02X} BC:{:02X}{:02X} DE:{:02X}{:02X} HL:{:02X}{:02X} IME:{} HALT:{}",
                    cpu.pc,
                    cpu.sp,
                    cpu.a,
                    cpu.f,
                    cpu.b,
                    cpu.c,
                    cpu.d,
                    cpu.e,
                    cpu.h,
                    cpu.l,
                    if cpu.ime { "1" } else { "0" },
                    if cpu.halted { "1" } else { "0" },
                ));
                let bus = &emu.bus;
                let io = |addr: u16| bus.debug_read(addr, rom_bank, vram_bank, wram_bank, sram_bank);
                ui.label(format!(
                    "PPU LY:{:03} Dot:{:03} Mode:{:?} LCDC:{:02X} STAT:{:02X} SCY:{:02X} SCX:{:02X} WY:{:02X} WX:{:02X}",
                    bus.debug_ppu_ly(),
                    bus.debug_ppu_dot(),
                    bus.debug_ppu_mode(),
                    io(0xFF40),
                    io(0xFF41),
                    io(0xFF42),
                    io(0xFF43),
                    io(0xFF4A),
                    io(0xFF4B),
                ));
                let mut apu_text = String::from("APU:");
                for addr in 0xFF10..=0xFF26u16 {
                    apu_text.push_str(&format!(" {:02X}", io(addr)));
                }
                ui.label(apu_text);
                if self.settings.breakpoints.contains(&cpu.pc) {
                    ui.label(format!("Breakpoint: {:04X}", cpu.pc));
                }
                ui.horizontal(|ui| {
                    ui.label("Breakpoints:");
                    if self.settings.breakpoints.is_empty() {
                        ui.label("None");
                    }
                    for (idx, bp) in self.settings.breakpoints.iter().enumerate() {
                        ui.label(format!("{:04X}", bp));
                        if ui.button("X").clicked() {
                            debug_del_bp = Some(idx);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.debug_bp_text)
                            .desired_width(70.0 * scale),
                    );
                    if ui.button("Add Breakpoint").clicked() {
                        if let Ok(v) = u16::from_str_radix(
                            self.debug_bp_text.trim().trim_start_matches("0x"),
                            16,
                        ) {
                            debug_add_bp = Some(v);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Watchpoints:");
                    if self.settings.watchpoints.is_empty() {
                        ui.label("None");
                    }
                    for (idx, (start, end)) in self.settings.watchpoints.iter().enumerate() {
                        let text = if start == end {
                            format!("{:04X}", start)
                        } else {
                            format!("{:04X}-{:04X}", start, end)
                        };
                        ui.label(text);
                        if ui.button("X").clicked() {
                            debug_del_watch = Some(idx);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Watch to:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.debug_watch_end_text)
                            .desired_width(70.0 * scale)
                            .hint_text("End"),
                    );
                    if ui.button("Add Watch").clicked() {
                        debug_add_watch = true;
                    }
                    ui.label("from Addr");
                });
                ui.horizontal(|ui| {
                    ui.label("Write:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.debug_write_text)
                            .desired_width(60.0 * scale),
                    );
                    if ui.button("Write").clicked() {
                        if let Ok(v) = u8::from_str_radix(
                            self.debug_write_text.trim().trim_start_matches("0x"),
                            16,
                        ) {
                            debug_do_write = Some(v);
                        }
                    }
                    ui.label("at Addr");
                });
                ui.horizontal(|ui| {
                    ui.label("Addr:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.debug_addr_text)
                            .desired_width(70.0 * scale),
                    );
                    ui.label("ROM bank:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.debug_rom_bank_text)
                            .desired_width(50.0 * scale),
                    );
                    ui.label("VRAM bank:");
                    egui::ComboBox::from_id_salt("debug_vram_bank")
                        .selected_text(format!("{}", self.debug_vram_bank))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.debug_vram_bank, 0u8, "0");
                            ui.selectable_value(&mut self.debug_vram_bank, 1u8, "1");
                        });
                    ui.label("WRAM bank:");
                    egui::ComboBox::from_id_salt("debug_wram_bank")
                        .selected_text(format!("{}", self.debug_wram_bank))
                        .show_ui(ui, |ui| {
                            for bank in 0..=7u8 {
                                ui.selectable_value(
                                    &mut self.debug_wram_bank,
                                    bank,
                                    format!("{}", bank),
                                );
                            }
                        });
                    ui.label("SRAM bank:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.debug_sram_bank_text)
                            .desired_width(50.0 * scale),
                    );
                });
                egui::ScrollArea::vertical()
                    .max_height(320.0 * scale)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let mut row_addr = base_addr as u32;
                        while row_addr <= 0xFFFF {
                            let mut ascii = String::new();
                            let mut row_bytes: Vec<u8> = Vec::new();
                            for i in 0..16u32 {
                                let pos = row_addr + i;
                                if pos > 0xFFFF {
                                    ascii.push(' ');
                                } else {
                                    let byte = bus.debug_read(
                                        pos as u16,
                                        rom_bank,
                                        vram_bank,
                                        wram_bank,
                                        sram_bank,
                                    );
                                    row_bytes.push(byte);
                                    ascii.push(if (0x20..=0x7E).contains(&byte) {
                                        byte as char
                                    } else {
                                        '.'
                                    });
                                }
                            }
                            ui.horizontal(|ui| {
                                ui.label(format!("{:04X}:", row_addr));
                                for i in 0..16u32 {
                                    let pos = row_addr + i;
                                    if pos > 0xFFFF {
                                        ui.label("   ");
                                    } else {
                                        let byte = row_bytes[(pos - row_addr) as usize];
                                        if ui
                                            .selectable_label(
                                                self.debug_addr == pos as u16,
                                                format!("{:02X}", byte),
                                            )
                                            .clicked()
                                        {
                                            debug_select_addr = Some(pos as u16);
                                        }
                                    }
                                }
                                ui.label(format!("|{}|", ascii));
                            });
                            row_addr += 16;
                            if row_addr > base_addr as u32 + 512 {
                                break;
                            }
                        }
                    });
            }
            ui.horizontal(|ui| {
                ui.label("Search:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.debug_search_text)
                        .desired_width(70.0 * scale),
                );
                if ui.button("Search").clicked() {
                    debug_do_search = true;
                }
                ui.checkbox(&mut self.debug_search_unknown, "Unknown");
                if ui.button("Changed").clicked() {
                    debug_filter = Some(true);
                }
                if ui.button("Unchanged").clicked() {
                    debug_filter = Some(false);
                }
                ui.label(format!("{} results", self.debug_search_results.len()));
            });
            if !self.debug_search_results.is_empty() {
                egui::ScrollArea::vertical()
                    .max_height(120.0 * scale)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (idx, result) in self.debug_search_results.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(&result.label);
                                if ui.button("Add Cheat").clicked() {
                                    debug_add_cheat = Some(idx);
                                }
                            });
                        }
                    });
            }
        });
        if debug_toggle_pause {
            self.toggle_pause();
        }
        if debug_do_step_frame {
            self.debug_step_frame();
        }
        if debug_do_step_instruction {
            self.debug_step_instruction();
        }
        if let Some(v) = debug_add_bp {
            if !self.settings.breakpoints.contains(&v) {
                self.settings.breakpoints.push(v);
                save_settings(&self.settings);
            }
        }
        if let Some(idx) = debug_del_bp {
            if idx < self.settings.breakpoints.len() {
                self.settings.breakpoints.remove(idx);
                save_settings(&self.settings);
            }
        }
        if debug_do_search {
            self.run_debug_search();
        }
        if debug_disasm_pc {
            if let Some(emu) = &self.emu {
                self.disasm_addr = emu.cpu.pc;
                self.disasm_addr_text = format!("{:04X}", emu.cpu.pc);
            }
        }
        if let Some(idx) = debug_add_cheat {
            if let Some(result) = self.debug_search_results.get(idx) {
                let code = result.code.clone();
                self.cheats.push(CheatEntry {
                    name: String::new(),
                    code,
                    enabled: true,
                });
                self.save_cheats_sidecar();
            }
        }
        if let Some(addr) = debug_select_addr {
            self.debug_addr = addr;
            self.debug_addr_text = format!("{:04X}", addr);
        }
        if let Some(v) = debug_do_write {
            if let Some(emu) = &mut self.emu {
                let addr = self.debug_addr;
                match addr {
                    0x8000..=0x9FFF => {
                        emu.bus.debug_write_vram(self.debug_vram_bank, addr, v);
                    }
                    0xA000..=0xBFFF => {
                        emu.bus
                            .cheat_write_sram(self.debug_sram_bank as u8, addr, v);
                    }
                    0xC000..=0xDFFF => {
                        emu.bus.cheat_write_wram(self.debug_wram_bank, addr, v);
                    }
                    _ => {
                        emu.bus.cheat_write(addr, v);
                    }
                }
                self.video_dirty = true;
            }
        }
        if debug_add_watch {
            let start = self.debug_addr;
            let end = u16::from_str_radix(
                self.debug_watch_end_text.trim().trim_start_matches("0x"),
                16,
            )
            .unwrap_or(start);
            let range = (start.min(end), start.max(end));
            if !self.settings.watchpoints.contains(&range) {
                self.settings.watchpoints.push(range);
                save_settings(&self.settings);
                if let Some(emu) = &mut self.emu {
                    emu.bus.set_watchpoints(self.settings.watchpoints.clone());
                }
            }
        }
        if let Some(idx) = debug_del_watch {
            if idx < self.settings.watchpoints.len() {
                self.settings.watchpoints.remove(idx);
                save_settings(&self.settings);
                if let Some(emu) = &mut self.emu {
                    emu.bus.set_watchpoints(self.settings.watchpoints.clone());
                }
            }
        }
        if let Some(changed) = debug_filter {
            self.filter_debug_search(changed);
        }
        if debug_rewind_held {
            if let Some(bytes) = self.rewind_states.pop_back() {
                if let Some(emu) = &mut self.emu {
                    emu.bus.restore_snapshot_bytes(&mut emu.cpu, &bytes);
                    self.paused = true;
                    self.video_dirty = true;
                    self.rewind_last_presented = self.presented_frames;
                }
            }
        }

        centered_dialog(
            &ctx,
            "Disassembler",
            &mut self.show_disasm_window,
            &mut self.center_disasm_window,
            cascade_offset,
        )
        .auto_sized()
        .show(&ctx, |ui| {
            let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
            ui.set_min_size(egui::vec2(680.0 * scale, 0.0));
            if self.emu.is_none() {
                ui.label("No ROM loaded.");
                return;
            }
            if let Ok(v) = u16::from_str_radix(
                self.disasm_addr_text.trim().trim_start_matches("0x"),
                16,
            ) {
                self.disasm_addr = v;
            }
            let rom_bank = self.debug_rom_bank;
            let vram_bank = self.debug_vram_bank;
            let wram_bank = self.debug_wram_bank;
            let sram_bank = self.debug_sram_bank;
            ui.horizontal(|ui| {
                ui.label("Addr:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.disasm_addr_text)
                        .desired_width(70.0 * scale),
                );
                if ui.button("From PC").clicked() {
                    debug_disasm_pc = true;
                }
                if ui
                    .button(format!(
                        "Trace: {}",
                        if self.trace_on { "On" } else { "Off" }
                    ))
                    .clicked()
                {
                    self.trace_on = !self.trace_on;
                    if self.trace_on {
                        self.trace_lines.clear();
                    }
                }
                ui.label(format!(
                    "Banks R:{} V:{} W:{} S:{}",
                    rom_bank, vram_bank, wram_bank, sram_bank
                ));
            });
            if let Some(emu) = &self.emu {
                let bus = &emu.bus;
                let pc_now = emu.cpu.pc;
                let mut disasm_lines: Vec<(u16, String)> = Vec::new();
                let mut dis_addr = self.disasm_addr;
                for _ in 0..24 {
                    let read = |a: u16| {
                        bus.debug_read(a, rom_bank, vram_bank, wram_bank, sram_bank)
                    };
                    let (text, len) = accugb::disasm::disassemble_one(dis_addr, &read);
                    let mut bytes_hex = String::new();
                    for i in 0..len as u16 {
                        bytes_hex.push_str(&format!(
                            "{:02X} ",
                            bus.debug_read(
                                dis_addr.wrapping_add(i),
                                rom_bank,
                                vram_bank,
                                wram_bank,
                                sram_bank,
                            )
                        ));
                    }
                    let marker = if dis_addr == pc_now { ">" } else { " " };
                    disasm_lines.push((
                        dis_addr,
                        format!("{} {:04X} {:<11} {}", marker, dis_addr, bytes_hex, text),
                    ));
                    dis_addr = dis_addr.wrapping_add(len as u16);
                }
                for (line_addr, line) in &disasm_lines {
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(self.disasm_addr == *line_addr, line.clone())
                            .clicked()
                        {
                            debug_disasm_goto = Some(*line_addr);
                        }
                        if ui.button("PC").clicked() {
                            debug_disasm_setpc = Some(*line_addr);
                        }
                    });
                }
                if self.trace_on {
                    ui.label("Trace:");
                    egui::ScrollArea::vertical()
                        .max_height(140.0 * scale)
                        .auto_shrink([false, true])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for line in &self.trace_lines {
                                ui.label(line);
                            }
                        });
                }
            }
        });
        if let Some(addr) = debug_disasm_goto {
            self.disasm_addr = addr;
            self.disasm_addr_text = format!("{:04X}", addr);
        }
        if let Some(addr) = debug_disasm_setpc {
            if let Some(emu) = &mut self.emu {
                emu.cpu.pc = addr;
                self.video_dirty = true;
            }
        }

        centered_dialog(
            &ctx,
            "PPU Viewer",
            &mut self.show_ppu_window,
            &mut self.center_ppu_window,
            cascade_offset,
        )
        .auto_sized()
        .show(&ctx, |ui| {
            let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
            ui.set_min_size(egui::vec2(680.0 * scale, 0.0));
            if self.emu.is_none() {
                ui.label("No ROM loaded.");
                return;
            }
            let rom_bank = self.debug_rom_bank;
            let vram_bank = self.debug_vram_bank;
            let wram_bank = self.debug_wram_bank;
            let sram_bank = self.debug_sram_bank;
            let palette = self.gb_palette;
            ui.horizontal(|ui| {
                ui.label("View:");
                egui::ComboBox::from_id_salt("ppu_viewer_mode")
                    .selected_text(["Tiles", "Tilemaps", "Sprites"][self.ppu_viewer_mode as usize])
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.ppu_viewer_mode, 0u8, "Tiles");
                        ui.selectable_value(&mut self.ppu_viewer_mode, 1u8, "Tilemaps");
                        ui.selectable_value(&mut self.ppu_viewer_mode, 2u8, "Sprites");
                    });
                if self.ppu_viewer_mode == 1 {
                    ui.label("Tilemap:");
                    egui::ComboBox::from_id_salt("ppu_tilemap")
                        .selected_text(["9800", "9C00"][self.ppu_tilemap as usize])
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.ppu_tilemap, 0u8, "9800");
                            ui.selectable_value(&mut self.ppu_tilemap, 1u8, "9C00");
                        });
                }
                ui.label(format!(
                    "Banks R:{} V:{} W:{} S:{}",
                    rom_bank, vram_bank, wram_bank, sram_bank
                ));
            });
            if let Some(emu) = &self.emu {
                let bus = &emu.bus;
                let vram = bus.debug_vram();
                let oam = bus.debug_oam();
                let lcdc = bus.debug_read(0xFF40, rom_bank, vram_bank, wram_bank, sram_bank);
                let cgb = bus.is_cgb() || bus.is_compat();
                let mut key: u64 = 0xcbf29ce484222325;
                let mut mix = |b: u8| {
                    key ^= b as u64;
                    key = key.wrapping_mul(0x100000001b3);
                };
                for &b in vram.iter() {
                    mix(b);
                }
                if self.ppu_viewer_mode == 2 {
                    for &b in oam.iter() {
                        mix(b);
                    }
                }
                mix(lcdc);
                mix(self.ppu_viewer_mode);
                mix(self.ppu_tilemap);
                mix(vram_bank);
                for c in palette {
                    for b in c.to_be_bytes() {
                        mix(b);
                    }
                }
                if self.ppu_tex_key != key {
                    let img = build_ppu_viewer_image(
                        self.ppu_viewer_mode,
                        self.ppu_tilemap,
                        vram_bank,
                        vram,
                        oam,
                        lcdc,
                        cgb,
                        palette,
                    );
                    match &mut self.ppu_texture {
                        None => {
                            self.ppu_texture = Some(ctx.load_texture(
                                "ppu_viewer",
                                egui::ImageData::Color(Arc::new(img)),
                                egui::TextureOptions::NEAREST,
                            ));
                        }
                        Some(tex) => tex.set(img, egui::TextureOptions::NEAREST),
                    }
                    self.ppu_tex_key = key;
                }
                if let Some(tex) = &self.ppu_texture {
                    let (img_w, img_h) = match self.ppu_viewer_mode {
                        2 => {
                            let h = if lcdc & 0x04 != 0 { 16usize } else { 8 };
                            (128usize, 5 * h * 2)
                        }
                        _ => (256usize, 256usize),
                    };
                    let sized = egui::load::SizedTexture::new(
                        tex.id(),
                        egui::vec2(img_w as f32, img_h as f32),
                    );
                    ui.add(egui::Image::new(sized));
                }
                if self.ppu_viewer_mode == 2 {
                    egui::ScrollArea::vertical()
                        .max_height(120.0 * scale)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            for i in 0..40usize {
                                ui.label(format!(
                                    "{:02} Y:{:03} X:{:03} Tile:{:02X} Attr:{:02X}",
                                    i,
                                    oam[i * 4],
                                    oam[i * 4 + 1],
                                    oam[i * 4 + 2],
                                    oam[i * 4 + 3],
                                ));
                            }
                        });
                }
                ui.label("Palettes:");
                if cgb {
                    let (bg, obj) = bus.debug_cgb_palettes();
                    for (name, pals) in [("BG", bg), ("OBJ", obj)] {
                        ui.horizontal(|ui| {
                            ui.label(name);
                            for pal in 0..8 {
                                for c in 0..4 {
                                    let px = pals[pal * 4 + c];
                                    let col = egui::Color32::from_rgb(
                                        accugb::video::expand5(px & 0x1F),
                                        accugb::video::expand5((px >> 5) & 0x1F),
                                        accugb::video::expand5((px >> 10) & 0x1F),
                                    );
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(14.0 * scale, 14.0 * scale),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter()
                                        .rect_filled(rect, egui::CornerRadius::ZERO, col);
                                }
                                ui.add_space(6.0 * scale);
                            }
                        });
                    }
                } else {
                    for (name, reg) in [("BGP", 0xFF47u16), ("OBP0", 0xFF48), ("OBP1", 0xFF49)] {
                        let v = bus.debug_read(reg, rom_bank, vram_bank, wram_bank, sram_bank);
                        ui.horizontal(|ui| {
                            ui.label(name);
                            for c in 0..4 {
                                let shade = ((v >> (c * 2)) & 3) as usize;
                                let colu = palette[shade];
                                let col = egui::Color32::from_rgb(
                                    (colu >> 16) as u8,
                                    (colu >> 8) as u8,
                                    colu as u8,
                                );
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(14.0 * scale, 14.0 * scale),
                                    egui::Sense::hover(),
                                );
                                ui.painter()
                                    .rect_filled(rect, egui::CornerRadius::ZERO, col);
                            }
                        });
                    }
                }
            }
        });

        let mut link_listen = false;
        let mut link_connect = false;
        let mut link_disconnect = false;
        centered_dialog(
            &ctx,
            "Link Cable",
            &mut self.show_link_window,
            &mut self.center_link_window,
            cascade_offset,
        )
        .auto_sized()
        .show(&ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("IP:");
                if ui
                    .add(egui::TextEdit::singleline(&mut self.settings.link_ip))
                    .lost_focus()
                {
                    save_settings(&self.settings);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Port:");
                if ui
                    .add(egui::TextEdit::singleline(&mut self.settings.link_port))
                    .lost_focus()
                {
                    save_settings(&self.settings);
                }
            });
            if ui
                .checkbox(&mut self.settings.workboy, "WorkBoy keyboard")
                .changed()
            {
                save_settings(&self.settings);
            }
            ui.horizontal(|ui| {
                ui.label("Camera:");
                for (src, label) in [
                    (CameraSource::Synthetic, "Synthetic"),
                    (CameraSource::Webcam, "Webcam"),
                    (CameraSource::Image, "Image"),
                ] {
                    if ui
                        .selectable_label(self.settings.camera_source == src, label)
                        .clicked()
                    {
                        self.settings.camera_source = src;
                        save_settings(&self.settings);
                    }
                }
                if self.settings.camera_source == CameraSource::Image {
                    if ui.button("Camera image...").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Image", &["png", "jpg", "jpeg", "bmp", "gif"])
                            .pick_file()
                        {
                            self.settings.camera_image = p.to_string_lossy().into_owned();
                            save_settings(&self.settings);
                        }
                    }
                    ui.label(&self.settings.camera_image);
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Listen").clicked() {
                    link_listen = true;
                }
                if ui.button("Connect").clicked() {
                    link_connect = true;
                }
                if ui.button("Disconnect").clicked() {
                    link_disconnect = true;
                }
            });
            let status = self
                .link_status
                .lock()
                .map(|s| s.clone())
                .unwrap_or_default();
            ui.label(status);
        });
        if link_listen {
            self.link_start(true);
        }
        if link_connect {
            self.link_start(false);
        }
        if link_disconnect {
            self.link_disconnect();
        }

        let mut confirm_yes = false;
        let mut confirm_no = false;
        centered_dialog(
            &ctx,
            "Confirm Exit",
            &mut self.show_confirm_exit_window,
            &mut self.center_confirm_exit_window,
            cascade_offset,
        )
        .show(&ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.label("Are you sure you want to exit?");
                ui.horizontal(|ui| {
                    let total_w = 90.0 * 2.0 + ui.spacing().item_spacing.x;
                    ui.add_space(((ui.available_width() - total_w) / 2.0).max(0.0));
                    if ui
                        .add(egui::Button::new("Yes").min_size(egui::vec2(90.0, 36.0)))
                        .clicked()
                    {
                        confirm_yes = true;
                    }
                    if ui
                        .add(egui::Button::new("No").min_size(egui::vec2(90.0, 36.0)))
                        .clicked()
                    {
                        confirm_no = true;
                    }
                });
            });
        });
        if confirm_yes {
            self.show_confirm_exit_window = false;
            self.exit_confirmed = true;
            self.exit_requested = true;
        }
        if confirm_no {
            self.show_confirm_exit_window = false;
            self.exit_confirmed = false;
        }
    }
}

fn recent_roms_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|dir| dir.join(".recent_roms")))
        .unwrap_or_else(|| PathBuf::from("recent_roms.txt"))
}

fn load_recent_roms() -> Vec<PathBuf> {
    let text = match fs::read_to_string(recent_roms_path()) {
        Ok(text) => text,
        Err(_) => {
            match fs::read_to_string(recent_roms_path().with_file_name("recent_roms.txt")) {
                Ok(text) => text,
                Err(_) => return Vec::new(),
            }
        }
    };
    let mut recents = Vec::new();
    for line in text.lines() {
        let path = PathBuf::from(line.trim());
        if !path.as_os_str().is_empty() && !recents.contains(&path) {
            recents.push(path);
        }
        if recents.len() >= 10 {
            break;
        }
    }
    recents
}

fn save_recent_roms(recents: &[PathBuf]) {
    let text = recents
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join("\n");
    let _ = fs::write(recent_roms_path(), text);
}

fn settings_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|dir| dir.join("accugb.cfg")))
        .unwrap_or_else(|| PathBuf::from("settings.txt"))
}

// legacy settings.txt format
fn load_settings() -> Settings {
    let mut settings = Settings::default();
    let text = match fs::read_to_string(settings_path()) {
        Ok(text) => text,
        Err(_) => match fs::read_to_string(settings_path().with_file_name("settings.txt")) {
            Ok(text) => text,
            Err(_) => return settings,
        },
    };
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if let Some(rest) = key.strip_prefix("input_p") {
            if let Some((p_str, action)) = rest.split_once('_') {
                if let (Ok(p), Some(a)) = (
                    p_str.parse::<usize>(),
                    INPUT_ACTION_IDS.iter().position(|x| *x == action),
                ) {
                    if (1..=4).contains(&p) {
                        settings.input[p - 1][a] = value.to_owned();
                    }
                }
            }
            continue;
        }
        if let Some(rest) = key.strip_prefix("watchpoint_") {
            if let Ok(idx) = rest.parse::<usize>() {
                while settings.watchpoints.len() <= idx {
                    settings.watchpoints.push((0, 0));
                }
                let parsed = if let Some((a, b)) = value.split_once('-') {
                    match (
                        u16::from_str_radix(a.trim(), 16),
                        u16::from_str_radix(b.trim(), 16),
                    ) {
                        (Ok(start), Ok(end)) => Some((start, end)),
                        _ => None,
                    }
                } else {
                    u16::from_str_radix(value.trim(), 16)
                        .ok()
                        .map(|v| (v, v))
                };
                if let Some(range) = parsed {
                    settings.watchpoints[idx] = range;
                }
            }
            continue;
        }
        if let Some(rest) = key.strip_prefix("breakpoint_") {
            if let Ok(idx) = rest.parse::<usize>() {
                while settings.breakpoints.len() <= idx {
                    settings.breakpoints.push(0);
                }
                if let Ok(v) = u16::from_str_radix(value.trim(), 16) {
                    settings.breakpoints[idx] = v;
                }
            }
            continue;
        }
        if let Some(rest) = key.strip_prefix("hotkey_") {
            let legacy_idx = match rest {
                "recent_0" => Some(2),
                "save_state_1" => Some(5),
                "load_state_1" => Some(6),
                _ => None,
            };
            if let Some(idx) = HOTKEY_IDS.iter().position(|x| *x == rest) {
                if let Some(binding) = parse_hotkey(value) {
                    if idx < settings.hotkeys.len() {
                        settings.hotkeys[idx] = if is_grouped_hotkey(idx) {
                            binding.into_iter().take(1).collect()
                        } else {
                            binding
                        };
                    }
                }
            } else if let Some(idx) = legacy_idx {
                if let Some(binding) = parse_hotkey(value) {
                    if idx < settings.hotkeys.len() {
                        settings.hotkeys[idx] = binding.into_iter().take(1).collect();
                    }
                }
            }
            continue;
        }
        match (key, value) {
            ("pause_on_lost_focus", "true") => settings.pause_on_lost_focus = true,
            ("pause_on_lost_focus", "false") => settings.pause_on_lost_focus = false,
            ("show_fps", "window") => settings.show_fps = ShowFps::Window,
            ("show_fps", "overlay") => settings.show_fps = ShowFps::Overlay,
            ("show_fps", "off") => settings.show_fps = ShowFps::Off,
            ("fps_overlay_position", "top_left") => {
                settings.fps_overlay_position = FpsOverlayPosition::TopLeft
            }
            ("fps_overlay_position", "top_right") => {
                settings.fps_overlay_position = FpsOverlayPosition::TopRight
            }
            ("fps_overlay_position", "bottom_left") => {
                settings.fps_overlay_position = FpsOverlayPosition::BottomLeft
            }
            ("fps_overlay_position", "bottom_right") => {
                settings.fps_overlay_position = FpsOverlayPosition::BottomRight
            }
            ("confirm_on_exit", "true") => settings.confirm_on_exit = true,
            ("confirm_on_exit", "false") => settings.confirm_on_exit = false,
            ("autosave_sram", "true") => settings.autosave_sram = true,
            ("autosave_sram", "false") => settings.autosave_sram = false,
            ("check_updates_on_startup", "true") => {
                settings.check_updates_on_startup = true
            }
            ("check_updates_on_startup", "false") => {
                settings.check_updates_on_startup = false
            }
            ("theme", slug) => {
                if let Some(theme) = ThemeKind::from_slug(slug) {
                    settings.theme = theme;
                }
            }
            ("rtc", "sync") => settings.rtc = RtcMode::SyncToSystemClock,
            ("rtc", "accurate") => settings.rtc = RtcMode::Accurate,
            ("boot", "custom") => settings.boot = BootMode::Custom,
            ("boot", "built-in") => settings.boot = BootMode::BuiltIn,
            ("boot", "boot-rom") => settings.boot = BootMode::BootRom,
            ("boot_directory", value) => settings.boot_directory = value.to_owned(),
            ("roms_directory", value) => settings.roms_directory = value.to_owned(),
            ("saves_directory", value) => settings.saves_directory = value.to_owned(),
            ("savestates_directory", value) => {
                settings.savestates_directory = value.to_owned()
            }
            ("screenshots_directory", value) => {
                settings.screenshots_directory = value.to_owned()
            }
            ("link_ip", value) => settings.link_ip = value.to_owned(),
            ("link_port", value) => settings.link_port = value.to_owned(),
            ("allow_opposites", "true") => settings.allow_opposites = true,
            ("allow_opposites", "false") => settings.allow_opposites = false,
            ("mouse_tilt", "true") => settings.mouse_tilt = true,
            ("mouse_tilt", "false") => settings.mouse_tilt = false,
            ("workboy", "true") => settings.workboy = true,
            ("workboy", "false") => settings.workboy = false,
            ("camera_source", "webcam") => settings.camera_source = CameraSource::Webcam,
            ("camera_source", "image") => settings.camera_source = CameraSource::Image,
            ("camera_source", _) => settings.camera_source = CameraSource::Synthetic,
            ("camera_image", value) => settings.camera_image = value.to_owned(),
            ("audio_enabled", "true") => settings.audio_enabled = true,
            ("audio_enabled", "false") => settings.audio_enabled = false,
            ("hp_filter", "accurate") => {
                settings.hp_filter = accugb::apu::HighPassMode::Accurate
            }
            ("hp_filter", "preserve_waveform") => {
                settings.hp_filter = accugb::apu::HighPassMode::PreserveWaveform
            }
            ("hp_filter", "none") => settings.hp_filter = accugb::apu::HighPassMode::Off,
            ("volume", value) => {
                if let Ok(v) = value.parse::<u32>() {
                    settings.volume = v.min(100);
                }
            }
            ("interference_volume", value) => {
                if let Ok(v) = value.parse::<u32>() {
                    settings.interference_volume = v.min(100);
                }
            }
            ("audio_depth", "8") => settings.audio_depth = 8,
            ("audio_depth", "16") => settings.audio_depth = 16,
            ("audio_depth", "24") => settings.audio_depth = 24,
            ("audio_depth", "32") => settings.audio_depth = 32,
            ("sample_rate", "auto") => settings.sample_rate = 0,
            ("sample_rate", value) => {
                if let Ok(v) = value.parse::<u64>() {
                    if [11025, 22050, 24000, 44100, 48000, 96000].contains(&v) {
                        settings.sample_rate = v;
                    }
                }
            }
            ("fullscreen", "true") => settings.fullscreen = true,
            ("fullscreen", "false") => settings.fullscreen = false,
            ("enable_intro", "true") => settings.enable_intro = true,
            ("enable_intro", "false") => settings.enable_intro = false,
            ("disable_sgb_colors", "true") => settings.disable_sgb_colors = true,
            ("disable_sgb_colors", "false") => settings.disable_sgb_colors = false,
            ("sgb_border", "true") => settings.sgb_border = true,
            ("sgb_border", "false") => settings.sgb_border = false,
            ("frame_blend", "simple") => settings.frame_blend = accugb::video::FrameBlend::Simple,
            ("frame_blend", "dmg") => settings.frame_blend = accugb::video::FrameBlend::Dmg,
            ("frame_blend", "gbc") => settings.frame_blend = accugb::video::FrameBlend::Gbc,
            ("frame_blend", "auto_lcd") => {
                settings.frame_blend = accugb::video::FrameBlend::AutoLcd
            }
            ("frame_blend", "mgb") => settings.frame_blend = accugb::video::FrameBlend::Mgb,
            ("frame_blend", "off") => settings.frame_blend = accugb::video::FrameBlend::Off,
            ("pixel_aspect_ratio", "8:7") => {
                settings.pixel_aspect = accugb::video::PixelAspect::Ratio8To7
            }
            ("pixel_aspect_ratio", "3:2") => {
                settings.pixel_aspect = accugb::video::PixelAspect::Ratio3To2
            }
            ("pixel_aspect_ratio", "1:1") => {
                settings.pixel_aspect = accugb::video::PixelAspect::Ratio1To1
            }
            ("gbc_lcd_colors", "bgb_1.5") => {
                settings.gbc_lcd_colors = accugb::video::GbcLcdColors::Bgb15
            }
            ("gbc_lcd_colors", "bgb_1.6") => {
                settings.gbc_lcd_colors = accugb::video::GbcLcdColors::Bgb16
            }
            ("gbc_lcd_colors", "gbc") => {
                settings.gbc_lcd_colors = accugb::video::GbcLcdColors::Gbc
            }
            ("gbc_lcd_colors", "custom_lut") => {
                settings.gbc_lcd_colors = accugb::video::GbcLcdColors::CustomLut
            }
            ("gbc_lcd_colors", "uncorrected") => {
                settings.gbc_lcd_colors = accugb::video::GbcLcdColors::Uncorrected
            }
            ("borders", "custom") => settings.borders = accugb::video::BorderSource::Custom,
            ("borders", "built-in") => settings.borders = accugb::video::BorderSource::BuiltIn,
            ("gb_colors", slug) => {
                settings.gb_colors = match slug {
                    "bgb_0.3" => accugb::video::GbColors::Bgb03,
                    "bgb" => accugb::video::GbColors::Bgb,
                    "monochrome" => accugb::video::GbColors::Monochrome,
                    "no_gmb" => accugb::video::GbColors::NoGmb,
                    "gb_light" => accugb::video::GbColors::GbLight,
                    "gb_kiosk" => accugb::video::GbColors::GbKiosk,
                    "kigb" => accugb::video::GbColors::KiGb,
                    "yellow" => accugb::video::GbColors::Yellow,
                    "red" => accugb::video::GbColors::Red,
                    "blue" => accugb::video::GbColors::Blue,
                    "greys_contrast" => accugb::video::GbColors::GreysContrast,
                    "mgb" => accugb::video::GbColors::Mgb,
                    "custom" => accugb::video::GbColors::Custom,
                    _ => accugb::video::GbColors::Dmg,
                }
            }
            ("debug_profile", "true") => settings.debug_profile = true,
            ("debug_profile", "false") => settings.debug_profile = false,
            ("speed", value) => {
                if let Ok(v) = value.parse::<u32>() {
                    settings.speed_percent = v.clamp(1, 1000);
                }
            }
            ("borders_directory", value) => settings.borders_directory = value.to_owned(),
            ("gb_colors_file", value) => settings.gb_colors_file = value.to_owned(),
            ("gbc_lut_file", value) => settings.gbc_lut_file = value.to_owned(),
            _ => {}
        }
    }
    settings
}

fn save_settings(settings: &Settings) {
    let show_fps = match settings.show_fps {
        ShowFps::Off => "off",
        ShowFps::Window => "window",
        ShowFps::Overlay => "overlay",
    };
    let fps_overlay_position = match settings.fps_overlay_position {
        FpsOverlayPosition::TopLeft => "top_left",
        FpsOverlayPosition::TopRight => "top_right",
        FpsOverlayPosition::BottomLeft => "bottom_left",
        FpsOverlayPosition::BottomRight => "bottom_right",
    };
    let theme = settings.theme.slug();
    let rtc = match settings.rtc {
        RtcMode::Accurate => "accurate",
        RtcMode::SyncToSystemClock => "sync",
    };
    let boot = match settings.boot {
        BootMode::BuiltIn => "built-in",
        BootMode::Custom => "custom",
        BootMode::BootRom => "boot-rom",
    };
    let hp_filter = match settings.hp_filter {
        accugb::apu::HighPassMode::Accurate => "accurate",
        accugb::apu::HighPassMode::PreserveWaveform => "preserve_waveform",
        accugb::apu::HighPassMode::Off => "none",
    };
    let sample_rate = if settings.sample_rate == 0 {
        "auto".to_owned()
    } else {
        settings.sample_rate.to_string()
    };
    let mut text = format!(
        "pause_on_lost_focus={}\nshow_fps={}\nfps_overlay_position={}\nconfirm_on_exit={}\nautosave_sram={}\ncheck_updates_on_startup={}\ntheme={}\nrtc={}\nboot={}\nboot_directory={}\nroms_directory={}\nsaves_directory={}\nsavestates_directory={}\nscreenshots_directory={}\nlink_ip={}\nlink_port={}\nallow_opposites={}\nmouse_tilt={}\nworkboy={}\ncamera_source={}\ncamera_image={}\n",
        settings.pause_on_lost_focus,
        show_fps,
        fps_overlay_position,
        settings.confirm_on_exit,
        settings.autosave_sram,
        settings.check_updates_on_startup,
        theme,
        rtc,
        boot,
        settings.boot_directory,
        settings.roms_directory,
        settings.saves_directory,
        settings.savestates_directory,
        settings.screenshots_directory,
        settings.link_ip,
        settings.link_port,
        settings.allow_opposites,
        settings.mouse_tilt,
        settings.workboy,
        match settings.camera_source {
            CameraSource::Synthetic => "synthetic",
            CameraSource::Webcam => "webcam",
            CameraSource::Image => "image",
        },
        settings.camera_image,
    );
    for (p, player) in settings.input.iter().enumerate() {
        for (a, id) in player.iter().enumerate() {
            text.push_str(&format!("input_p{}_{}={}\n", p + 1, INPUT_ACTION_IDS[a], id));
        }
    }
    for (idx, binding) in settings.hotkeys.iter().enumerate() {
        if let Some(id) = HOTKEY_IDS.get(idx) {
            text.push_str(&format!("hotkey_{}={}\n", id, hotkey_display(binding)));
        }
    }
    text.push_str(&format!(
        "audio_enabled={}\nhp_filter={}\nvolume={}\ninterference_volume={}\naudio_depth={}\nsample_rate={}\n",
        settings.audio_enabled,
        hp_filter,
        settings.volume,
        settings.interference_volume,
        settings.audio_depth,
        sample_rate,
    ));
    let frame_blend = match settings.frame_blend {
        accugb::video::FrameBlend::Off => "off",
        accugb::video::FrameBlend::Simple => "simple",
        accugb::video::FrameBlend::Dmg => "dmg",
        accugb::video::FrameBlend::Gbc => "gbc",
        accugb::video::FrameBlend::AutoLcd => "auto_lcd",
        accugb::video::FrameBlend::Mgb => "mgb",
    };
    let pixel_aspect_ratio = match settings.pixel_aspect {
        accugb::video::PixelAspect::Ratio1To1 => "1:1",
        accugb::video::PixelAspect::Ratio8To7 => "8:7",
        accugb::video::PixelAspect::Ratio3To2 => "3:2",
    };
    let gbc_lcd_colors = match settings.gbc_lcd_colors {
        accugb::video::GbcLcdColors::Uncorrected => "uncorrected",
        accugb::video::GbcLcdColors::Bgb15 => "bgb_1.5",
        accugb::video::GbcLcdColors::Bgb16 => "bgb_1.6",
        accugb::video::GbcLcdColors::Gbc => "gbc",
        accugb::video::GbcLcdColors::CustomLut => "custom_lut",
    };
    let borders = match settings.borders {
        accugb::video::BorderSource::BuiltIn => "built-in",
        accugb::video::BorderSource::Custom => "custom",
    };
    let gb_colors = match settings.gb_colors {
        accugb::video::GbColors::Bgb03 => "bgb_0.3",
        accugb::video::GbColors::Bgb => "bgb",
        accugb::video::GbColors::Monochrome => "monochrome",
        accugb::video::GbColors::NoGmb => "no_gmb",
        accugb::video::GbColors::GbLight => "gb_light",
        accugb::video::GbColors::GbKiosk => "gb_kiosk",
        accugb::video::GbColors::KiGb => "kigb",
        accugb::video::GbColors::Yellow => "yellow",
        accugb::video::GbColors::Red => "red",
        accugb::video::GbColors::Blue => "blue",
        accugb::video::GbColors::GreysContrast => "greys_contrast",
        accugb::video::GbColors::Dmg => "dmg",
        accugb::video::GbColors::Mgb => "mgb",
        accugb::video::GbColors::Custom => "custom",
    };
    text.push_str(&format!(
        "enable_intro={}\ndisable_sgb_colors={}\nsgb_border={}\nframe_blend={}\npixel_aspect_ratio={}\ngbc_lcd_colors={}\nborders={}\ngb_colors={}\nborders_directory={}\ngb_colors_file={}\ngbc_lut_file={}\n",
        settings.enable_intro,
        settings.disable_sgb_colors,
        settings.sgb_border,
        frame_blend,
        pixel_aspect_ratio,
        gbc_lcd_colors,
        borders,
        gb_colors,
        settings.borders_directory,
        settings.gb_colors_file,
        settings.gbc_lut_file,
    ));
    text.push_str(&format!("speed={}\n", settings.speed_percent));
    text.push_str(&format!("fullscreen={}\n", settings.fullscreen));
    text.push_str(&format!("debug_profile={}\n", settings.debug_profile));
    text.push_str(&format!("breakpoint_count={}\n", settings.breakpoints.len()));
    for (idx, bp) in settings.breakpoints.iter().enumerate() {
        text.push_str(&format!("breakpoint_{}={:04X}\n", idx, bp));
    }
    text.push_str(&format!("watchpoint_count={}\n", settings.watchpoints.len()));
    for (idx, (start, end)) in settings.watchpoints.iter().enumerate() {
        text.push_str(&format!("watchpoint_{}={:04X}-{:04X}\n", idx, start, end));
    }
    let _ = fs::write(settings_path(), text);
}

fn recent_display_name(path: &std::path::Path) -> String {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let end = name
        .find('(')
        .or_else(|| name.rfind('.'))
        .unwrap_or(name.len());
    let truncated = name[..end].trim_end();
    if truncated.is_empty() {
        name
    } else {
        truncated.to_owned()
    }
}

fn screenshot_path_format(path: &std::path::Path) -> (PathBuf, image::ImageFormat) {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg") | Some("jpeg") => (path.to_path_buf(), image::ImageFormat::Jpeg),
        Some("bmp") => (path.to_path_buf(), image::ImageFormat::Bmp),
        Some("png") => (path.to_path_buf(), image::ImageFormat::Png),
        _ => (path.with_extension("png"), image::ImageFormat::Png),
    }
}



fn read_rom_bytes(path: &std::path::Path) -> Option<Vec<u8>> {
    let data = fs::read(path).ok()?;
    let is_zip = path
        .extension()
        .map_or(false, |ext| ext.eq_ignore_ascii_case("zip"));
    if !is_zip {
        return Some(data);
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data)).ok()?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).ok()?;
        let name = entry.name().to_ascii_lowercase();
        if name.ends_with(".gb") || name.ends_with(".gbc") || name.ends_with(".bin") {
            let mut buf = Vec::new();
            use std::io::Read;
            entry.read_to_end(&mut buf).ok()?;
            return Some(buf);
        }
    }
    None
}

fn slot_path(
    rom_path: &std::path::Path,
    index: usize,
    savestates_directory: &str,
) -> PathBuf {
    if savestates_directory.is_empty() {
        let mut os = rom_path.as_os_str().to_owned();
        os.push(format!(".state{}", index + 1));
        PathBuf::from(os)
    } else {
        PathBuf::from(savestates_directory).join(format!(
            "{}.state{}",
            rom_path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            index + 1
        ))
    }
}

fn save_slot_file(
    rom_path: &std::path::Path,
    index: usize,
    bytes: &[u8],
    savestates_directory: &str,
) {
    let slot_file = slot_path(rom_path, index, savestates_directory);
    let mut tmp_os = slot_file.as_os_str().to_owned();
    tmp_os.push(".tmp");
    let tmp = PathBuf::from(tmp_os);
    let _ = fs::write(&tmp, bytes).and_then(|()| fs::rename(&tmp, &slot_file));
}

fn pick_rom_file(roms_directory: &str) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title("Open Game Boy ROM")
        .add_filter("Game Boy ROM", &["gb", "gbc", "bin", "zip"]);
    if !roms_directory.is_empty() {
        dialog = dialog.set_directory(roms_directory);
    }
    dialog.pick_file()
}

#[cfg(windows)]
fn boot_held_now(bindings: &[String; 8]) -> Option<u8> {
    let s = keyboard_state::poll(bindings);
    let mut held: u8 = 0;
    if s[0] { held |= 0x10; }
    if s[1] { held |= 0x20; }
    if s[2] { held |= 0x40; }
    if s[3] { held |= 0x80; }
    if s[4] { held |= 0x01; }
    if s[5] { held |= 0x02; }
    if s[6] { held |= 0x04; }
    if s[7] { held |= 0x08; }
    if held != 0 { Some(held) } else { None }
}

#[cfg(not(windows))]
fn boot_held_now(key_snap: &Arc<[AtomicBool; 8]>) -> Option<u8> {
    let s: [bool; 8] = std::array::from_fn(|i| key_snap[i].load(Ordering::Relaxed));
    let mut held: u8 = 0;
    if s[0] { held |= 0x10; }
    if s[1] { held |= 0x20; }
    if s[2] { held |= 0x40; }
    if s[3] { held |= 0x80; }
    if s[4] { held |= 0x01; }
    if s[5] { held |= 0x02; }
    if s[6] { held |= 0x04; }
    if s[7] { held |= 0x08; }
    if held != 0 { Some(held) } else { None }
}

// boot up emulation loop!
fn make_emulation(
    cartridge: Cartridge,
    console: ConsoleKind,
    revision: RevisionKind,
    settings: &Settings,
    _key_snap: &Arc<[AtomicBool; 8]>,
) -> (Cpu, MemoryBus) {
    let cart_cgb = cartridge.cgb_flag() & 0x80 != 0;
    let effective_console = match console {
        ConsoleKind::Auto => {
            if cart_cgb {
                ConsoleKind::Cgb
            } else if cartridge.sgb_flag() {
                ConsoleKind::Sgb
            } else {
                ConsoleKind::Dmg
            }
        }
        other => other,
    };
    let (console_cgb_flag, cgb0, dmg0, agb_flag, sgb_flag, sgb2_flag) =
        match effective_console {
            ConsoleKind::Dmg => (
                false,
                false,
                revision == RevisionKind::Dmg0,
                false,
                false,
                false,
            ),
            ConsoleKind::Sgb => (
                false,
                false,
                false,
                false,
                true,
                revision == RevisionKind::Sgb2,
            ),
            ConsoleKind::Cgb => (
                true,
                matches!(
                    revision,
                    RevisionKind::Cgb0
                        | RevisionKind::CgbA
                        | RevisionKind::CgbB
                        | RevisionKind::Cgb
                ),
                false,
                false,
                false,
                false,
            ),
            ConsoleKind::Agb => (true, false, false, true, false, false),
            ConsoleKind::Auto => unreachable!(),
        };
    let boot_rom: Option<Vec<u8>> =
        if settings.boot == BootMode::Custom && !settings.boot_directory.is_empty() {
            let (file_name, expected_len) = match effective_console {
                ConsoleKind::Dmg => match revision {
                    RevisionKind::Dmg0 => ("dmg0.bin", 256usize),
                    RevisionKind::Mgb => ("mgb.bin", 256usize),
                    _ => ("dmg.bin", 256usize),
                },
                ConsoleKind::Sgb => {
                    if revision == RevisionKind::Sgb2 {
                        ("sgb2.bin", 256usize)
                    } else {
                        ("sgb.bin", 256usize)
                    }
                }
                ConsoleKind::Cgb => {
                    if revision == RevisionKind::Cgb0 {
                        ("cgb0.bin", 2048usize)
                    } else {
                        ("cgb.bin", 2048usize)
                    }
                }
                ConsoleKind::Agb => {
                    if revision == RevisionKind::Agb0 {
                        ("agb0.bin", 2048usize)
                    } else {
                        ("agb.bin", 2048usize)
                    }
                }
                ConsoleKind::Auto => unreachable!(),
            };
            let path = std::path::Path::new(&settings.boot_directory).join(file_name);
            match fs::read(&path) {
                Ok(bytes) if bytes.len() == expected_len => Some(bytes),
                Ok(mut bytes) if expected_len == 2048 && bytes.len() == 2304 => {
                    bytes.drain(0x100..0x200);
                    Some(bytes)
                }
                Ok(bytes) => {
                    eprintln!(
                        "custom boot file '{}' has unexpected size {} (expected {})",
                        path.display(),
                        bytes.len(),
                        expected_len
                    );
                    None
                }
                Err(e) => {
                    eprintln!("failed to read custom boot file '{}': {e}", path.display());
                    None
                }
            }
        } else if settings.boot == BootMode::BootRom {
            match effective_console {
                ConsoleKind::Dmg => Some(
                    if dmg0 {
                        accugb::bootroms::DMG0_BOOT_ROM.to_vec()
                    } else {
                        accugb::bootroms::DMG_BOOT_ROM.to_vec()
                    },
                ),
                ConsoleKind::Cgb => Some(accugb::bootroms::CGB_BOOT_ROM.to_vec()),
                _ => None,
            }
        } else {
            None
        };
    let cpu = if boot_rom.is_some() {
        Cpu::new()
    } else {
        match effective_console {
            ConsoleKind::Dmg => match revision {
                RevisionKind::Dmg0 => Cpu::new_dmg0_post_boot(),
                RevisionKind::Mgb => Cpu::new_mgb_post_boot(),
                _ => Cpu::new_dmg_post_boot(),
            },
            ConsoleKind::Sgb => Cpu::new_sgb_post_boot(sgb2_flag),
            ConsoleKind::Cgb => {
                if cart_cgb {
                    Cpu::new_cgb_post_boot()
                } else {
                    Cpu::new_cgb_compat_post_boot(cartridge.compat_boot_b())
                }
            }
            ConsoleKind::Agb => {
                if cart_cgb {
                    Cpu::new_agb_post_boot()
                } else {
                    Cpu::new_agb_compat_post_boot(cartridge.compat_boot_b())
                }
            }
            ConsoleKind::Auto => unreachable!(),
        }
    };
    #[cfg(windows)]
    let boot_held = boot_held_now(&settings.input[0]);
    #[cfg(not(windows))]
    let boot_held = boot_held_now(_key_snap);
    let mut bus = MemoryBus::new_with_model_and_boot_joypad(
        cartridge,
        boot_rom,
        console_cgb_flag,
        boot_held,
        cgb0,
        dmg0,
        agb_flag,
        sgb_flag,
        sgb2_flag,
        settings.enable_intro,
    );
    if settings.workboy {
        bus.set_workboy_enabled(true);
    }
    if effective_console == ConsoleKind::Cgb {
        let rev: u8 = match revision {
            RevisionKind::Cgb0 => 0,
            RevisionKind::CgbA => 1,
            RevisionKind::CgbB => 2,
            RevisionKind::Cgb => 3,
            RevisionKind::CgbD => 4,
            _ => 5,
        };
        bus.set_cgb_revision(rev);
    }
    bus.set_rtc_sync_to_system(settings.rtc == RtcMode::SyncToSystemClock);
    let clock_hz = match (effective_console, revision) {
        (ConsoleKind::Sgb, RevisionKind::SgbNtsc) => 21_477_272 / 5,
        (ConsoleKind::Sgb, RevisionKind::SgbPal) => 21_281_370 / 5,
        _ => 4_194_304,
    };
    bus.set_clock_hz(clock_hz);
    (cpu, bus)
}

// gamepad vs joypad!
fn install_input_poller(
    bus: &mut MemoryBus,
    focused: &Arc<AtomicBool>,
    _key_snap: &Arc<[AtomicBool; 8]>,
    _input_bindings: &Arc<Mutex<[[String; 8]; 4]>>,
    gamepad_state: &Arc<Mutex<[accugb::gamepad::GamepadSlotState; 4]>>,
) {
    #[cfg(windows)]
    bus.set_input_poller(Box::new({
        let focused = Arc::clone(focused);
        let input_bindings = Arc::clone(_input_bindings);
        let gamepad_state = Arc::clone(gamepad_state);
        let calls = std::cell::Cell::new(0u64);
        let cached = std::cell::Cell::new([false; 8]);
        let resolved = std::cell::RefCell::new((
            std::array::from_fn(|_| String::new()),
            [(0u8, 0u8); 8],
        ));
        move || {
            calls.set(calls.get() + 1);
            if calls.get() % 64 == 1 {
                let mut states = if focused.load(Ordering::Relaxed) {
                    match input_bindings.lock() {
                        Ok(b) => {
                            let mut cache = resolved.borrow_mut();
                            if cache.0 != b[0] {
                                cache.0 = b[0].clone();
                                cache.1 = std::array::from_fn(|i| {
                                    bindable_keys()
                                        .iter()
                                        .find(|d| d.id == b[0][i])
                                        .map_or((0, 0), |d| (d.vk, d.vk_alt))
                                });
                            }
                            keyboard_state::poll_vks(&cache.1)
                        }
                        Err(_) => [false; 8],
                    }
                } else {
                    [false; 8]
                };
                if let Ok(g) = gamepad_state.lock() {
                    for i in 0..8 {
                        states[i] |= g[0].buttons[i];
                    }
                }
                cached.set(states);
            }
            cached.get()
        }
    }));
    #[cfg(not(windows))]
    bus.set_input_poller(Box::new({
        let focused = Arc::clone(focused);
        let key_snap = Arc::clone(_key_snap);
        let gamepad_state = Arc::clone(gamepad_state);
        move || {
            if focused.load(Ordering::Relaxed) {
                let mut states = std::array::from_fn(|i| key_snap[i].load(Ordering::Relaxed));
                if let Ok(g) = gamepad_state.lock() {
                    for i in 0..8 {
                        states[i] |= g[0].buttons[i];
                    }
                }
                states
            } else {
                [false; 8]
            }
        }
    }));
}

fn window_title_for(rom_path: Option<&std::path::Path>) -> String {
    match rom_path {
        Some(path) => format!(
            "AccuGB {}: {}",
            env!("CARGO_PKG_VERSION"),
            recent_display_name(path)
        ),
        None => format!("AccuGB {}", env!("CARGO_PKG_VERSION")),
    }
}

fn display_size(sgb_mode: bool, sgb_border: bool) -> (usize, usize) {
    if sgb_mode && sgb_border {
        (256usize, 224usize)
    } else {
        (SCREEN_WIDTH, SCREEN_HEIGHT)
    }
}

fn install_button_font(ctx: &egui::Context) {
    const FONT_NAME: &str = "early_gameboy";
    let family = egui::FontFamily::Name(FONT_NAME.into());

    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        FONT_NAME.to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/Early Gameboy.ttf"
        ))),
    );
    let mut family_fonts = vec![FONT_NAME.to_owned()];
    if let Some(fallback) = fonts.families.get(&egui::FontFamily::Proportional) {
        family_fonts.extend(fallback.iter().cloned());
    }
    fonts.families.insert(family.clone(), family_fonts);
    ctx.set_fonts(fonts);

    ctx.all_styles_mut(|style| {
        let size = style
            .text_styles
            .get(&egui::TextStyle::Button)
            .map_or(14.0, |font_id| font_id.size);
        let font_id = egui::FontId::new(size, family.clone());
        style
            .text_styles
            .insert(egui::TextStyle::Button, font_id.clone());
        style.override_font_id = Some(font_id);
    });
}

// app boot and main loop!!
fn main() {
    let window_title = window_title_for(None);

    let focused = Arc::new(AtomicBool::new(false));
    let key_snap: Arc<[AtomicBool; 8]> =
        Arc::new(std::array::from_fn(|_| AtomicBool::new(false)));

    let settings = load_settings();
    let audio = start_audio_stream(requested_sample_rate(settings.sample_rate));

    #[cfg(windows)]
    timer_resolution::raise();

    let (disp_w, disp_h) = display_size(false, true);
    let disp_scale = 6usize;

    let icon_data = image::load_from_memory(include_bytes!("../assets/accugb.png"))
        .ok()
        .map(|img| {
            let rgba = img.into_rgba8();
            let (w, h) = rgba.dimensions();
            egui::IconData {
                rgba: rgba.into_raw(),
                width: w,
                height: h,
            }
        });
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(&window_title)
        .with_inner_size([
            (disp_w * disp_scale) as f32,
            (disp_h * disp_scale) as f32 + MENU_BUTTON_HEIGHT + 20.0,
        ]);
    if let Some(icon) = icon_data {
        viewport = viewport.with_icon(icon);
    }

    let check_updates_on_startup = settings.check_updates_on_startup;
    let prof_on_init = std::env::var_os("ACCUGB_PROFILE").is_some() || settings.debug_profile;
    let fullscreen_init = settings.fullscreen;
    let app = App {
        emu: None,
        sav_path: PathBuf::new(),
        serial_cursor: 0,
        audio,
        texture: None,
        rgba: vec![0; disp_w * disp_h * 4],
        sgb_frame: Vec::new(),
        disp_w,
        disp_h,
        gb_palette: accugb::video::DMG_PALETTE,
        gbc_lut: None,
        custom_border: None,
        video_cache_key: String::new(),
        blend_prev: Vec::new(),
        blend_ready: false,
        presented_frames: 0,
        blended_frames: 0,
        video_dirty: true,
        focused,
        key_snap,
        window_title: window_title.clone(),
        rom_path: None,
        recent_roms: load_recent_roms(),
        save_states: HashMap::new(),
        undo_snapshot: None,
        paused: false,
        show_updates_window: check_updates_on_startup,
        show_about_window: false,
        center_updates_window: check_updates_on_startup,
        center_about_window: false,
        show_general_window: false,
        show_directories_window: false,
        show_input_window: false,
        show_audio_window: false,
        show_video_window: false,
        center_general_window: false,
        center_directories_window: false,
        center_input_window: false,
        center_audio_window: false,
        center_video_window: false,
        show_link_window: false,
        center_link_window: false,
        show_cheats_window: false,
        center_cheats_window: false,
        show_debug_window: false,
        center_debug_window: false,
        show_disasm_window: false,
        center_disasm_window: false,
        disasm_addr: 0x0100,
        disasm_addr_text: "0100".to_owned(),
        show_ppu_window: false,
        center_ppu_window: false,
        ppu_viewer_mode: 0,
        ppu_tilemap: 0,
        ppu_texture: None,
        ppu_tex_key: 0,
        breakpoint_skip_once: false,
        debug_bp_text: "0100".to_owned(),
        debug_search_text: String::new(),
        debug_search_results: Vec::new(),
        debug_search_unknown: false,
        debug_write_text: String::new(),
        debug_watch_end_text: String::new(),
        trace_on: false,
        trace_lines: VecDeque::new(),
        rewind_states: VecDeque::new(),
        rewind_last_presented: 0,
        debug_addr: 0xC000,
        debug_addr_text: "C000".to_owned(),
        debug_rom_bank: 1,
        debug_rom_bank_text: "1".to_owned(),
        debug_vram_bank: 0,
        debug_wram_bank: 1,
        debug_sram_bank: 0,
        debug_sram_bank_text: "0".to_owned(),
        gg_installed: Vec::new(),
        cheats: Vec::new(),
        cheats_path: None,
        legacy_cheats: legacy_cheats(),
        input_bindings_shared: Arc::new(Mutex::new(settings.input.clone())),
        gamepad_hub: accugb::gamepad::spawn_gamepad_thread(),
        emu_image_rect: None,
        input_player: 0,
        input_listening: None,
        show_hotkeys_window: false,
        center_hotkeys_window: false,
        hotkey_listening: None,
        hotkey_pending: None,
        link_endpoint: None,
        link_thread: None,
        link_status: std::sync::Arc::new(std::sync::Mutex::new("Disconnected".to_owned())),
        camera_rx: None,
        camera_image_cache: None,
        icon_texture: None,
        icon_size: egui::Vec2::ZERO,
        console_setting: ConsoleKind::Auto,
        revision_setting: RevisionKind::Dmg,
        settings,
        fps_value: 0.0,
        frame_counter: 0,
        ui_font_size: BASE_UI_FONT_SIZE,
        exit_requested: false,
        exit_confirmed: false,
        show_confirm_exit_window: false,
        center_confirm_exit_window: false,
        next_frame: Instant::now() + FRAME_DURATION,
        frame_duration: FRAME_DURATION,
        prof_on: prof_on_init,
        prof_emu_ns: 0,
        prof_logic_ns: 0,
        prof_period_ns: 0,
        prof_ticks: 0,
        prof_resyncs: 0,
        prof_prev_tick: Instant::now(),
        prof_last_log: Instant::now(),
        prof_prev_presented: 0,
        fps_start: Instant::now(),
        fps_frames: 0,
    };

    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    options.wgpu_options.surface.present_mode = wgpu::PresentMode::AutoNoVsync;
    options.wgpu_options.surface.desired_maximum_frame_latency = Some(2);
    unsafe {
        std::env::set_var("WGPU_VALIDATION", "0");
        std::env::set_var("WGPU_DEBUG", "0");
        std::env::set_var("WGPU_GPU_BASED_VALIDATION", "0");
    }
    let result = eframe::run_native(
        &window_title,
        options,
        Box::new(move |cc| {
            install_button_font(&cc.egui_ctx);
            if fullscreen_init {
                cc.egui_ctx
                    .send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
            }
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = result {
        eprintln!("failed to run application: {e}");
        process::exit(1);
    }
}
