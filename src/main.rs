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

const FRAME_DURATION: Duration = Duration::from_nanos(16_742_706);
const MAX_CATCHUP_FRAMES: u32 = 4;
const MENU_LABELS: [&str; 5] = ["FILE", "GB", "OPTIONS", "TOOLS", "HELP"];
const BASE_UI_FONT_SIZE: f32 = 13.0;
const BASE_WINDOW_WIDTH: f32 = 960.0;
const MENU_BUTTON_HEIGHT: f32 = 48.0;
const MENU_BUTTON_GAP: f32 = 0.0;
const RA_HARDCORE_AVAILABLE: bool = false;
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

fn latch_frame_input_free(
    bus: &mut MemoryBus,
    movie: &mut Option<accugb::movie::Movie>,
    movie_frame: &mut u64,
    movie_read_only: bool,
    autofire_bits: u8,
    autofire_period: u32,
    autohold_bits: u8,
    extra_players: &[[bool; 8]; 3],
    macro_byte: Option<u8>,
) {
    fn apply_transforms(
        mut s: [bool; 8],
        autofire_bits: u8,
        autofire_period: u32,
        autohold_bits: u8,
        frame: u64,
    ) -> [bool; 8] {
        for i in 0..8 {
            if autofire_bits & (1 << i) != 0 {
                let period = autofire_period.max(1) as u64;
                s[i] = s[i] && (frame % period) < (period + 1) / 2;
            }
            let _ = autohold_bits;
        }
        s
    }
    let mut record: Option<u8> = None;
    let power_cycle_now = movie_read_only
        && movie
            .as_ref()
            .map(|mv| mv.is_power_cycle_at(*movie_frame))
            .unwrap_or(false);
    if power_cycle_now {
        bus.power_cycle_preserving_ram();
    }
    let reset_now = movie_read_only
        && movie
            .as_ref()
            .map(|mv| mv.is_reset_at(*movie_frame))
            .unwrap_or(false);
    if reset_now {
        bus.replay_reset();
    }
    if movie_read_only {
        if let Some(mv) = movie.as_ref() {
            for byte in mv.input_at_frame(*movie_frame).into_iter() {
                let _ = byte;
            }
            for (f, payload) in mv.peripheral_events() {
                if f == *movie_frame {
                    apply_peripheral_payload(bus, &payload);
                }
            }
        }
    }
    if let Some(mv) = movie.as_mut() {
        if movie_read_only {
            let effective_frame = movie_frame.saturating_sub(mv.input_delay);
            if *movie_frame < mv.input_delay {
                bus.set_frame_input([false; 8]);
            } else {
                match mv.input_at_frame(effective_frame) {
                    Some(b) if mv.is_bk2 => bus.set_pending_vblank_input(byte_to_states(b)),
                    Some(b) => bus.set_frame_input(byte_to_states(b)),
                    None => bus.begin_frame_input(),
                }
            }
            if mv.input_delay > 0 && mv.boot_combo != 0 && bus.is_boot_rom_enabled() {
                let combo = mv.boot_combo;
                bus.set_frame_input(byte_to_states(combo));
            }
            let extra = mv.extra_input_at(effective_frame);
            for i in 0..3 {
                bus.set_player_buttons(i + 1, byte_to_states(extra[i]));
            }
        } else {
            let mut live = bus.sample_live_input();
            live = apply_transforms(
                live,
                autofire_bits,
                autofire_period,
                autohold_bits,
                *movie_frame,
            );
            for i in 0..8 {
                if autohold_bits & (1 << i) != 0 {
                    live[i] = true;
                }
            }
            if let Some(mb) = macro_byte {
                let ms = byte_to_states(mb);
                for i in 0..8 {
                    live[i] |= ms[i];
                }
            }
            record = Some(states_to_byte(&live));
            bus.set_frame_input(live);
            let extra_bytes = [
                states_to_byte(&extra_players[0]),
                states_to_byte(&extra_players[1]),
                states_to_byte(&extra_players[2]),
            ];
            mv.set_extra_input(*movie_frame, extra_bytes);
            for i in 0..3 {
                bus.set_player_buttons(i + 1, extra_players[i]);
            }
        }
    } else {
        let mut live = bus.sample_live_input();
        if let Some(mb) = macro_byte {
            let ms = byte_to_states(mb);
            for i in 0..8 {
                live[i] |= ms[i];
            }
            bus.set_frame_input(live);
        } else {
            bus.begin_frame_input();
        }
    }
    if let (Some(b), Some(mv)) = (record, movie.as_mut()) {
        mv.push_input(b);
    }
    *movie_frame += 1;
    if record.is_some() {
        let events = bus.drain_peripheral_events();
        if !events.is_empty() {
            if let Some(mv) = movie.as_mut() {
                mv.push_peripheral(events);
            }
        }
    }
}

fn movie_after_frame(
    bus: &MemoryBus,
    cpu: &Cpu,
    movie: &mut Option<accugb::movie::Movie>,
    movie_frame: u64,
    movie_read_only: bool,
    alert: &mut Option<String>,
) {
    let Some(mv) = movie.as_mut() else {
        return;
    };
    let frame = movie_frame.wrapping_sub(1);
    if bus.take_frame_lag() {
        mv.record_lag(frame);
    }
    if frame % accugb::movie::HASH_INTERVAL == 0 {
        let h = bus.frame_state_hash(cpu);
        if movie_read_only {
            if let Some(expected) = mv.hash_at(frame) {
                if expected != h {
                    *alert = Some(format!(
                        "Desync detected at frame {} (expected {:016x}, got {:016x}).",
                        frame, expected, h
                    ));
                }
            }
        } else {
            mv.record_hash(frame, h);
        }
    }
}

fn current_ra_progress(
    client: Option<&accugb::ra::RaClient>,
) -> Option<Vec<u8>> {
    let client = client?;
    if !client.game_loaded() {
        return None;
    }
    client.serialize_progress().filter(|blob| !blob.is_empty())
}

fn ra_trailer_append(mut bytes: Vec<u8>, blob: Option<&[u8]>) -> Vec<u8> {
    if let Some(blob) = blob {
        if !blob.is_empty() {
            bytes.extend_from_slice(blob);
            bytes.extend_from_slice(&(blob.len() as u32).to_le_bytes());
            bytes.extend_from_slice(b"RCH1");
        }
    }
    bytes
}

fn ra_trailer_strip(bytes: &[u8]) -> (&[u8], Option<Vec<u8>>) {
    if bytes.len() >= 8 && &bytes[bytes.len() - 4..] == b"RCH1" {
        let len_start = bytes.len() - 8;
        let blob_len =
            u32::from_le_bytes([bytes[len_start], bytes[len_start + 1], bytes[len_start + 2], bytes[len_start + 3]])
                as usize;
        if blob_len > 0 && blob_len <= len_start {
            let blob_begin = len_start - blob_len;
            return (
                &bytes[..blob_begin],
                Some(bytes[blob_begin..len_start].to_vec()),
            );
        }
    }
    (bytes, None)
}

fn snapshot_bytes_with_ra(
    client: Option<&accugb::ra::RaClient>,
    bus: &MemoryBus,
    cpu: &Cpu,
) -> Vec<u8> {
    let raw = bus.snapshot_bytes(cpu);
    ra_trailer_append(raw, current_ra_progress(client).as_deref())
}

fn restore_snapshot_with_ra(
    client: Option<&accugb::ra::RaClient>,
    bus: &mut MemoryBus,
    cpu: &mut Cpu,
    bytes: &[u8],
) -> bool {
    let (core, blob) = ra_trailer_strip(bytes);
    if !bus.restore_snapshot_bytes(cpu, core) {
        return false;
    }
    if let Some(client) = client {
        if client.game_loaded() {
            client.deserialize_progress(blob.as_deref());
        }
    }
    true
}

fn ra_dll_present() -> bool {
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.to_path_buf()))
    else {
        return false;
    };
    dir.join("RA_Integration.dll").is_file() || dir.join("RA_Integration-x64.dll").is_file()
}

fn ra_image_dir() -> PathBuf {
    settings_path().with_file_name("ra_images")
}

fn ra_decode_texture(
    ctx: &egui::Context,
    key: &str,
    bytes: &[u8],
) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(ctx.load_texture(
        key.to_owned(),
        egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], rgba.as_raw()),
        egui::TextureOptions::LINEAR,
    ))
}

fn embed_movie(bytes: &[u8], movie_bytes: Option<&[u8]>) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 16);
    out.extend_from_slice(b"AGSM");
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    match movie_bytes {
        Some(mb) => {
            out.extend_from_slice(&(mb.len() as u32).to_le_bytes());
            out.extend_from_slice(mb);
        }
        None => out.extend_from_slice(&0u32.to_le_bytes()),
    }
    out
}

fn extract_movie(bytes: &[u8]) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    if bytes.len() < 8 || &bytes[0..4] != b"AGSM" {
        return Some((bytes.to_vec(), None));
    }
    let n = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    if bytes.len() < 8 + n {
        return None;
    }
    let state = bytes[8..8 + n].to_vec();
    let rest = &bytes[8 + n..];
    if rest.len() < 4 {
        return Some((state, None));
    }
    let mlen = u32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
    if mlen == 0 || rest.len() < 4 + mlen {
        return Some((state, None));
    }
    Some((state, Some(rest[4..4 + mlen].to_vec())))
}

fn apply_peripheral_payload(bus: &mut MemoryBus, payload: &[u8]) {
    let mut pos = 0usize;
    while pos + 5 <= payload.len() {
        let kind = payload[pos];
        let len = u32::from_le_bytes([
            payload[pos + 1],
            payload[pos + 2],
            payload[pos + 3],
            payload[pos + 4],
        ]) as usize;
        pos += 5;
        if pos + len > payload.len() {
            break;
        }
        let data = &payload[pos..pos + len];
        pos += len;
        match kind {
            1 => bus.link_push_rx(data),
            3 => bus.set_camera_frame(data.to_vec()),
            4 => {
                if data.len() >= 1 {
                    bus.workboy_set_key(data[0]);
                }
            }
            _ => {}
        }
    }
}

fn byte_to_states(b: u8) -> [bool; 8] {
    std::array::from_fn(|i| b & (1 << i) != 0)
}

fn states_to_byte(s: &[bool; 8]) -> u8 {
    let mut b = 0u8;
    for (i, &down) in s.iter().enumerate() {
        if down {
            b |= 1 << i;
        }
    }
    b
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
    lcd_grid: accugb::video::LcdGrid,
    shader_preset: accugb::video::ShaderPreset,
    sharpen_percent: u32,
    integer_scale: accugb::video::IntegerScale,
    bezel: accugb::video::Bezel,
    pixel_aspect: accugb::video::PixelAspect,
    gbc_lcd_colors: accugb::video::GbcLcdColors,
    borders: accugb::video::BorderSource,
    gb_colors: accugb::video::GbColors,
    borders_directory: String,
    gb_colors_file: String,
    gbc_lut_file: String,
    speed_percent: u32,
    autofire_bits: u8,
    autofire_period: u32,
    autohold_bits: u8,
    skip_lag_frames: bool,
    show_tas_hud: bool,
    show_watch_hud: bool,
    run_ahead_frames: u32,
    ra_enabled: bool,
    ra_username: String,
    ra_token: String,
    ra_hardcore: bool,
    ra_show_unofficial: bool,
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

struct RaToast {
    title: String,
    body: String,
    until: Instant,
}

#[derive(Clone, Debug, PartialEq)]
struct CheatEntry {
    name: String,
    code: String,
    enabled: bool,
}

#[derive(Clone)]
struct TasMacro {
    name: String,
    sequence: Vec<u8>,
}

struct AviExportProgress {
    done: u64,
    finished: bool,
    cancel: Arc<AtomicBool>,
    message: String,
}

#[derive(Clone)]
enum UpdateCheckState {
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
        date: String,
        url: String,
    },
    Error(String),
}

fn version_compare(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.trim()
            .trim_start_matches(['v', 'V'])
            .split(['-', '+'])
            .next()
            .unwrap_or("")
            .split('.')
            .filter_map(|p| p.parse::<u64>().ok())
            .collect()
    };
    let pa = parse(a);
    let pb = parse(b);
    let max_len = pa.len().max(pb.len());
    for i in 0..max_len {
        let va = pa.get(i).copied().unwrap_or(0);
        let vb = pb.get(i).copied().unwrap_or(0);
        match va.cmp(&vb) {
            std::cmp::Ordering::Equal => {}
            ord => return ord,
        }
    }
    std::cmp::Ordering::Equal
}

fn json_string_field(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let start = json.find(&needle)? + needle.len();
    let rest = json.get(start..)?.trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                other => out.push(other),
            }
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

fn fetch_latest_release() -> Result<UpdateCheckState, String> {
    let mut cmd = std::process::Command::new("curl");
    cmd.args([
        "-fsSL",
        "--max-time",
        "10",
        "-H",
        "User-Agent: AccuGB",
        "-H",
        "Accept: application/vnd.github+json",
        "https://api.github.com/repos/ammaroussema/accugb/releases/latest",
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("Failed to run curl: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let msg = stderr.trim();
        return Err(if msg.is_empty() {
            "Could not reach GitHub releases.".to_owned()
        } else {
            msg.to_owned()
        });
    }
    let body = String::from_utf8_lossy(&output.stdout);
    let tag = json_string_field(&body, "tag_name")
        .ok_or_else(|| "Invalid response from GitHub.".to_owned())?;
    let raw_date = json_string_field(&body, "published_at").unwrap_or_default();
    let date = raw_date.get(..10).unwrap_or(&raw_date).to_owned();
    let url = json_string_field(&body, "html_url")
        .unwrap_or_else(|| "https://github.com/ammaroussema/accugb/releases/latest".to_owned());
    if version_compare(&tag, env!("CARGO_PKG_VERSION")) == std::cmp::Ordering::Greater {
        Ok(UpdateCheckState::Available {
            version: tag,
            date,
            url,
        })
    } else {
        Ok(UpdateCheckState::UpToDate)
    }
}

fn spawn_update_check(state: Arc<Mutex<UpdateCheckState>>) {
    if let Ok(mut s) = state.lock() {
        if matches!(*s, UpdateCheckState::Checking) {
            return;
        }
        *s = UpdateCheckState::Checking;
    }
    std::thread::spawn(move || {
        let next = match fetch_latest_release() {
            Ok(s) => s,
            Err(e) => UpdateCheckState::Error(e),
        };
        if let Ok(mut s) = state.lock() {
            *s = next;
        }
    });
}

fn format_macro_sequence(seq: &[u8]) -> String {
    let names = ["R", "L", "U", "D", "A", "B", "S", "T"];
    seq.iter()
        .map(|&b| {
            let mut parts = Vec::new();
            for (i, n) in names.iter().enumerate() {
                if b & (1 << i) != 0 {
                    parts.push(*n);
                }
            }
            if parts.is_empty() {
                ".".to_owned()
            } else {
                parts.join("+")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn macros_path() -> PathBuf {
    settings_path().with_file_name("tas_macros.txt")
}

fn load_tas_macros() -> Vec<TasMacro> {
    let Ok(text) = fs::read_to_string(macros_path()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let Some((name, seq_str)) = line.split_once('\t') else {
            continue;
        };
        let sequence = parse_macro_sequence(seq_str);
        if !sequence.is_empty() {
            out.push(TasMacro {
                name: name.to_owned(),
                sequence,
            });
        }
    }
    out
}

fn save_tas_macros(macros: &[TasMacro]) {
    let mut out = String::new();
    for m in macros {
        let clean_name = m.name.replace('\t', " ").replace('\n', " ");
        out.push_str(&format!("{}\t{}\n", clean_name, format_macro_sequence(&m.sequence)));
    }
    let _ = fs::write(macros_path(), out);
}

fn branches_path(rom_path: &std::path::Path, savestates_directory: &str) -> PathBuf {
    if savestates_directory.is_empty() {
        let mut os = rom_path.as_os_str().to_owned();
        os.push(".branches");
        PathBuf::from(os)
    } else {
        PathBuf::from(savestates_directory).join(format!(
            "{}.branches",
            rom_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        ))
    }
}

fn save_tas_branches(
    path: &std::path::Path,
    branches: &[TasBranch],
    active: Option<usize>,
    next_id: usize,
) {
    let mut out = Vec::new();
    out.extend_from_slice(b"AGBR");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&(next_id as u64).to_le_bytes());
    out.extend_from_slice(&(active.map_or(0u64, |id| id as u64 + 1)).to_le_bytes());
    out.extend_from_slice(&(branches.len() as u32).to_le_bytes());
    for b in branches {
        out.extend_from_slice(&(b.id as u64).to_le_bytes());
        out.extend_from_slice(&(b.parent.map_or(0u64, |pid| pid as u64 + 1)).to_le_bytes());
        out.extend_from_slice(&b.frame.to_le_bytes());
        out.extend_from_slice(&b.rerecords.to_le_bytes());
        out.extend_from_slice(&(b.name.len() as u32).to_le_bytes());
        out.extend_from_slice(b.name.as_bytes());
        out.extend_from_slice(&(b.snapshot_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&b.snapshot_bytes);
        let mv_bytes = b.movie.to_bytes();
        out.extend_from_slice(&(mv_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&mv_bytes);
    }
    let _ = fs::write(path, out);
}

fn load_tas_branches(path: &std::path::Path) -> Option<(Vec<TasBranch>, Option<usize>, usize)> {
    let data = fs::read(path).ok()?;
    let mut pos = 0usize;
    let rd = |pos: &mut usize, n: usize| -> Option<&[u8]> {
        let end = pos.checked_add(n)?;
        let s = data.get(*pos..end)?;
        *pos = end;
        Some(s)
    };
    if rd(&mut pos, 4)? != b"AGBR" {
        return None;
    }
    let r32 = |pos: &mut usize| -> Option<u32> {
        let b = rd(pos, 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let r64 = |pos: &mut usize| -> Option<u64> {
        let b = rd(pos, 8)?;
        Some(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    };
    if r32(&mut pos)? != 1 {
        return None;
    }
    let next_id = r64(&mut pos)? as usize;
    let active_raw = r64(&mut pos)?;
    let active = if active_raw == 0 {
        None
    } else {
        Some((active_raw - 1) as usize)
    };
    let count = r32(&mut pos)? as usize;
    let mut branches = Vec::with_capacity(count);
    for _ in 0..count {
        let id = r64(&mut pos)? as usize;
        let parent_raw = r64(&mut pos)?;
        let parent = if parent_raw == 0 {
            None
        } else {
            Some((parent_raw - 1) as usize)
        };
        let frame = r64(&mut pos)?;
        let rerecords = r64(&mut pos)?;
        let nlen = r32(&mut pos)? as usize;
        let name = String::from_utf8(rd(&mut pos, nlen)?.to_vec()).ok()?;
        let slen = r32(&mut pos)? as usize;
        let snapshot_bytes = rd(&mut pos, slen)?.to_vec();
        let mlen = r32(&mut pos)? as usize;
        let movie = accugb::movie::Movie::from_bytes(rd(&mut pos, mlen)?)?;
        branches.push(TasBranch {
            id,
            parent,
            name,
            frame,
            rerecords,
            snapshot_bytes,
            movie,
        });
    }
    Some((branches, active, next_id.max(1)))
}

#[derive(Clone)]
struct TasBranch {
    id: usize,
    parent: Option<usize>,
    name: String,
    frame: u64,
    rerecords: u64,
    snapshot_bytes: Vec<u8>,
    movie: accugb::movie::Movie,
}

fn parse_macro_sequence(text: &str) -> Vec<u8> {
    let mut seq = Vec::new();
    for tok in text.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        let mut b = 0u8;
        for part in tok.split('+').map(str::trim) {
            match part.to_ascii_uppercase().as_str() {
                "R" | "RIGHT" => b |= 1 << 0,
                "L" | "LEFT" => b |= 1 << 1,
                "U" | "UP" => b |= 1 << 2,
                "D" | "DOWN" => b |= 1 << 3,
                "A" => b |= 1 << 4,
                "B" => b |= 1 << 5,
                "S" | "SEL" | "SELECT" => b |= 1 << 6,
                "T" | "STA" | "START" => b |= 1 << 7,
                _ => {}
            }
        }
        seq.push(b);
    }
    seq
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

const SPEED_PRESETS: [u32; 11] = [3, 6, 12, 25, 50, 100, 150, 200, 250, 300, 400];

const HOTKEY_IDS: [&str; 21] = [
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
    "frame_advance_skip_lag",
    "fast_forward",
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
        18 => "Speed:".to_owned(),
        19 => "Frame Advance (skip lag):".to_owned(),
        _ => "Fast Forward (hold):".to_owned(),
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
            lcd_grid: accugb::video::LcdGrid::Off,
            shader_preset: accugb::video::ShaderPreset::Off,
            sharpen_percent: 0,
            integer_scale: accugb::video::IntegerScale::Auto,
            bezel: accugb::video::Bezel::Off,
            pixel_aspect: accugb::video::PixelAspect::Ratio1To1,
            gbc_lcd_colors: accugb::video::GbcLcdColors::Uncorrected,
            borders: accugb::video::BorderSource::BuiltIn,
            gb_colors: accugb::video::GbColors::Dmg,
            borders_directory: String::new(),
            gb_colors_file: String::new(),
            gbc_lut_file: String::new(),
            speed_percent: 100,
            autofire_bits: 0,
            autofire_period: 2,
            autohold_bits: 0,
            skip_lag_frames: false,
            show_tas_hud: true,
            show_watch_hud: true,
            run_ahead_frames: 0,
            ra_enabled: true,
            ra_username: String::new(),
            ra_token: String::new(),
            ra_hardcore: true,
            ra_show_unofficial: false,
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
    ra_progress: Option<Vec<u8>>,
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
    undo_save: Option<(PathBuf, Option<usize>, Option<Emulation>, Option<Vec<u8>>)>,
    paused: bool,
    show_updates_window: bool,
    show_about_window: bool,
    center_updates_window: bool,
    center_about_window: bool,
    update_check_state: Arc<Mutex<UpdateCheckState>>,
    update_check_auto_popup: bool,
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
    show_ra_window: bool,
    center_ra_window: bool,
    show_ra_list_window: bool,
    center_ra_list_window: bool,
    ra_images: HashMap<String, Option<egui::TextureHandle>>,
    ra_image_pending: HashMap<u64, String>,
    ra_trackers: Vec<(u32, String)>,
    ra_lboard_titles: HashMap<u32, String>,
    ra_progress_overlay: Option<String>,
    ra_challenge_overlay: Option<String>,
    ra_client: Option<accugb::ra::RaClient>,
    ra_username_text: String,
    ra_password_text: String,
    ra_show_password: bool,
    ra_status: String,
    ra_login_pending: bool,
    ra_toasts: VecDeque<RaToast>,
    ra_rom_bytes: Option<Vec<u8>>,
    ra_last_idle: Instant,
    ra_window_fingerprint: String,
    ra_prev_focus_wanted: bool,
    ra_focus_pause_denied: bool,
    ra_hwnd: usize,
    ra_raintegration_requested: bool,
    ra_raintegration_loaded: bool,
    ra_raintegration_failed: bool,
    ra_auto_login_done: bool,
    ra_raintegration_menu: Vec<accugb::ra::RaMenuItem>,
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
    show_ram_search_window: bool,
    center_ram_search_window: bool,
    show_ram_watch_window: bool,
    center_ram_watch_window: bool,
    ram_search: accugb::ram_search::RamSearchState,
    ram_watch: accugb::ram_watch::RamWatchState,
    symbols: accugb::sym::SymTable,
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
    cond_watchpoints: Vec<(u16, u8, u8, u8)>,
    cond_bp_addr_text: String,
    cond_bp_val_text: String,
    cond_bp_op: u8,
    cond_bp_mode: u8,
    trace_on: bool,
    trace_lines: VecDeque<String>,
    trace_filter_text: String,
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
    movie: Option<accugb::movie::Movie>,
    movie_path: Option<PathBuf>,
    movie_read_only: bool,
    movie_frame: u64,
    gambatte_next_blank_t: u64,
    movie_alert: Option<String>,
    show_tas_window: bool,
    center_tas_window: bool,
    tas_tab: u8,
    movie_author_text: String,
    movie_chapter_text: String,
    movie_sub_start_text: String,
    movie_sub_end_text: String,
    movie_sub_text: String,
    extra_players_state: [[bool; 8]; 3],
    tas_macros: Vec<TasMacro>,
    macro_name_text: String,
    macro_seq_text: String,
    macro_playing: Option<(usize, usize)>,
    tas_branches: Vec<TasBranch>,
    active_branch: Option<usize>,
    next_branch_id: usize,
    branch_name_text: String,
    tas_script: accugb::script::TasScriptState,
    show_script_window: bool,
    center_script_window: bool,
    avi_export_state: Option<Arc<Mutex<AviExportProgress>>>,
    wav_writer: Option<accugb::wav::WavWriter>,
    audio_record_error: Option<String>,
    run_ahead_snapshot: Option<Vec<u8>>,
    gbs_player: Option<accugb::gbs::GbsPlayer>,
    gbs_path: Option<PathBuf>,
    show_gbs_window: bool,
    center_gbs_window: bool,
    gbs_error: Option<String>,
    icon_texture: Option<egui::TextureHandle>,
    icon_size: egui::Vec2,
    console_setting: ConsoleKind,
    revision_setting: RevisionKind,
    settings: Settings,
    active_game_profile: Option<u32>,
    global_settings_backup: Option<Settings>,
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
        if let Some(w) = self.wav_writer.take() {
            let _ = w.finish();
        }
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
        self.load_rom_path_inner(rom_path, true)
    }

    fn load_rom_path_inner(&mut self, rom_path: PathBuf, load_sram: bool) -> bool {
        let rom = match read_rom_bytes(&rom_path) {
            Some(rom) => rom,
            None => {
                eprintln!("failed to read ROM '{}'", rom_path.display());
                return false;
            }
        };
        if rom_path
            .extension()
            .map_or(false, |ext| ext.eq_ignore_ascii_case("gbs"))
            || (rom.len() >= 0x70 && &rom[0..3] == b"GBS")
        {
            return self.load_gbs_bytes(rom_path, &rom);
        }
        self.close_gbs();
        if self.settings.autosave_sram {
            if let Some(emu) = &mut self.emu {
                save_battery_ram(&self.sav_path, &mut emu.bus);
            }
        }

        self.ra_rom_bytes = if self.settings.ra_enabled {
            Some(rom.clone())
        } else {
            None
        };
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
        let rom_crc = accugb::movie::crc32(bus.debug_rom());
        let ra_saved = (
            self.settings.ra_enabled,
            self.settings.ra_username.clone(),
            self.settings.ra_token.clone(),
            self.settings.ra_hardcore,
            self.settings.ra_show_unofficial,
        );
        if let Some(profile) = load_game_profile(rom_crc) {
            if self.global_settings_backup.is_none() {
                self.global_settings_backup = Some(self.settings.clone());
            }
            self.settings = profile;
            self.active_game_profile = Some(rom_crc);
            self.sync_input_bindings();
        } else if let Some(global) = self.global_settings_backup.take() {
            self.settings = global;
            self.active_game_profile = None;
            self.sync_input_bindings();
        } else {
            self.active_game_profile = None;
        }
        self.settings.ra_enabled = ra_saved.0;
        self.settings.ra_username = ra_saved.1;
        self.settings.ra_token = ra_saved.2;
        self.settings.ra_hardcore = ra_saved.3;
        self.settings.ra_show_unofficial = ra_saved.4;
        bus.set_allow_opposites(self.settings.allow_opposites);
        bus.set_watchpoints(self.settings.watchpoints.clone());
        bus.set_cond_watchpoints(self.cond_watchpoints.clone());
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
        if load_sram {
            load_battery_ram(&sav_path, &mut bus);
        }
        let sym_path = rom_path.with_extension("sym");
        if sym_path.is_file() {
            if let Ok(text) = fs::read_to_string(&sym_path) {
                let mut table = accugb::sym::SymTable::parse(&text);
                table.path = Some(sym_path);
                self.symbols = table;
            } else {
                self.symbols.clear();
            }
        } else {
            self.symbols.clear();
        }

        let frame_duration = frame_duration_for_clock(bus.clock_hz());
        self.drain_audio_queue();
        self.emu = Some(Emulation {
            cpu,
            bus,
            ra_progress: None,
        });
        self.ra_begin_load_current();
        self.movie = None;
        self.movie_path = None;
        self.movie_frame = 0;
        self.movie_read_only = true;
        self.movie_alert = None;
        self.frame_duration = frame_duration;
        self.rom_path = Some(rom_path.clone());
        self.undo_snapshot = None;
        self.undo_save = None;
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
        if let Some((branches, active, next_id)) =
            load_tas_branches(&branches_path(&rom_path, &self.settings.savestates_directory))
        {
            self.tas_branches = branches;
            self.active_branch = active;
            self.next_branch_id = next_id;
        } else {
            self.tas_branches.clear();
            self.active_branch = None;
            self.next_branch_id = 1;
        }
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
        self.run_ahead_snapshot = None;
        self.rewind_last_presented = self.presented_frames;
        self.sync_game_genie_patches();
        self.load_persisted_slots(&rom_path);
        true
    }

    fn close_rom(&mut self) {
        self.ra_unload_game();
        self.ra_rom_bytes = None;
        if let Some(mut emu) = self.emu.take() {
            if self.settings.autosave_sram {
                save_battery_ram(&self.sav_path, &mut emu.bus);
            }
        }
        self.rom_path = None;
        self.undo_snapshot = None;
        self.undo_save = None;
        self.movie = None;
        self.movie_path = None;
        self.movie_frame = 0;
        self.cheats.clear();
        self.cheats_path = None;
        if let Some(global) = self.global_settings_backup.take() {
            self.settings = global;
            self.sync_input_bindings();
        }
        self.active_game_profile = None;
        self.gg_installed.clear();
        self.rewind_states.clear();
        self.run_ahead_snapshot = None;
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

    fn ra_ensure_client(&mut self) -> bool {
        if self.ra_client.is_none() && self.settings.ra_enabled {
            self.ra_client = accugb::ra::RaClient::new();
            if RA_HARDCORE_AVAILABLE && self.settings.ra_hardcore {
                if let Some(client) = &self.ra_client {
                    client.set_hardcore_enabled(true);
                }
            }
        }
        self.ra_client.is_some()
    }

    #[cfg(windows)]
    fn ra_try_load_raintegration(&mut self) {
        if !self.ra_ensure_client() {
            return;
        }
        self.ra_raintegration_requested = true;
        let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(|parent| parent.to_path_buf()))
        else {
            return;
        };
        if !dir.join("RA_Integration.dll").is_file()
            && !dir.join("RA_Integration-x64.dll").is_file()
        {
            return;
        }
        if let Some(client) = &self.ra_client {
            client.begin_load_raintegration(&dir, self.ra_hwnd as *mut std::ffi::c_void);
        }
    }

    fn ra_hardcore(&self) -> bool {
        RA_HARDCORE_AVAILABLE
            && self.settings.ra_hardcore
            && self.ra_client.as_ref().map_or(false, |c| c.logged_in())
    }

    fn ra_blocked(&mut self, message: &str) {
        self.ra_push_toast(
            "Hardcore Mode".to_owned(),
            message.to_owned(),
            4,
        );
    }

    fn ra_logged_in(&self) -> bool {
        self.ra_client.as_ref().map_or(false, |c| c.logged_in())
    }

    fn ra_auto_login(&mut self) {
        #[cfg(windows)]
        if ra_dll_present()
            && !self.ra_raintegration_loaded
            && !self.ra_raintegration_failed
        {
            return;
        }
        if !self.settings.ra_enabled
            || self.settings.ra_token.is_empty()
            || self.settings.ra_username.is_empty()
        {
            return;
        }
        self.ra_auto_login_done = true;
        if self.ra_ensure_client() {
            let username = self.settings.ra_username.clone();
            let token = self.settings.ra_token.clone();
            if let Some(client) = &self.ra_client {
                client.begin_login_with_token(&username, &token);
            }
            self.ra_login_pending = true;
            self.ra_status = "Logging in to RetroAchievements...".to_owned();
        }
    }

    fn ra_begin_load_current(&mut self) {
        if let Some(emu) = &self.emu {
            let bus_ptr = &emu.bus as *const accugb::bus::MemoryBus;
            if let Some(client) = &self.ra_client {
                client.set_memory_source(bus_ptr);
            }
        }
        if !self.ra_logged_in() {
            return;
        }
        let Some(data) = self.ra_rom_bytes.clone() else {
            return;
        };
        if let Some(client) = &self.ra_client {
            if let Some(path) = &self.rom_path {
                if let Some(stem) = path.file_stem() {
                    client.set_game_name(&stem.to_string_lossy());
                }
            }
            client.unload_game();
            client.begin_load_game(&data);
        }
    }

    fn ra_unload_game(&self) {
        if let Some(client) = &self.ra_client {
            if client.game_loaded() {
                client.unload_game();
            }
        }
    }

    fn ra_push_toast(&mut self, title: String, body: String, secs: u64) {
        self.ra_toasts.push_back(RaToast {
            title,
            body,
            until: Instant::now() + Duration::from_secs(secs),
        });
        while self.ra_toasts.len() > 3 {
            self.ra_toasts.pop_front();
        }
    }

    fn ra_texture_for(
        &mut self,
        ctx: &egui::Context,
        url: &str,
        key: &str,
    ) -> Option<egui::TextureHandle> {
        if let Some(cached) = self.ra_images.get(key) {
            return cached.clone();
        }
        if self.ra_image_pending.values().any(|pending| pending == key) {
            return None;
        }
        if url.is_empty() {
            self.ra_images.insert(key.to_owned(), None);
            return None;
        }
        let path = ra_image_dir().join(key);
        if path.is_file() {
            let texture = fs::read(&path)
                .ok()
                .and_then(|bytes| ra_decode_texture(ctx, key, &bytes));
            self.ra_images.insert(key.to_owned(), texture.clone());
            return texture;
        }
        if self.ra_ensure_client() {
            let id = self.ra_client.as_ref().unwrap().next_generic_id();
            let user_agent = self.ra_client.as_ref().unwrap().user_agent().to_owned();
            self.ra_image_pending.insert(id, key.to_owned());
            if let Some(client) = &self.ra_client {
                client.enqueue_http(accugb::ra::HttpJob {
                    target: accugb::ra::JobTarget::Generic(id),
                    url: url.to_owned(),
                    post_data: None,
                    content_type: None,
                    user_agent,
                });
            }
        }
        None
    }

    fn ra_poll(&mut self, ctx: &egui::Context) {
        if let Some(emu) = &self.emu {
            let bus_ptr = &emu.bus as *const accugb::bus::MemoryBus;
            if let Some(client) = &self.ra_client {
                client.set_memory_source(bus_ptr);
            }
        }
        let (
            login_results,
            load_results,
            events,
            generic_completions,
            raintegration_events,
            raintegration_results,
        ) = {
            let Some(client) = &self.ra_client else {
                return;
            };
            client.dispatch_http_completions();
            let login_results = client.take_login_results();
            let load_results = client.take_load_results();
            let events = client.take_events();
            let generic_completions = client.take_generic_completions();
            let raintegration_events = client.take_raintegration_events();
            let raintegration_results = client.take_raintegration_results();
            let _ = client.take_logs();
            (
                login_results,
                load_results,
                events,
                generic_completions,
                raintegration_events,
                raintegration_results,
            )
        };
        for (success, error) in raintegration_results {
            if success {
                self.ra_raintegration_loaded = true;
                #[cfg(windows)]
                {
                    if let Some(client) = &self.ra_client {
                        self.ra_raintegration_menu = client.raintegration_menu();
                    }
                }
            } else {
                self.ra_raintegration_failed = true;
                self.ra_push_toast(
                    "RAIntegration".to_owned(),
                    if error.is_empty() {
                        "Failed to load RA_Integration.dll.".to_owned()
                    } else {
                        format!("Failed to load RA_Integration.dll: {error}")
                    },
                    6,
                );
            }
        }
        for event in raintegration_events {
            match event.kind {
                accugb::ra::RAINTEGRATION_EVENT_MENU_CHANGED => {
                    #[cfg(windows)]
                    {
                        if let Some(client) = &self.ra_client {
                            self.ra_raintegration_menu = client.raintegration_menu();
                        }
                    }
                }
                accugb::ra::RAINTEGRATION_EVENT_MENUITEM_CHECKED_CHANGED => {
                    if let Some(updated) = event.menu_item.clone() {
                        if let Some(slot) = self
                            .ra_raintegration_menu
                            .iter_mut()
                            .find(|item| item.id == updated.id)
                        {
                            *slot = updated;
                        } else {
                            self.ra_raintegration_menu.push(updated);
                        }
                    }
                }
                accugb::ra::RAINTEGRATION_EVENT_HARDCORE_CHANGED => {
                    if let Some(client) = &self.ra_client {
                        self.settings.ra_hardcore = client.hardcore_enabled();
                        save_settings(&self.settings);
                    }
                }
                accugb::ra::RAINTEGRATION_EVENT_PAUSE => {
                    if !self.paused {
                        self.toggle_pause();
                    }
                }
                _ => {}
            }
        }
        for completion in generic_completions {
            let accugb::ra::JobTarget::Generic(id) = completion.target else {
                continue;
            };
            let Some(key) = self.ra_image_pending.remove(&id) else {
                continue;
            };
            let mut texture = None;
            if (200..300).contains(&completion.status) && !completion.body.is_empty() {
                let dir = ra_image_dir();
                let _ = fs::create_dir_all(&dir);
                let _ = fs::write(dir.join(&key), &completion.body);
                texture = ra_decode_texture(ctx, &key, &completion.body);
            }
            self.ra_images.insert(key, texture);
        }
        for result in login_results {
            self.ra_login_pending = false;
            if result.success {
                if let Some(user) = result.user {
                    self.settings.ra_username = user.username.clone();
                    self.settings.ra_token = user.token.clone();
                    self.ra_username_text = user.username.clone();
                    self.ra_password_text.clear();
                    save_settings(&self.settings);
                    self.ra_status.clear();
                }
                self.ra_begin_load_current();
            } else if result.error.is_empty() {
                self.ra_status = "RetroAchievements login failed.".to_owned();
            } else {
                self.ra_status = format!("Login failed: {}", result.error);
            }
        }
        for result in load_results {
            if !result.success {
                if !result.error.is_empty() {
                    self.ra_status = format!("RetroAchievements: {}", result.error);
                }
                continue;
            }
            let Some(game) = result.game else {
                continue;
            };
            if game.id == 0 {
                self.ra_status = "No achievements for this game.".to_owned();
                continue;
            }
            let summary = result.summary;
            if let Some(emu) = &self.emu {
                if let Some(blob) = &emu.ra_progress {
                    if let Some(client) = &self.ra_client {
                        client.deserialize_progress(Some(blob));
                    }
                }
            }
            let mode = if self.ra_hardcore() {
                "Hardcore"
            } else {
                "Casual"
            };
            let body = if summary.num_core_achievements == 0 {
                "This game has no achievements.".to_owned()
            } else if summary.num_unsupported_achievements > 0 {
                format!(
                    "You have {} of {} achievements unlocked ({} unsupported) - {}",
                    summary.num_unlocked_achievements,
                    summary.num_core_achievements,
                    summary.num_unsupported_achievements,
                    mode
                )
            } else {
                format!(
                    "You have {} of {} achievements unlocked - {}",
                    summary.num_unlocked_achievements, summary.num_core_achievements, mode
                )
            };
            self.ra_push_toast(game.title, body, 6);
        }
        for event in events {
            match event.kind {
                accugb::ra::EVENT_ACHIEVEMENT_TRIGGERED => {
                    self.ra_push_toast(
                        "Achievement Unlocked".to_owned(),
                        format!(
                            "{} (+{} pts)",
                            event.achievement_title, event.achievement_points
                        ),
                        5,
                    );
                }
                accugb::ra::EVENT_GAME_COMPLETED => {
                    self.ra_push_toast(
                        "Game Completed!".to_owned(),
                        "All achievements unlocked!".to_owned(),
                        6,
                    );
                }
                accugb::ra::EVENT_SUBSET_COMPLETED => {
                    self.ra_push_toast(
                        "Subset Completed!".to_owned(),
                        "All achievements unlocked!".to_owned(),
                        6,
                    );
                }
                accugb::ra::EVENT_SERVER_ERROR => {
                    self.ra_push_toast(
                        "RetroAchievements Error".to_owned(),
                        event.error_message,
                        6,
                    );
                }
                14 => {
                    if let Some(client) = &self.ra_client {
                        client.reset();
                    }
                    self.reload_current_rom();
                }
                17 => {
                    self.ra_push_toast(
                        "Connection Lost".to_owned(),
                        "Unlocks will sync when reconnected.".to_owned(),
                        5,
                    );
                }
                18 => {
                    self.ra_push_toast(
                        "Reconnected".to_owned(),
                        "Pending unlocks synced.".to_owned(),
                        4,
                    );
                }
                accugb::ra::EVENT_LEADERBOARD_STARTED => {
                    if event.leaderboard_id != 0 {
                        self.ra_lboard_titles
                            .insert(event.leaderboard_id, event.leaderboard_title.clone());
                    }
                }
                accugb::ra::EVENT_LEADERBOARD_FAILED => {
                    self.ra_trackers
                        .retain(|(id, _)| *id != event.leaderboard_id);
                    self.ra_push_toast(
                        "Leaderboard Failed".to_owned(),
                        event.leaderboard_title.clone(),
                        5,
                    );
                }
                accugb::ra::EVENT_LEADERBOARD_SUBMITTED => {
                    self.ra_push_toast(
                        "Leaderboard Submitted".to_owned(),
                        event.leaderboard_title.clone(),
                        5,
                    );
                }
                accugb::ra::EVENT_LEADERBOARD_TRACKER_SHOW
                | accugb::ra::EVENT_LEADERBOARD_TRACKER_UPDATE => {
                    if event.tracker_id != 0 {
                        if let Some(slot) = self
                            .ra_trackers
                            .iter_mut()
                            .find(|(id, _)| *id == event.tracker_id)
                        {
                            slot.1 = event.tracker_display.clone();
                        } else {
                            self.ra_trackers
                                .push((event.tracker_id, event.tracker_display.clone()));
                        }
                    }
                }
                accugb::ra::EVENT_LEADERBOARD_TRACKER_HIDE => {
                    self.ra_trackers.retain(|(id, _)| *id != event.tracker_id);
                }
                accugb::ra::EVENT_ACHIEVEMENT_CHALLENGE_INDICATOR_SHOW => {
                    self.ra_challenge_overlay =
                        Some(format!("Challenge: {}", event.achievement_title));
                }
                accugb::ra::EVENT_ACHIEVEMENT_CHALLENGE_INDICATOR_HIDE => {
                    self.ra_challenge_overlay = None;
                }
                accugb::ra::EVENT_ACHIEVEMENT_PROGRESS_INDICATOR_SHOW
                | accugb::ra::EVENT_ACHIEVEMENT_PROGRESS_INDICATOR_UPDATE => {
                    self.ra_progress_overlay = if event.measured_progress.is_empty() {
                        if event.achievement_title.is_empty() {
                            None
                        } else {
                            Some(event.achievement_title.clone())
                        }
                    } else {
                        Some(format!(
                            "{}: {}",
                            event.achievement_title, event.measured_progress
                        ))
                    };
                }
                accugb::ra::EVENT_ACHIEVEMENT_PROGRESS_INDICATOR_HIDE => {
                    self.ra_progress_overlay = None;
                }
                _ => {}
            }
        }
    }

    fn restore_run_ahead(&mut self) {
        if let Some(snap) = self.run_ahead_snapshot.take() {
            if let Some(emu) = &mut self.emu {
                let _ = restore_snapshot_with_ra(
                    self.ra_client.as_ref(),
                    &mut emu.bus,
                    &mut emu.cpu,
                    &snap,
                );
                let _ = emu.bus.take_audio_samples();
            }
        }
    }

    fn start_audio_recording(&mut self) {
        let default_name = self
            .rom_path
            .as_ref()
            .or(self.gbs_path.as_ref())
            .and_then(|p| p.file_stem())
            .map(|s| format!("{}.wav", s.to_string_lossy()))
            .unwrap_or_else(|| "accugb_audio.wav".to_string());
        let Some(path) = rfd::FileDialog::new()
            .set_title("Record Audio to WAV")
            .add_filter("WAV Audio", &["wav"])
            .set_file_name(default_name)
            .save_file()
        else {
            return;
        };
        let sample_rate = self
            .audio
            .as_ref()
            .map(|(_, _, rate)| *rate as u32)
            .unwrap_or(44_100);
        if let Some(emu) = &mut self.emu {
            emu.bus.set_apu_sample_rate(sample_rate as u64);
        }
        if let Some(player) = &mut self.gbs_player {
            player.set_sample_rate(sample_rate as u64);
        }
        match accugb::wav::WavWriter::create(&path, sample_rate) {
            Ok(w) => {
                self.wav_writer = Some(w);
                self.audio_record_error = None;
            }
            Err(e) => {
                self.audio_record_error = Some(format!("Failed to start WAV recording: {e}"));
            }
        }
    }

    fn stop_audio_recording(&mut self) {
        if let Some(w) = self.wav_writer.take() {
            if let Err(e) = w.finish() {
                self.audio_record_error = Some(format!("Failed to finalize WAV recording: {e}"));
            }
        }
    }

    fn open_gbs_dialog(&mut self) -> bool {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Open GBS Audio File")
            .add_filter("GBS Audio", &["gbs", "zip"]);
        if !self.settings.roms_directory.is_empty() {
            dialog = dialog.set_directory(&self.settings.roms_directory);
        }
        let Some(path) = dialog.pick_file() else {
            return false;
        };
        self.load_gbs_path(path)
    }

    fn load_gbs_path(&mut self, path: PathBuf) -> bool {
        let Some(bytes) = read_rom_bytes(&path) else {
            self.gbs_error = Some(format!("Failed to read '{}'.", path.display()));
            return false;
        };
        self.load_gbs_bytes(path, &bytes)
    }

    fn load_gbs_bytes(&mut self, path: PathBuf, bytes: &[u8]) -> bool {
        let file = match accugb::gbs::GbsFile::parse(bytes) {
            Ok(f) => f,
            Err(e) => {
                self.gbs_error = Some(e);
                return false;
            }
        };
        self.close_rom();
        let sample_rate = self
            .audio
            .as_ref()
            .map(|(_, _, rate)| *rate)
            .unwrap_or(44_100);
        let player = accugb::gbs::GbsPlayer::new(
            file,
            sample_rate,
            self.settings.hp_filter,
            self.settings.interference_volume as f32 / 100.0,
        );
        self.gbs_player = Some(player);
        self.gbs_path = Some(path.clone());
        self.gbs_error = None;
        self.show_gbs_window = true;
        self.center_gbs_window = true;
        self.frame_duration = FRAME_DURATION;
        self.window_title = window_title_for(Some(&path));
        true
    }

    fn close_gbs(&mut self) {
        if self.gbs_player.is_some() {
            self.gbs_player = None;
            self.gbs_path = None;
            self.gbs_error = None;
            self.drain_audio_queue();
            if self.emu.is_none() {
                self.window_title = window_title_for(None);
            }
        }
    }

    fn draw_gbs_window(&mut self, ctx: &egui::Context) {
        if !self.show_gbs_window {
            return;
        }
        let mut open = self.show_gbs_window;
        let mut open_clicked = false;
        let mut close_clicked = false;
        let mut record_toggle = false;

        let mut win = egui::Window::new("GBS Player")
            .open(&mut open)
            .resizable(false)
            .default_width(340.0);
        if self.center_gbs_window {
            win = win.current_pos(ctx.content_rect().center() - egui::vec2(170.0, 140.0));
            self.center_gbs_window = false;
        }
        win.show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Open GBS...").clicked() {
                    open_clicked = true;
                }
                if ui
                    .add_enabled(self.gbs_player.is_some(), egui::Button::new("Close GBS"))
                    .clicked()
                {
                    close_clicked = true;
                }
                let rec_label = if let Some(w) = &self.wav_writer {
                    let secs = w.recorded_seconds() as u64;
                    format!("Stop WAV ({}:{:02})", secs / 60, secs % 60)
                } else {
                    "Record WAV...".to_string()
                };
                if ui
                    .add_enabled(self.gbs_player.is_some(), egui::Button::new(rec_label))
                    .clicked()
                {
                    record_toggle = true;
                }
            });

            if let Some(err) = &self.gbs_error {
                ui.colored_label(egui::Color32::from_rgb(220, 80, 80), err);
            }
            if let Some(err) = &self.audio_record_error {
                ui.colored_label(egui::Color32::from_rgb(220, 80, 80), err);
            }

            ui.separator();

            if let Some(player) = &mut self.gbs_player {
                let title = if player.file.header.title.is_empty() {
                    "Untitled".to_string()
                } else {
                    player.file.header.title.clone()
                };
                let author = if player.file.header.author.is_empty() {
                    "Unknown".to_string()
                } else {
                    player.file.header.author.clone()
                };
                let copyright = player.file.header.copyright.clone();
                let song_count = player.file.header.song_count;
                ui.label(egui::RichText::new(&title).strong().size(15.0));
                ui.label(format!("Author: {author}"));
                if !copyright.is_empty() {
                    ui.label(format!("Copyright: {copyright}"));
                }
                let secs = player.elapsed_seconds() as u64;
                ui.label(format!(
                    "Track {} / {}   |   {:02}:{:02}",
                    player.current_song,
                    song_count,
                    secs / 60,
                    secs % 60
                ));

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("|< Prev").clicked() {
                        player.prev_song();
                    }
                    let play_label = if player.playing { "Pause" } else { "Play" };
                    if ui.button(play_label).clicked() {
                        player.playing = !player.playing;
                    }
                    if ui.button("Restart").clicked() {
                        let song = player.current_song;
                        player.select_song(song);
                        player.playing = true;
                    }
                    if ui.button("Next >|").clicked() {
                        player.next_song();
                    }
                });

                if song_count > 1 {
                    ui.add_space(4.0);
                    let mut song = player.current_song as usize;
                    let max_song = song_count as usize;
                    if ui
                        .add(egui::Slider::new(&mut song, 1..=max_song).text("Track"))
                        .changed()
                    {
                        player.select_song(song as u8);
                    }
                }
            } else {
                ui.label("No GBS file loaded.");
                ui.label("Click 'Open GBS...' or use FILE -> Open to load a .gbs file.");
            }
        });

        self.show_gbs_window = open;
        if open_clicked {
            if self.open_gbs_dialog() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.window_title.clone()));
            }
        }
        if close_clicked {
            self.close_gbs();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.window_title.clone()));
        }
        if record_toggle {
            if self.wav_writer.is_some() {
                self.stop_audio_recording();
            } else {
                self.start_audio_recording();
            }
        }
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
        let ra_blob = snapshot.ra_progress.clone();
        snapshot.bus.take_frame_ready();
        let _ = snapshot.bus.take_audio_samples();
        self.serial_cursor = snapshot.bus.serial_output().len();
        let frame_duration = frame_duration_for_clock(snapshot.bus.clock_hz());
        let (disp_w, disp_h) = display_size(snapshot.bus.is_sgb(), self.settings.sgb_border);
        let sgb_mode = snapshot.bus.is_sgb();
        self.emu = Some(snapshot);
        if let Some(client) = &self.ra_client {
            if client.game_loaded() {
                client.deserialize_progress(ra_blob.as_deref());
            }
        }
        self.movie_on_snapshot_load();
        self.rewind_states.clear();
        self.run_ahead_snapshot = None;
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
        self.restore_run_ahead();
        let (Some(path), Some(mut snapshot)) = (self.rom_path.clone(), self.emu.clone()) else {
            return;
        };
        snapshot.ra_progress = current_ra_progress(self.ra_client.as_ref());
        let states = self
            .save_states
            .entry(path.clone())
            .or_insert_with(SaveStates::new);
        if let Some(prev) = states.quick.clone() {
            self.undo_save = Some((path, None, Some(prev), None));
        }
        states.quick = Some(snapshot);
    }

    fn quick_load(&mut self) {
        if self.ra_hardcore() {
            self.ra_blocked("Loading save states is disabled in hardcore mode.");
            return;
        }
        let Some(path) = self.rom_path.clone() else {
            return;
        };
        let Some(mut current) = self.emu.clone() else {
            return;
        };
        current.ra_progress = current_ra_progress(self.ra_client.as_ref());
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
        self.restore_run_ahead();
        let (Some(path), Some(mut snapshot)) = (self.rom_path.clone(), self.emu.clone()) else {
            return;
        };
        snapshot.ra_progress = current_ra_progress(self.ra_client.as_ref());
        let raw = ra_trailer_append(
            snapshot.bus.snapshot_bytes(&snapshot.cpu),
            snapshot.ra_progress.as_deref(),
        );
        let movie_bytes = self.movie.as_ref().map(|m| m.to_bytes());
        let bytes = embed_movie(&raw, movie_bytes.as_deref());
        let prev_bytes = fs::read(slot_path(&path, index, &self.settings.savestates_directory)).ok();
        let states = self.save_states.entry(path.clone()).or_insert_with(SaveStates::new);
        let prev_slot = states.slots.get(index).cloned().flatten();
        if prev_slot.is_some() || prev_bytes.is_some() {
            self.undo_save = Some((path.clone(), Some(index), prev_slot, prev_bytes));
        }
        if let Some(slot) = states.slots.get_mut(index) {
            *slot = Some(snapshot);
        }
        save_slot_file(&path, index, &bytes, &self.settings.savestates_directory);
    }

    fn load_slot(&mut self, index: usize) {
        if self.ra_hardcore() {
            self.ra_blocked("Loading save states is disabled in hardcore mode.");
            return;
        }
        let Some(path) = self.rom_path.clone() else {
            return;
        };
        let Some(mut current) = self.emu.clone() else {
            return;
        };
        current.ra_progress = current_ra_progress(self.ra_client.as_ref());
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
                let (state_bytes, embedded) = match extract_movie(&bytes) {
                    Some(pair) => pair,
                    None => return,
                };
                let (core, blob) = ra_trailer_strip(&state_bytes);
                if !candidate.bus.restore_snapshot_bytes(&mut candidate.cpu, core) {
                    return;
                }
                candidate.ra_progress = blob;
                if let Some(mb) = embedded {
                    if let Some(mv) = accugb::movie::Movie::from_bytes(&mb) {
                        self.movie = Some(mv);
                        self.movie_frame = self.movie.as_ref().unwrap().total_frames();
                        self.movie_read_only = false;
                    }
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
            let (core, blob) = ra_trailer_strip(&bytes);
            if candidate.bus.restore_snapshot_bytes(&mut candidate.cpu, core) {
                candidate.ra_progress = blob;
                states.slots[i] = Some(candidate);
            }
        }
    }

    fn undo_last_load(&mut self) {
        if self.ra_hardcore() {
            self.ra_blocked("Loading save states is disabled in hardcore mode.");
            return;
        }
        let Some(path) = self.rom_path.clone() else {
            return;
        };
        let Some(mut current) = self.emu.clone() else {
            return;
        };
        current.ra_progress = current_ra_progress(self.ra_client.as_ref());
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

    fn undo_last_save(&mut self) {
        let Some(path) = self.rom_path.clone() else {
            return;
        };
        let Some((undo_path, slot_idx, prev_slot, prev_bytes)) = self.undo_save.take() else {
            return;
        };
        if undo_path != path {
            self.undo_save = Some((undo_path, slot_idx, prev_slot, prev_bytes));
            return;
        }
        let states = self
            .save_states
            .entry(path.clone())
            .or_insert_with(SaveStates::new);
        match slot_idx {
            None => {
                let current_quick = states.quick.take();
                states.quick = prev_slot;
                if let Some(curr) = current_quick {
                    self.undo_save = Some((path, None, Some(curr), None));
                }
            }
            Some(index) => {
                let spath = slot_path(&path, index, &self.settings.savestates_directory);
                let current_bytes = fs::read(&spath).ok();
                let current_slot = states.slots.get(index).cloned().flatten();
                if let Some(slot) = states.slots.get_mut(index) {
                    *slot = prev_slot;
                }
                if let Some(bytes) = prev_bytes {
                    save_slot_file(&path, index, &bytes, &self.settings.savestates_directory);
                } else {
                    let _ = fs::remove_file(&spath);
                }
                if current_slot.is_some() || current_bytes.is_some() {
                    self.undo_save = Some((path, Some(index), current_slot, current_bytes));
                }
            }
        }
    }

    fn current_sync_block(&self) -> accugb::movie::SyncBlock {
        let console_kind = match self.console_setting {
            ConsoleKind::Auto => 0,
            ConsoleKind::Dmg => 1,
            ConsoleKind::Sgb => 2,
            ConsoleKind::Cgb => 3,
            ConsoleKind::Agb => 4,
        };
        let revision = match self.revision_setting {
            RevisionKind::Dmg0 => 0,
            RevisionKind::Dmg => 1,
            RevisionKind::Mgb => 2,
            RevisionKind::SgbNtsc => 3,
            RevisionKind::SgbPal => 4,
            RevisionKind::Sgb2 => 5,
            RevisionKind::Cgb0 => 6,
            RevisionKind::CgbA => 7,
            RevisionKind::CgbB => 8,
            RevisionKind::Cgb => 9,
            RevisionKind::CgbD => 10,
            RevisionKind::CgbE => 11,
            RevisionKind::Agb0 => 12,
            RevisionKind::Agb => 13,
        };
        let boot_mode = match self.settings.boot {
            BootMode::BuiltIn => 0,
            BootMode::BootRom => 1,
            BootMode::Custom => 2,
        };
        let rtc_mode = match self.settings.rtc {
            RtcMode::Accurate => 0,
            RtcMode::SyncToSystemClock => 1,
        };
        accugb::movie::SyncBlock {
            console_kind,
            revision,
            boot_mode,
            enable_intro: self.settings.enable_intro,
            rtc_mode,
            rtc_seed: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            allow_opposites: self.settings.allow_opposites,
            mouse_tilt: self.settings.mouse_tilt,
            sgb_border: self.settings.sgb_border,
            disable_sgb_colors: self.settings.disable_sgb_colors,
        }
    }

    fn movie_start_record(&mut self) {
        let Some(emu) = &self.emu else {
            self.movie_alert = Some("No ROM loaded.".to_string());
            return;
        };
        if emu.bus.workboy_enabled() {
            self.movie_alert = Some("Stop the WorkBoy before recording a movie.".to_string());
            return;
        }
        if self.settings.camera_source == CameraSource::Webcam {
            self.movie_alert = Some("Webcam camera source is nondeterministic; use Synthetic or Image.".to_string());
            return;
        }
        let rtc_warning = if self.settings.rtc == RtcMode::SyncToSystemClock {
            Some("RTC is set to Sync to System Clock (nondeterministic). Recording will store a seed, but playback may desync.".to_string())
        } else {
            None
        };
        let rom = emu.bus.debug_rom().to_vec();
        let sync = self.current_sync_block();
        if let Some(rom_path) = self.rom_path.clone() {
            self.load_rom_path(rom_path);
        }
        self.movie = Some(accugb::movie::Movie::new(
            sync,
            accugb::movie::crc32(&rom),
            rom.len() as u32,
            env!("CARGO_PKG_VERSION").to_string(),
        ));
        self.movie_frame = 0;
        self.movie_read_only = false;
        self.movie_path = None;
        self.movie_alert = rtc_warning;
        self.paused = false;
    }

    fn movie_stop(&mut self) {
        self.movie = None;
        self.movie_path = None;
        self.movie_frame = 0;
    }

    fn movie_save(&mut self) {
        let Some(path) = self.movie_path.clone() else {
            self.movie_alert = Some("Use Save As from the TAS window (no path set).".to_string());
            return;
        };
        self.movie_write_to(&path);
    }

    fn movie_save_as(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Save Movie")
            .add_filter("AccuGB Text Movie", &["acgb"])
            .add_filter("AccuGB Binary Movie", &["acgbin"])
            .add_filter("BizHawk Movie", &["bk2"])
            .add_filter("VBA Movie", &["vbm"])
            .save_file()
        else {
            return;
        };
        self.movie_path = Some(path.clone());
        self.movie_write_to(&path);
    }

    fn movie_write_to(&mut self, path: &std::path::Path) {
        let Some(mv) = &mut self.movie else {
            return;
        };
        mv.rerecords += 1;
        mv.author = self.movie_author_text.clone();
        let is_bk2 = path
            .extension()
            .and_then(|e| e.to_str())
            .map_or(false, |e| e.eq_ignore_ascii_case("bk2"));
        let is_bin = path
            .extension()
            .and_then(|e| e.to_str())
            .map_or(false, |e| e.eq_ignore_ascii_case("acgbin"));
        let is_vbm = path
            .extension()
            .and_then(|e| e.to_str())
            .map_or(false, |e| e.eq_ignore_ascii_case("vbm"));
        let payload = if is_vbm {
            mv.to_vbm_bytes()
        } else if is_bk2 {
            match mv.to_bk2_bytes() {
                Ok(b) => b,
                Err(e) => {
                    self.movie_alert = Some(format!("Failed to export .bk2: {}", e));
                    return;
                }
            }
        } else if is_bin {
            mv.to_bytes()
        } else {
            mv.to_text().into_bytes()
        };
        if let Err(e) = fs::write(path, payload) {
            self.movie_alert = Some(format!("Failed to save movie: {}", e));
        } else {
            self.movie_alert = Some(format!("Saved movie ({} frames).", mv.total_frames()));
        }
    }

    fn movie_open(&mut self) {
        if self.ra_hardcore() {
            self.ra_blocked("Movie playback is disabled in hardcore mode.");
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title("Open Movie")
            .add_filter("TAS Movie", &["acgb", "acgbin", "bk2", "vbm"])
            .pick_file()
        else {
            return;
        };
        let Ok(data) = fs::read(&path) else {
            self.movie_alert = Some("Failed to read movie file.".to_string());
            return;
        };
        let is_bk2 = path
            .extension()
            .and_then(|e| e.to_str())
            .map_or(false, |e| e.eq_ignore_ascii_case("bk2"))
            || data.starts_with(b"PK\x03\x04");
        let is_vbm = path
            .extension()
            .and_then(|e| e.to_str())
            .map_or(false, |e| e.eq_ignore_ascii_case("vbm"))
            || data.starts_with(b"VBM\x1A");
        let mv = if is_bk2 {
            accugb::movie::Movie::from_bk2_bytes(&data, self.current_sync_block())
        } else if is_vbm {
            accugb::movie::Movie::from_vbm_bytes(&data, self.current_sync_block())
        } else {
            accugb::movie::Movie::from_bytes(&data)
        };
        let Some(mv) = mv else {
            self.movie_alert =
                Some("Not a valid .acgb, .acgbin, .bk2, or .vbm movie.".to_string());
            return;
        };
        let mut warnings = Vec::new();
        if let Some(emu) = &self.emu {
            let rom = emu.bus.debug_rom().to_vec();
            if mv.rom_crc32 != 0 && accugb::movie::crc32(&rom) != mv.rom_crc32 {
                warnings.push("ROM checksum mismatch — this ROM may not be the one the movie was recorded with.".to_string());
            }
        }
        if is_bk2 || is_vbm {
            self.console_setting = match mv.sync.console_kind {
                1 => ConsoleKind::Dmg,
                2 => ConsoleKind::Sgb,
                3 => ConsoleKind::Cgb,
                4 => ConsoleKind::Agb,
                _ => ConsoleKind::Auto,
            };
            self.revision_setting = match mv.sync.revision {
                0 => RevisionKind::Dmg0,
                1 => RevisionKind::Dmg,
                2 => RevisionKind::Mgb,
                3 => RevisionKind::SgbNtsc,
                4 => RevisionKind::SgbPal,
                5 => RevisionKind::Sgb2,
                6 => RevisionKind::Cgb0,
                7 => RevisionKind::CgbA,
                8 => RevisionKind::CgbB,
                9 => RevisionKind::Cgb,
                10 => RevisionKind::CgbD,
                11 => RevisionKind::CgbE,
                12 => RevisionKind::Agb0,
                13 => RevisionKind::Agb,
                _ => self.revision_setting,
            };
            self.settings.boot = match mv.sync.boot_mode {
                1 => BootMode::BootRom,
                2 => BootMode::Custom,
                _ => BootMode::BuiltIn,
            };
            self.settings.enable_intro = mv.sync.enable_intro;
            self.settings.allow_opposites = mv.sync.allow_opposites;
        } else {
            let cur = self.current_sync_block();
            if cur.console_kind != mv.sync.console_kind
                || cur.revision != mv.sync.revision
                || cur.boot_mode != mv.sync.boot_mode
                || cur.enable_intro != mv.sync.enable_intro
                || cur.allow_opposites != mv.sync.allow_opposites
            {
                warnings.push("Emulation settings differ from the movie's sync block; playback may desync.".to_string());
            }
        }
        if mv.sync.rtc_mode == 1 {
            warnings.push("Movie was recorded with Sync-to-System RTC; playback may desync.".to_string());
        }
        if mv.vbm_savestate_start {
            warnings.push("Movie starts from a VBA savestate; starting from power-on instead, playback may desync.".to_string());
        }
        if let Some(rom_path) = self.rom_path.clone() {
            self.load_rom_path_inner(rom_path, !mv.skip_disk_sram);
        }
        if !mv.embedded_sram.is_empty() {
            if let Some(emu) = &mut self.emu {
                emu.bus.load_cartridge_save_data(&mv.embedded_sram);
            }
        }
        self.movie = Some(mv);
        self.movie_path = Some(path);
        self.movie_frame = 0;
        self.gambatte_next_blank_t = self
            .emu
            .as_ref()
            .map_or(0, |e| e.bus.t_cycles().saturating_add(70_224));
        self.movie_read_only = true;
        self.paused = false;
        self.movie_alert = Some(if warnings.is_empty() {
            format!("Movie loaded ({} frames).", self.movie.as_ref().unwrap().total_frames())
        } else {
            warnings.join(" ")
        });
    }

    fn movie_reset(&mut self) {
        let Some(path) = self.rom_path.clone() else {
            return;
        };
        let recording = self.movie.is_some() && !self.movie_read_only;
        if recording {
            if let Some(mv) = &mut self.movie {
                mv.push_reset();
            }
        }
        let saved_movie = self.movie.clone();
        let saved_movie_path = self.movie_path.clone();
        let saved_movie_frame = self.movie_frame;
        let saved_read_only = self.movie_read_only;
        if !self.load_rom_path(path) {
            return;
        }
        if recording {
            self.movie = saved_movie;
            self.movie_path = saved_movie_path;
            self.movie_frame = saved_movie_frame;
            self.movie_read_only = saved_read_only;
            self.movie_alert = Some(format!("Recorded reset at frame {}.", saved_movie_frame));
        }
    }

    fn movie_power_cycle(&mut self) {
        let Some(path) = self.rom_path.clone() else {
            return;
        };
        let recording = self.movie.is_some() && !self.movie_read_only;
        let saved_ram = self.emu.as_ref().map(|e| e.bus.cartridge_save_data());
        if recording {
            if let Some(mv) = &mut self.movie {
                mv.push_power_cycle();
            }
        }
        let saved_movie = self.movie.clone();
        let saved_movie_path = self.movie_path.clone();
        let saved_movie_frame = self.movie_frame;
        let saved_read_only = self.movie_read_only;
        if self.settings.autosave_sram {
            if let Some(emu) = &mut self.emu {
                save_battery_ram(&self.sav_path, &mut emu.bus);
            }
        }
        if !self.load_rom_path(path) {
            return;
        }
        if let Some(ram) = saved_ram {
            if let Some(emu) = &mut self.emu {
                emu.bus.load_cartridge_save_data(&ram);
            }
        }
        if recording {
            self.movie = saved_movie;
            self.movie_path = saved_movie_path;
            self.movie_frame = saved_movie_frame;
            self.movie_read_only = saved_read_only;
            self.movie_alert = Some(format!(
                "Recorded power cycle at frame {}.",
                saved_movie_frame
            ));
        }
    }

    fn render_emu_frame_rgb24(&self) -> Vec<u8> {
        let Some(emu) = &self.emu else {
            return vec![0; SCREEN_WIDTH * SCREEN_HEIGHT * 3];
        };
        let mut out = Vec::with_capacity(SCREEN_WIDTH * SCREEN_HEIGHT * 3);
        if emu.bus.is_cgb() || emu.bus.is_compat() {
            for &px in emu.bus.framebuffer_rgb().iter() {
                let c = accugb::video::correct_rgb555(
                    px,
                    self.settings.gbc_lcd_colors,
                    self.gbc_lut.as_deref(),
                );
                out.extend_from_slice(&c);
            }
        } else {
            for &shade in emu.bus.framebuffer().iter() {
                let c = self.gb_palette[(shade & 0x03) as usize];
                out.push((c >> 16) as u8);
                out.push((c >> 8) as u8);
                out.push(c as u8);
            }
        }
        out
    }

    fn movie_export_frames(&mut self) {
        let Some(mv) = self.movie.clone() else {
            return;
        };
        if let Some(path) = self.rom_path.clone() {
            self.load_rom_path(path);
        }
        self.movie = Some(mv.clone());
        self.movie_read_only = true;
        self.movie_frame = 0;
        self.paused = false;
        let Some(dir) = rfd::FileDialog::new()
            .set_title("Export Frames To Folder")
            .pick_folder()
        else {
            return;
        };
        let mut exported = 0u64;
        for frame in 0..mv.total_frames() {
            let Some(b) = mv.input_at_frame(frame) else {
                continue;
            };
            let Some(emu) = &mut self.emu else {
                return;
            };
            if mv.is_power_cycle_at(frame) {
                emu.bus.power_cycle_preserving_ram();
            }
            if mv.is_reset_at(frame) {
                emu.bus.replay_reset();
            }
            emu.bus.set_frame_input(byte_to_states(b));
            let start = emu.bus.m_cycles();
            while !emu.bus.take_frame_ready() && emu.bus.m_cycles() - start < 300_000 {
                emu.cpu.step(&mut emu.bus);
            }
            let _ = emu.bus.take_audio_samples();
            let rgb = self.render_emu_frame_rgb24();
            if let Some(img) =
                image::RgbImage::from_raw(SCREEN_WIDTH as u32, SCREEN_HEIGHT as u32, rgb)
            {
                let out = dir.join(format!("frame_{:06}.png", frame));
                if img.save(&out).is_ok() {
                    exported += 1;
                }
            }
        }
        self.movie_alert = Some(format!("Exported {} frames to {}.", exported, dir.display()));
        self.video_dirty = true;
    }

    fn movie_export_avi(&mut self, use_ffmpeg: bool) {
        if self.avi_export_state.is_some() {
            self.movie_alert = Some("Video export already in progress.".to_owned());
            return;
        }
        let Some(mv) = self.movie.clone() else {
            return;
        };
        let out_path = if use_ffmpeg {
            rfd::FileDialog::new()
                .set_title("Export MP4 (FFmpeg)")
                .add_filter("MP4 Video", &["mp4"])
                .save_file()
        } else {
            rfd::FileDialog::new()
                .set_title("Export AVI")
                .add_filter("AVI Video", &["avi"])
                .save_file()
        };
        let Some(out_path) = out_path else {
            return;
        };
        if let Some(path) = self.rom_path.clone() {
            self.load_rom_path(path);
        }
        let Some(mut worker_emu) = self.emu.clone() else {
            return;
        };
        self.movie = Some(mv.clone());
        self.movie_read_only = true;
        self.movie_frame = 0;
        let sample_rate = self
            .audio
            .as_ref()
            .map(|(_, _, r)| *r as u32)
            .unwrap_or(44_100);
        let gb_palette = self.gb_palette;
        let gbc_lcd_colors = self.settings.gbc_lcd_colors;
        let gbc_lut = self.gbc_lut.clone();
        let total = mv.total_frames();
        let cancel = Arc::new(AtomicBool::new(false));
        let label = if use_ffmpeg { "MP4" } else { "AVI" };
        let progress = Arc::new(Mutex::new(AviExportProgress {
            done: 0,
            finished: false,
            cancel: Arc::clone(&cancel),
            message: format!("Exporting {}: 0 / {}...", label, total),
        }));
        self.avi_export_state = Some(Arc::clone(&progress));
        self.movie_alert = Some(format!("Exporting {}: 0 / {}...", label, total));
        let avi_path = if use_ffmpeg {
            out_path.with_extension("tmp.avi")
        } else {
            out_path.clone()
        };
        std::thread::spawn(move || {
            worker_emu.bus.set_apu_sample_rate(sample_rate as u64);
            let _ = worker_emu.bus.take_audio_samples();
            let mut avi = match accugb::avi::AviWriter::create(
                &avi_path,
                SCREEN_WIDTH as u32,
                SCREEN_HEIGHT as u32,
                4_194_304,
                70_224,
                sample_rate,
            ) {
                Ok(w) => w,
                Err(_) => {
                    if let Ok(mut p) = progress.lock() {
                        p.finished = true;
                        p.message = format!("Failed to create {}.", avi_path.display());
                    }
                    return;
                }
            };
            let mut exported = 0u64;
            for frame in 0..total {
                if cancel.load(Ordering::Relaxed) {
                    drop(avi);
                    let _ = fs::remove_file(&avi_path);
                    if let Ok(mut p) = progress.lock() {
                        p.done = exported;
                        p.finished = true;
                        p.message = format!("{} export cancelled.", label);
                    }
                    return;
                }
                let Some(b) = mv.input_at_frame(frame) else {
                    continue;
                };
                if mv.is_power_cycle_at(frame) {
                    worker_emu.bus.power_cycle_preserving_ram();
                }
                if mv.is_reset_at(frame) {
                    worker_emu.bus.replay_reset();
                }
                worker_emu.bus.set_frame_input(byte_to_states(b));
                let start = worker_emu.bus.m_cycles();
                while !worker_emu.bus.take_frame_ready()
                    && worker_emu.bus.m_cycles() - start < 300_000
                {
                    worker_emu.cpu.step(&mut worker_emu.bus);
                }
                let samples = worker_emu.bus.take_audio_samples();
                let mut rgb = Vec::with_capacity(SCREEN_WIDTH * SCREEN_HEIGHT * 3);
                if worker_emu.bus.is_cgb() || worker_emu.bus.is_compat() {
                    for &px in worker_emu.bus.framebuffer_rgb().iter() {
                        let c = accugb::video::correct_rgb555(
                            px,
                            gbc_lcd_colors,
                            gbc_lut.as_deref(),
                        );
                        rgb.extend_from_slice(&c);
                    }
                } else {
                    for &shade in worker_emu.bus.framebuffer().iter() {
                        let c = gb_palette[(shade & 0x03) as usize];
                        rgb.push((c >> 16) as u8);
                        rgb.push((c >> 8) as u8);
                        rgb.push(c as u8);
                    }
                }
                if avi.write_video_frame(&rgb).is_err() || avi.write_audio_samples(&samples).is_err()
                {
                    if let Ok(mut p) = progress.lock() {
                        p.finished = true;
                        p.message = format!("{} write failed.", label);
                    }
                    return;
                }
                exported += 1;
                if exported % 15 == 0 || exported == total {
                    if let Ok(mut p) = progress.lock() {
                        p.done = exported;
                        p.message = format!("Exporting {}: {} / {}...", label, exported, total);
                    }
                }
            }
            if avi.finish().is_err() {
                if let Ok(mut p) = progress.lock() {
                    p.done = exported;
                    p.finished = true;
                    p.message = format!("Failed to finalize {}.", label);
                }
                return;
            }
            let msg = if use_ffmpeg {
                if let Ok(mut p) = progress.lock() {
                    p.message = "Encoding MP4 with FFmpeg...".to_owned();
                }
                let status = std::process::Command::new("ffmpeg")
                    .arg("-y")
                    .arg("-i")
                    .arg(&avi_path)
                    .arg("-c:v")
                    .arg("libx264")
                    .arg("-pix_fmt")
                    .arg("yuv420p")
                    .arg("-crf")
                    .arg("18")
                    .arg("-c:a")
                    .arg("aac")
                    .arg(&out_path)
                    .status();
                match status {
                    Ok(s) if s.success() => {
                        let _ = fs::remove_file(&avi_path);
                        format!("Exported {} frames to {}.", exported, out_path.display())
                    }
                    Ok(_) => format!(
                        "FFmpeg failed; raw AVI kept at {}.",
                        avi_path.display()
                    ),
                    Err(_) => format!(
                        "FFmpeg not found on PATH; raw AVI kept at {}.",
                        avi_path.display()
                    ),
                }
            } else {
                format!("Exported {} frames to {}.", exported, out_path.display())
            };
            if let Ok(mut p) = progress.lock() {
                p.done = exported;
                p.finished = true;
                p.message = msg;
            }
        });
    }

    fn movie_on_snapshot_load(&mut self) {
        let Some(mv) = &mut self.movie else {
            return;
        };
        if !self.movie_read_only {
            mv.truncate_to_frame(self.movie_frame);
        }
        self.movie_alert = Some(if self.movie_read_only {
            "Read-only: playback resumes from the loaded state at the current movie frame.".to_string()
        } else {
            "Recording truncated to the loaded state's frame; continuing to record from here.".to_string()
        });
    }

    fn toggle_pause(&mut self) {
        if self.emu.is_none() {
            return;
        }
        if self.ra_hardcore() {
            if let Some(client) = &self.ra_client {
                if !client.can_pause() {
                    return;
                }
            }
        }
        self.restore_run_ahead();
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
            19 => {
                self.paused = true;
                if !self.settings.skip_lag_frames {
                    self.debug_step_frame();
                }
                loop {
                    let before = self.movie_frame;
                    self.debug_step_frame();
                    let lagged = self
                        .movie
                        .as_ref()
                        .map(|m| m.is_lag(before))
                        .unwrap_or(false);
                    if !lagged {
                        break;
                    }
                    if self.movie_frame - before > 600 {
                        break;
                    }
                }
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



    fn next_macro_byte(&mut self) -> Option<u8> {
        if self.ra_hardcore() {
            self.macro_playing = None;
            return None;
        }
        let (idx, pos) = self.macro_playing?;
        let Some(m) = self.tas_macros.get(idx) else {
            self.macro_playing = None;
            return None;
        };
        if pos >= m.sequence.len() {
            self.macro_playing = None;
            return None;
        }
        let byte = m.sequence[pos];
        if pos + 1 >= m.sequence.len() {
            self.macro_playing = None;
        } else {
            self.macro_playing = Some((idx, pos + 1));
        }
        Some(byte)
    }

    fn run_script_for_frame(&mut self) {
        if self.ra_hardcore() || !self.tas_script.running {
            return;
        }
        let Some(emu) = &mut self.emu else {
            return;
        };
        let frame = self.movie_frame;
        let lag_count = self.movie.as_ref().map_or(0, |m| m.lag_count());
        let joypad_in = emu.bus.frame_input_byte();
        let rom_bank = self.debug_rom_bank;
        let vram_bank = emu.bus.debug_vram_bank();
        let wram_bank = emu.bus.debug_wram_bank();
        let sram_bank = emu.bus.debug_ram_bank();
        let mut writes: Vec<(u16, u8)> = Vec::new();
        let (joy_override, ss_actions) = {
            let bus = &emu.bus;
            let read_fn = |addr: u16| bus.debug_read(addr, rom_bank, vram_bank, wram_bank, sram_bank);
            let mut write_fn = |addr: u16, val: u8| {
                writes.push((addr, val));
            };
            let mut host = accugb::script::ScriptHost {
                frame,
                lag_count,
                read_byte: &read_fn,
                write_byte: &mut write_fn,
                joypad_in,
                joypad_override: None,
                draws: Vec::new(),
                logs: Vec::new(),
                savestate_actions: Vec::new(),
                yielded: false,
            };
            self.tas_script.run_frame(&mut host);
            (host.joypad_override, host.savestate_actions)
        };
        for (addr, v) in writes {
            match addr {
                0xA000..=0xBFFF => emu.bus.cheat_write_sram(sram_bank as u8, addr, v),
                0xC000..=0xDFFF => emu.bus.cheat_write_wram(wram_bank, addr, v),
                _ => emu.bus.cheat_write(addr, v),
            }
        }
        if let Some(b) = joy_override {
            emu.bus.set_frame_input(byte_to_states(b));
            if let Some(mv) = self.movie.as_mut() {
                if !self.movie_read_only {
                    mv.set_last_input(b);
                }
            }
        }
        for act in ss_actions {
            match act {
                accugb::script::SaveStateAction::Save(slot) => self.save_slot(slot),
                accugb::script::SaveStateAction::Load(slot) => self.load_slot(slot),
            }
        }
    }

    fn debug_step_frame(&mut self) {
        if self.ra_hardcore() {
            self.ra_blocked("Frame advance is disabled in hardcore mode.");
            return;
        }
        self.restore_run_ahead();
        let macro_byte = self.next_macro_byte();
        if self.emu.is_some() {
            if let Some(emu) = &mut self.emu {
                latch_frame_input_free(
                    &mut emu.bus,
                    &mut self.movie,
                    &mut self.movie_frame,
                    self.movie_read_only,
                    self.settings.autofire_bits,
                    self.settings.autofire_period,
                    self.settings.autohold_bits,
                    &self.extra_players_state,
                    macro_byte,
                );
            }
            self.run_script_for_frame();
            if let Some(emu) = &mut self.emu {
                let is_bk2 = self.movie_read_only
                    && self.movie.as_ref().map_or(false, |m| m.is_bk2);
                let is_gambatte_vblank = self.movie_read_only
                    && self.movie.as_ref().map_or(false, |m| m.is_gambatte_vblank);
                let start_m = emu.bus.m_cycles();
                let start_t = emu.bus.t_cycles();
                let target_t = self.movie_frame.saturating_mul(70_224);
                if is_gambatte_vblank {
                    if self.gambatte_next_blank_t == 0 {
                        self.gambatte_next_blank_t = start_t.saturating_add(70_224);
                    }
                    let max_t = start_t.saturating_add(70_224);
                    while emu.bus.t_cycles() < max_t {
                        let was_lcd = emu.bus.debug_read(0xFF40, 0, 0, 0, 0) & 0x80 != 0;
                        emu.cpu.step(&mut emu.bus);
                        let now_lcd = emu.bus.debug_read(0xFF40, 0, 0, 0, 0) & 0x80 != 0;
                        if was_lcd && !now_lcd {
                            self.gambatte_next_blank_t = emu.bus.t_cycles().saturating_add(70_224);
                        }
                        if emu.bus.take_frame_ready() {
                            self.gambatte_next_blank_t = emu.bus.t_cycles().saturating_add(70_224);
                            break;
                        }
                        if !now_lcd && emu.bus.t_cycles() >= self.gambatte_next_blank_t {
                            self.gambatte_next_blank_t =
                                self.gambatte_next_blank_t.saturating_add(70_224);
                            break;
                        }
                    }
                } else {
                    while if is_bk2 {
                        let _ = emu.bus.take_frame_ready();
                        emu.bus.t_cycles() < target_t
                    } else {
                        !emu.bus.take_frame_ready()
                            && (emu.bus.m_cycles() - start_m)
                                < 17_556 * 4 / emu.bus.cycles_per_m() as u64
                    } {
                        emu.cpu.step(&mut emu.bus);
                    }
                }
                if is_bk2 {
                    emu.bus.flush_pending_vblank_input_if_needed(emu.cpu.halted);
                }
                movie_after_frame(
                    &emu.bus,
                    &emu.cpu,
                    &mut self.movie,
                    self.movie_frame,
                    self.movie_read_only,
                    &mut self.movie_alert,
                );
                if let Some(client) = &self.ra_client {
                    if client.game_loaded() {
                        client.do_frame();
                    }
                }
            }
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
            if entry.enabled && !self.ra_hardcore() {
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
        self.restore_run_ahead();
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
        if self.ra_hardcore() {
            self.ra_blocked("Loading save states is disabled in hardcore mode.");
            return;
        }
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
        self.run_ahead_snapshot = None;
                self.rewind_last_presented = self.presented_frames;
                if let Some(client) = &self.ra_client {
                    if client.game_loaded() {
                        client.deserialize_progress(None);
                    }
                }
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

fn detached_window<F>(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    open: &mut bool,
    center: &mut bool,
    offset: egui::Vec2,
    add_contents: F,
) where
    F: FnOnce(&mut egui::Ui),
{
    let viewport_id = egui::ViewportId::from_hash_of(id);
    let size_id = egui::Id::new("detached_window_size").with(viewport_id);
    let content_h_id = egui::Id::new("detached_window_content_h").with(viewport_id);
    let actual_id = egui::Id::new("detached_window_actual_size").with(viewport_id);
    let grow_only_id = egui::Id::new("detached_window_grow_only").with(viewport_id);
    if !*open {
        ctx.data_mut(|d| {
            d.remove::<egui::Vec2>(size_id);
            d.remove::<f32>(content_h_id);
            d.remove::<egui::Vec2>(actual_id);
            d.remove::<bool>(grow_only_id);
        });
        return;
    }
    let cached_size: Option<egui::Vec2> = ctx.data(|d| d.get_temp(size_id));
    let mut builder = egui::viewport::ViewportBuilder::default()
        .with_title(title.to_owned())
        .with_resizable(true)
        .with_min_inner_size([200.0, 80.0])
        .with_drag_and_drop(true);
    if let Some(size) = cached_size {
        builder = builder.with_inner_size(size);
    } else {
        builder = builder.with_inner_size([200.0, 100.0]);
    }
    if *center {
        let base = ctx.content_rect().center() + offset;
        builder = builder.with_position([base.x - 200.0, base.y - 120.0]);
        *center = false;
    }
    let mut contents = Some(add_contents);
    ctx.show_viewport_immediate(
        viewport_id,
        builder,
        |ctx, _class| {
            let mut frame = egui::Frame::central_panel(&ctx.style());
            let margin = frame.inner_margin.sum();
            let is_sizing_pass = cached_size.is_none();
            let prev_actual_size: Option<egui::Vec2> = ctx.data(|d| d.get_temp(actual_id));
            let actual_now = ctx.content_rect().size();
            if actual_now.x > 1.0 && actual_now.y > 1.0 {
                ctx.data_mut(|d| d.insert_temp(actual_id, actual_now));
            }
            let zoom_scale = if let Some(base) = cached_size {
                let actual = ctx.content_rect().size();
                if actual.x > 1.0 && actual.y > 1.0 && base.x > 1.0 && base.y > 1.0 {
                    (actual.x / base.x).min(actual.y / base.y).sqrt().clamp(0.5, 1.75)
                } else {
                    1.0
                }
            } else {
                1.0
            };
            let scaled_style = (zoom_scale - 1.0).abs() > 0.01;
            let orig_style = if scaled_style && !is_sizing_pass {
                let orig = Arc::clone(ctx.style());
                let mut next = (*orig).clone();
                if let Some(font_id) = next.override_font_id.as_mut() {
                    font_id.size *= zoom_scale;
                }
                for font_id in next.text_styles.values_mut() {
                    font_id.size *= zoom_scale;
                }
                next.spacing.item_spacing *= zoom_scale;
                next.spacing.button_padding *= zoom_scale;
                next.spacing.interact_size *= zoom_scale;
                next.spacing.indent *= zoom_scale;
                next.spacing.icon_width *= zoom_scale;
                next.spacing.icon_width_inner *= zoom_scale;
                next.spacing.icon_spacing *= zoom_scale;
                next.spacing.combo_width *= zoom_scale;
                next.spacing.text_edit_width *= zoom_scale;
                #[cfg(debug_assertions)]
                {
                    next.debug.show_unaligned = false;
                }
                ctx.set_style(next);
                frame.inner_margin = egui::Margin {
                    left: (frame.inner_margin.left as f32 * zoom_scale).round() as i8,
                    right: (frame.inner_margin.right as f32 * zoom_scale).round() as i8,
                    top: (frame.inner_margin.top as f32 * zoom_scale).round() as i8,
                    bottom: (frame.inner_margin.bottom as f32 * zoom_scale).round() as i8,
                };
                Some(orig)
            } else {
                None
            };

            let zoom_id = egui::Id::new("detached_window_zoom").with(viewport_id);
            ctx.data_mut(|d| d.insert_temp(zoom_id, zoom_scale));
            if let Some(f) = contents.take() {
                let mut desired_size_update: Option<egui::Vec2> = None;
                let mut resize_override: Option<egui::Vec2> = None;
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    if is_sizing_pass {
                        let max_rect = egui::Rect::from_min_size(
                            ui.next_widget_position(),
                            egui::vec2(1.0, 2000.0),
                        );
                        let resp = ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(max_rect)
                                .sizing_pass()
                                .invisible(),
                            |ui| {
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                f(ui);
                            },
                        );
                        let measured_size = (resp.response.rect.size() + margin).ceil();
                        desired_size_update = Some(measured_size);
                        let grow_only: bool =
                            ui.ctx().data(|d| d.get_temp(grow_only_id)).unwrap_or(false);
                        if grow_only {
                            ui.ctx().data_mut(|d| d.remove::<bool>(grow_only_id));
                            if let Some(prev_actual) = prev_actual_size {
                                resize_override = Some(egui::vec2(
                                    measured_size.x.max(prev_actual.x),
                                    measured_size.y.max(prev_actual.y),
                                ));
                            }
                        }
                    } else {
                        let avail_h = ui.available_height();
                        let last_h: f32 = ui
                            .ctx()
                            .data(|d| d.get_temp(content_h_id))
                            .unwrap_or(0.0);
                        let pad_y = if last_h > 0.0 && avail_h > last_h {
                            (avail_h - last_h) * 0.5
                        } else {
                            0.0
                        };
                        if pad_y > 0.5 {
                            ui.add_space(pad_y);
                        }
                        let resp = ui.vertical_centered(|ui| {
                            f(ui);
                        });
                        let measured_h = resp.response.rect.height();
                        if measured_h > 1.0 {
                            ui.ctx()
                                .data_mut(|d| d.insert_temp(content_h_id, measured_h));
                        }
                    }
                });
                if let Some(desired_size) = desired_size_update {
                    ctx.data_mut(|d| d.insert_temp(size_id, desired_size));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(
                        resize_override.unwrap_or(desired_size),
                    ));
                    ctx.request_repaint();
                }
            } else {
                egui::CentralPanel::default().frame(frame).show(ctx, |_ui| {});
            }
            if let Some(orig) = orig_style {
                ctx.set_style(orig);
            }
            ctx.data_mut(|d| d.remove::<f32>(zoom_id));
            if ctx.input(|i| i.viewport().close_requested()) {
                *open = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        },
    );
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
        if !value.is_empty() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Clear").clicked() {
                    value.clear();
                    changed = true;
                }
                let btn_w = if ui.is_sizing_pass() {
                    DIRECTORY_PATH_WIDTH
                } else {
                    ui.available_width().max(DIRECTORY_PATH_WIDTH)
                };
                if ui
                    .add(
                        egui::Button::new(display)
                            .wrap_mode(egui::TextWrapMode::Wrap)
                            .min_size(egui::vec2(btn_w, button_h)),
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
            });
        } else {
            let btn_w = if ui.is_sizing_pass() {
                DIRECTORY_PATH_WIDTH
            } else {
                ui.available_width().max(DIRECTORY_PATH_WIDTH)
            };
            if ui
                .add(
                    egui::Button::new(display)
                        .wrap_mode(egui::TextWrapMode::Wrap)
                        .min_size(egui::vec2(btn_w, button_h)),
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
        }
    });
    changed
}

fn effective_ui_scale(ui: &egui::Ui, base_scale: f32) -> f32 {
    let zoom_id = egui::Id::new("detached_window_zoom").with(ui.ctx().viewport_id());
    let zoom: f32 = ui.ctx().data(|d| d.get_temp(zoom_id)).unwrap_or(1.0);
    base_scale * zoom
}

fn settings_row(
    ui: &mut egui::Ui,
    label: &str,
    scale: f32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let font_id = egui::FontSelection::Default.resolve(ui.style());
    let text_size = ui
        .fonts_mut(|fonts| fonts.layout_no_wrap(label.to_owned(), font_id, egui::Color32::WHITE))
        .size();
    let column_w = (SETTINGS_LABEL_WIDTH * scale).max(text_size.x + 8.0);
    let min_row_w = column_w + SETTINGS_ROW_GAP * scale + SETTINGS_FIELD_WIDTH * scale;
    let row_w = if ui.is_sizing_pass() {
        min_row_w
    } else {
        ui.available_width().max(min_row_w)
    };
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
        self.restore_run_ahead();
        #[cfg(windows)]
        if self.ra_hwnd == 0 {
            use raw_window_handle::HasWindowHandle;
            if let Ok(handle) = _frame.window_handle() {
                if let raw_window_handle::RawWindowHandle::Win32(win32) = handle.as_raw() {
                    self.ra_hwnd = win32.hwnd.get() as usize;
                }
            }
        }
        self.ra_poll(ctx);
        #[cfg(windows)]
        if self.ra_hwnd != 0 && !self.ra_raintegration_requested {
            self.ra_try_load_raintegration();
        }
        #[cfg(windows)]
        if !self.ra_auto_login_done
            && (self.ra_raintegration_loaded || self.ra_raintegration_failed)
        {
            self.ra_auto_login();
        }
        if self.ra_hardcore() {
            self.show_debug_window = false;
            self.show_disasm_window = false;
            self.show_ppu_window = false;
            self.show_ram_search_window = false;
            self.show_ram_watch_window = false;
            self.show_script_window = false;
            self.show_tas_window = false;
            self.show_cheats_window = false;
            self.macro_playing = None;
        }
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
        self.extra_players_state = extra_players;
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
        let ff_held = ctx.input(|i| {
            self.settings
                .hotkeys
                .get(20)
                .map(|steps| {
                    steps.iter().all(|s| {
                        egui_key_for_id(&s.key).map_or(false, |k| i.keys_down.contains(&k))
                    })
                })
                .unwrap_or(false)
        });
        let effective_speed = if ff_held {
            self.settings.speed_percent.max(400)
        } else {
            self.settings.speed_percent
        };
        let ra_hardcore_now = self.ra_hardcore();
        let effective_speed = if ra_hardcore_now {
            effective_speed.max(100)
        } else {
            effective_speed
        };
        let effective_frame_duration = Duration::from_nanos(
            (self.frame_duration.as_nanos() * 100 / effective_speed.max(1) as u128) as u64,
        );
        let max_catchup = MAX_CATCHUP_FRAMES.max(effective_speed / 100 * 8);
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
        let focus_pause_wanted =
            self.settings.pause_on_lost_focus && !focused_now && self.emu.is_some();
        if focus_pause_wanted && !self.ra_prev_focus_wanted && self.ra_hardcore() {
            let can_pause = self
                .ra_client
                .as_ref()
                .map_or(true, |client| client.can_pause());
            self.ra_focus_pause_denied = !can_pause;
        }
        if !focus_pause_wanted {
            self.ra_focus_pause_denied = false;
        }
        self.ra_prev_focus_wanted = focus_pause_wanted;
        let effective_paused = self.paused || (focus_pause_wanted && !self.ra_focus_pause_denied);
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
                    let frame_start_t = emu.bus.t_cycles();
                    let is_bk2_frame = self.movie_read_only
                        && self.movie.as_ref().map_or(false, |m| m.is_bk2);
                    let is_gambatte_vblank_frame = self.movie_read_only
                        && self.movie.as_ref().map_or(false, |m| m.is_gambatte_vblank);
                    let mut hit_breakpoint = false;
                    let mut hit_watchpoint = false;
                    let macro_byte = if let Some((idx, pos)) = self.macro_playing {
                        if let Some(m) = self.tas_macros.get(idx) {
                            if pos < m.sequence.len() {
                                let b = m.sequence[pos];
                                self.macro_playing = if pos + 1 >= m.sequence.len() {
                                    None
                                } else {
                                    Some((idx, pos + 1))
                                };
                                Some(b)
                            } else {
                                self.macro_playing = None;
                                None
                            }
                        } else {
                            self.macro_playing = None;
                            None
                        }
                    } else {
                        None
                    };
                    latch_frame_input_free(
                        &mut emu.bus,
                        &mut self.movie,
                        &mut self.movie_frame,
                        self.movie_read_only,
                        self.settings.autofire_bits,
                        self.settings.autofire_period,
                        self.settings.autohold_bits,
                        &self.extra_players_state,
                        macro_byte,
                    );
                    if self.tas_script.running {
                        let frame = self.movie_frame;
                        let lag_count = self.movie.as_ref().map_or(0, |m| m.lag_count());
                        let joypad_in = emu.bus.frame_input_byte();
                        let rom_bank = self.debug_rom_bank;
                        let vram_bank = emu.bus.debug_vram_bank();
                        let wram_bank = emu.bus.debug_wram_bank();
                        let sram_bank = emu.bus.debug_ram_bank();
                        let mut writes: Vec<(u16, u8)> = Vec::new();
                        let joy_override = {
                            let bus = &emu.bus;
                            let read_fn = |addr: u16| {
                                bus.debug_read(addr, rom_bank, vram_bank, wram_bank, sram_bank)
                            };
                            let mut write_fn = |addr: u16, val: u8| {
                                writes.push((addr, val));
                            };
                            let mut host = accugb::script::ScriptHost {
                                frame,
                                lag_count,
                                read_byte: &read_fn,
                                write_byte: &mut write_fn,
                                joypad_in,
                                joypad_override: None,
                                draws: Vec::new(),
                                logs: Vec::new(),
                                savestate_actions: Vec::new(),
                                yielded: false,
                            };
                            self.tas_script.run_frame(&mut host);
                            host.joypad_override
                        };
                        for (addr, v) in writes {
                            if ra_hardcore_now {
                                break;
                            }
                            match addr {
                                0xA000..=0xBFFF => emu.bus.cheat_write_sram(sram_bank as u8, addr, v),
                                0xC000..=0xDFFF => emu.bus.cheat_write_wram(wram_bank, addr, v),
                                _ => emu.bus.cheat_write(addr, v),
                            }
                        }
                        if let Some(b) = joy_override {
                            emu.bus.set_frame_input(byte_to_states(b));
                            if let Some(mv) = self.movie.as_mut() {
                                if !self.movie_read_only {
                                    mv.set_last_input(b);
                                }
                            }
                        }
                    }
                    let bk2_target_t = self.movie_frame.saturating_mul(70_224);
                    let gambatte_max_t = frame_start_t.saturating_add(70_224);
                    if is_gambatte_vblank_frame && self.gambatte_next_blank_t == 0 {
                        self.gambatte_next_blank_t = gambatte_max_t;
                    }
                    while if is_gambatte_vblank_frame {
                        emu.bus.t_cycles() < gambatte_max_t
                    } else if is_bk2_frame {
                        let _ = emu.bus.take_frame_ready();
                        emu.bus.t_cycles() < bk2_target_t
                    } else {
                        !emu.bus.take_frame_ready()
                            && (emu.bus.m_cycles() - frame_start_m)
                                < 17_556 * 4 / emu.bus.cycles_per_m() as u64
                    } {
                        if self.breakpoint_skip_once {
                            self.breakpoint_skip_once = false;
                        } else if !ra_hardcore_now
                            && !self.settings.breakpoints.is_empty()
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
                            let text = self.symbols.annotate_disasm(
                                &text,
                                self.debug_rom_bank,
                                self.debug_vram_bank,
                                self.debug_wram_bank,
                                self.debug_sram_bank,
                            );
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
                        let was_lcd = if is_gambatte_vblank_frame {
                            emu.bus.debug_read(0xFF40, 0, 0, 0, 0) & 0x80 != 0
                        } else {
                            false
                        };
                        emu.cpu.step(&mut emu.bus);
                        if is_gambatte_vblank_frame {
                            let now_lcd = emu.bus.debug_read(0xFF40, 0, 0, 0, 0) & 0x80 != 0;
                            if was_lcd && !now_lcd {
                                self.gambatte_next_blank_t =
                                    emu.bus.t_cycles().saturating_add(70_224);
                            }
                            if emu.bus.take_frame_ready() {
                                self.gambatte_next_blank_t =
                                    emu.bus.t_cycles().saturating_add(70_224);
                                break;
                            }
                            if !now_lcd && emu.bus.t_cycles() >= self.gambatte_next_blank_t {
                                self.gambatte_next_blank_t =
                                    self.gambatte_next_blank_t.saturating_add(70_224);
                                break;
                            }
                        }
                        let watch_hit = emu.bus.take_watch_hit();
                        if !ra_hardcore_now && watch_hit.is_some() {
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
                    if is_bk2_frame {
                        emu.bus.flush_pending_vblank_input_if_needed(emu.cpu.halted);
                    }
                    movie_after_frame(
                        &emu.bus,
                        &emu.cpu,
                        &mut self.movie,
                        self.movie_frame,
                        self.movie_read_only,
                        &mut self.movie_alert,
                    );
                    ran += 1;
                    self.presented_frames += 1;
                    if let Some(client) = &self.ra_client {
                        if client.game_loaded() {
                            client.do_frame();
                        }
                    }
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
                    if ra_hardcore_now {
                        break;
                    }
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
                if !ra_hardcore_now && self.presented_frames != self.rewind_last_presented {
                    let snap = snapshot_bytes_with_ra(
                        self.ra_client.as_ref(),
                        &emu.bus,
                        &emu.cpu,
                    );
                    self.rewind_states.push_back(snap);
                    while self.rewind_states.len() > 360 {
                        self.rewind_states.pop_front();
                    }
                    self.rewind_last_presented = self.presented_frames;
                }
            } else if let Some(player) = &mut self.gbs_player {
                if player.playing {
                    for _ in 0..frames_to_run {
                        player.step_frame();
                    }
                }
            }
            self.sync_game_genie_patches();
        }
        if effective_paused && self.ra_last_idle.elapsed() >= Duration::from_secs(1) {
            if let Some(client) = &self.ra_client {
                if client.game_loaded() {
                    client.idle();
                }
            }
            self.ra_last_idle = Instant::now();
        }

        let print_jobs = match &mut self.emu {
            Some(emu) => emu.bus.take_print_jobs(),
            None => Vec::new(),
        };
        for job in &print_jobs {
            save_print_job(job, &self.settings);
        }

        let mut new_samples = if let Some(emu) = &mut self.emu {
            emu.bus.take_audio_samples()
        } else if let Some(player) = &mut self.gbs_player {
            player.take_audio_samples()
        } else {
            Vec::new()
        };
        if self.settings.run_ahead_frames > 0
            && frames_run > 0
            && self.movie.is_none()
            && !effective_paused
            && !ra_hardcore_now
        {
            if let Some(emu) = &mut self.emu {
                self.run_ahead_snapshot = Some(snapshot_bytes_with_ra(
                    self.ra_client.as_ref(),
                    &emu.bus,
                    &emu.cpu,
                ));
                let input = byte_to_states(emu.bus.frame_input_byte());
                for _ in 0..self.settings.run_ahead_frames {
                    emu.bus.set_frame_input(input);
                    let start_m = emu.bus.m_cycles();
                    while !emu.bus.take_frame_ready()
                        && (emu.bus.m_cycles() - start_m)
                            < 17_556 * 4 / emu.bus.cycles_per_m() as u64
                    {
                        emu.cpu.step(&mut emu.bus);
                    }
                }
                let _ = emu.bus.take_audio_samples();
                self.video_dirty = true;
            }
        }
        if !new_samples.is_empty() {
            let gain = self.settings.volume as f32 / 100.0;
            let depth = self.settings.audio_depth;
            for sample in new_samples.iter_mut() {
                *sample = quantize_sample(*sample * gain, depth);
            }
            new_samples = resample_for_speed(&new_samples, effective_speed);
            if let Some(writer) = &mut self.wav_writer {
                if let Err(e) = writer.write_samples(&new_samples) {
                    self.audio_record_error = Some(format!("WAV write error: {e}"));
                    self.wav_writer = None;
                }
            }
            if self.settings.audio_enabled {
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
                    if let Some(rate) = target_rate {
                        if let Some(emu) = &mut self.emu {
                            emu.bus.set_apu_sample_rate(rate);
                        } else if let Some(player) = &mut self.gbs_player {
                            player.set_sample_rate(rate);
                        }
                    }
                }
            }
        }

        {
            if let Some(emu) = &self.emu {
                let bus = &emu.bus;
                let rom_bank = self.debug_rom_bank;
                let vram_bank = bus.debug_vram_bank();
                let wram_bank = bus.debug_wram_bank();
                let sram_bank = bus.debug_ram_bank();
                let read = |addr: u16| bus.debug_read(addr, rom_bank, vram_bank, wram_bank, sram_bank);
                if self.show_ram_search_window || self.ram_search.auto_search {
                    self.ram_search.refresh(read);
                }
                if self.show_ram_watch_window
                    || (self.settings.show_watch_hud && self.ram_watch.has_pinned())
                {
                    self.ram_watch.refresh(read);
                }
            }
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
            let undo_save_available = match (&self.rom_path, &self.undo_save) {
                (Some(path), Some((undo_path, _, _, _))) => path == undo_path,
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
                                    undo_save_available,
                                    egui::Button::new("Undo Save Overwrite")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.undo_last_save();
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
                                if ui.button("RAM Search").clicked() {
                                    self.show_ram_search_window = true;
                                    self.center_ram_search_window = true;
                                    ui.close();
                                }
                                if ui.button("RAM Watch").clicked() {
                                    self.show_ram_watch_window = true;
                                    self.center_ram_watch_window = true;
                                    ui.close();
                                }
                                if ui.button("Lua Script").clicked() {
                                    self.show_script_window = true;
                                    self.center_script_window = true;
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
                            if ui
                                .add(
                                    egui::Button::new("TAS")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_tas_window = true;
                                self.center_tas_window = true;
                                ui.close();
                            }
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
                            if ui
                                .add(
                                    egui::Button::new("GBS Player")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_gbs_window = true;
                                self.center_gbs_window = true;
                                ui.close();
                            }
                            let rec_label = if let Some(w) = &self.wav_writer {
                                let secs = w.recorded_seconds() as u64;
                                format!("Stop Audio Recording ({}:{:02})", secs / 60, secs % 60)
                            } else {
                                "Record Audio...".to_string()
                            };
                            if ui
                                .add_enabled(
                                    self.emu.is_some()
                                        || self.gbs_player.is_some()
                                        || self.wav_writer.is_some(),
                                    egui::Button::new(rec_label)
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                if self.wav_writer.is_some() {
                                    self.stop_audio_recording();
                                } else {
                                    self.start_audio_recording();
                                }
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
                                self.update_check_auto_popup = false;
                                spawn_update_check(Arc::clone(&self.update_check_state));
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
                            if ui
                                .add(
                                    egui::Button::new("RA")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_ra_window = true;
                                self.center_ra_window = true;
                                ui.close();
                            }
                            if ui
                                .add(
                                    egui::Button::new("Achievements")
                                        .wrap_mode(egui::TextWrapMode::Wrap)
                                        .min_size(egui::vec2(item_width, 0.0)),
                                )
                                .clicked()
                            {
                                self.show_ra_list_window = true;
                                self.center_ra_list_window = true;
                                ui.close();
                            }
                            for item in self.ra_raintegration_menu.clone() {
                                if item.label.is_empty() {
                                    ui.separator();
                                    continue;
                                }
                                let clean_label = item.label.replace('&', "");
                                let label = if item.checked {
                                    format!("✓ {}", clean_label)
                                } else {
                                    clean_label
                                };
                                if ui
                                    .add_enabled(
                                        item.enabled,
                                        egui::Button::new(label)
                                            .wrap_mode(egui::TextWrapMode::Wrap)
                                            .min_size(egui::vec2(item_width, 0.0)),
                                    )
                                    .clicked()
                                {
                                    #[cfg(windows)]
                                    if let Some(client) = &self.ra_client {
                                        client.activate_raintegration_menu_item(item.id);
                                    }
                                    ui.close();
                                }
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
                    if self.settings.sharpen_percent > 0 {
                        accugb::video::apply_sharpen(
                            &mut self.rgba,
                            self.disp_w,
                            self.disp_h,
                            self.settings.sharpen_percent as f32 / 100.0,
                        );
                    }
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
                    let size = if self.settings.integer_scale == accugb::video::IntegerScale::Off {
                        if fit_scale.is_finite() && fit_scale > 0.0 {
                            egui::vec2(
                                aspect_w * fit_scale,
                                self.disp_h as f32 * fit_scale,
                            )
                        } else {
                            egui::vec2(aspect_w, self.disp_h as f32)
                        }
                    } else if crisp_scale.is_finite() && crisp_scale >= 1.0 {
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
                    if self.settings.bezel == accugb::video::Bezel::Full {
                        let inflate = 14.0;
                        ui.painter().rect_filled(
                            rect.expand(inflate),
                            egui::CornerRadius::same(18),
                            egui::Color32::from_gray(28),
                        );
                        ui.painter().rect_stroke(
                            rect.expand(inflate),
                            egui::CornerRadius::same(18),
                            egui::Stroke::new(1.5, egui::Color32::from_gray(90)),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if self.settings.shader_preset != accugb::video::ShaderPreset::Off {
                        let cb = eframe::egui_wgpu::Callback::new_paint_callback(
                            rect,
                            accugb::shader::ShaderCallback {
                                rgba: Arc::new(self.rgba.clone()),
                                width: self.disp_w as u32,
                                height: self.disp_h as u32,
                                preset: self.settings.shader_preset,
                                dst_size: [rect.width() * ppp, rect.height() * ppp],
                            },
                        );
                        ui.painter().add(cb);
                    } else {
                        let sized = egui::load::SizedTexture::new(texture.id(), size);
                        ui.put(rect, egui::Image::new(sized));
                    }
                    match self.settings.bezel {
                        accugb::video::Bezel::Off => {}
                        accugb::video::Bezel::Minimal => {
                            let stroke = egui::Stroke::new(
                                2.0,
                                egui::Color32::from_black_alpha(110),
                            );
                            ui.painter().rect_stroke(
                                rect.expand(1.0),
                                egui::CornerRadius::same(6),
                                stroke,
                                egui::StrokeKind::Inside,
                            );
                        }
                        accugb::video::Bezel::Full => {
                            ui.painter().rect_stroke(
                                rect.expand(2.0),
                                egui::CornerRadius::same(6),
                                egui::Stroke::new(2.0, egui::Color32::from_black_alpha(110)),
                                egui::StrokeKind::Inside,
                            );
                        }
                    }
                    if self.settings.lcd_grid != accugb::video::LcdGrid::Off {
                        let alpha = match self.settings.lcd_grid {
                            accugb::video::LcdGrid::Subtle => 36,
                            accugb::video::LcdGrid::Strong => 92,
                            accugb::video::LcdGrid::DmgMatrix => 64,
                            accugb::video::LcdGrid::Off => 0,
                        };
                        let cell_w = size.x / self.disp_w as f32;
                        let cell_h = size.y / self.disp_h as f32;
                        let line_col = egui::Color32::from_black_alpha(alpha);
                        let gl = |min: egui::Pos2, max: egui::Pos2| {
                            ui.painter().line_segment(
                                [min, max],
                                egui::Stroke::new(1.0, line_col),
                            );
                        };
                        if cell_w > 1.5 {
                            for x in 1..self.disp_w {
                                let lx = rect.min.x + cell_w * x as f32;
                                gl(
                                    egui::pos2(lx, rect.min.y),
                                    egui::pos2(lx, rect.max.y),
                                );
                            }
                        }
                        if cell_h > 1.5 {
                            for y in 1..self.disp_h {
                                let ly = rect.min.y + cell_h * y as f32;
                                gl(
                                    egui::pos2(rect.min.x, ly),
                                    egui::pos2(rect.max.x, ly),
                                );
                            }
                        }
                    }
                }
                {
                    let now = Instant::now();
                    self.ra_toasts.retain(|toast| toast.until > now);
                    let toast_texts: Vec<String> = self
                        .ra_toasts
                        .iter()
                        .map(|toast| format!("{}\n{}", toast.title, toast.body))
                        .collect();
                    let mut toast_y = panel_avail.min.y + 8.0;
                    for text in toast_texts {
                        let font_id = egui::FontId::new(
                            12.0 * self.ui_font_size / BASE_UI_FONT_SIZE,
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
                        let pos = egui::pos2(panel_avail.max.x - 8.0, toast_y);
                        let bg_rect = egui::Rect::from_min_size(
                            egui::pos2(pos.x - text_size.x - 4.0, pos.y - 2.0),
                            text_size + egui::vec2(8.0, 4.0),
                        );
                        ui.painter().rect_filled(
                            bg_rect,
                            egui::CornerRadius::ZERO,
                            egui::Color32::from_black_alpha(180),
                        );
                        ui.painter().text(
                            pos,
                            egui::Align2::RIGHT_TOP,
                            text,
                            font_id,
                            egui::Color32::WHITE,
                        );
                        toast_y += text_size.y + 12.0;
                    }
                }
                {
                    let mut overlay_lines: Vec<String> = self
                        .ra_trackers
                        .iter()
                        .map(|(id, display)| match self.ra_lboard_titles.get(id) {
                            Some(title) if !title.is_empty() => format!("{title}: {display}"),
                            _ => display.clone(),
                        })
                        .collect();
                    if let Some(challenge) = &self.ra_challenge_overlay {
                        overlay_lines.push(challenge.clone());
                    }
                    if let Some(progress) = &self.ra_progress_overlay {
                        overlay_lines.push(progress.clone());
                    }
                    let mut overlay_y = panel_avail.min.y + 8.0;
                    for text in overlay_lines {
                        let font_id = egui::FontId::new(
                            12.0 * self.ui_font_size / BASE_UI_FONT_SIZE,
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
                        let pos = egui::pos2(panel_avail.center().x, overlay_y);
                        let bg_rect = egui::Rect::from_min_size(
                            egui::pos2(pos.x - text_size.x / 2.0 - 4.0, pos.y - 2.0),
                            text_size + egui::vec2(8.0, 4.0),
                        );
                        ui.painter().rect_filled(
                            bg_rect,
                            egui::CornerRadius::ZERO,
                            egui::Color32::from_black_alpha(160),
                        );
                        ui.painter().text(
                            pos,
                            egui::Align2::CENTER_TOP,
                            text,
                            font_id,
                            egui::Color32::WHITE,
                        );
                        overlay_y += text_size.y + 12.0;
                    }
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
                if self.settings.show_tas_hud {
                    if let Some(mv) = &self.movie {
                        let cur = if self.movie_read_only {
                            mv.input_at_frame(self.movie_frame)
                        } else {
                            None
                        };
                        let byte = cur.unwrap_or_else(|| {
                            self.emu
                                .as_ref()
                                .map(|e| e.bus.frame_input_byte())
                                .unwrap_or(0)
                        });
                        let glyphs = ['R', 'L', 'U', 'D', 'A', 'B', 'S', 'T'];
                        let mut input_str = String::with_capacity(16);
                        for (i, ch) in glyphs.iter().enumerate() {
                            input_str.push(if byte & (1 << i) != 0 { *ch } else { '.' });
                            if i + 1 < glyphs.len() {
                                input_str.push(' ');
                            }
                        }
                        let mode = if self.movie_read_only { "PLAY" } else { "REC" };
                        let hud_text = format!(
                            "{} {}/{} L:{} RR:{}\n{}",
                            mode,
                            self.movie_frame,
                            mv.total_frames(),
                            mv.lag_count(),
                            mv.rerecords,
                            input_str
                        );
                        let font_id = egui::FontId::new(
                            12.0 * self.ui_font_size / BASE_UI_FONT_SIZE,
                            egui::FontFamily::Name("early_gameboy".into()),
                        );
                        let galley = ui.fonts_mut(|fonts| {
                            fonts.layout(
                                hud_text.clone(),
                                font_id.clone(),
                                egui::Color32::WHITE,
                                f32::INFINITY,
                            )
                        });
                        let text_size = galley.size();
                        let y_offset = if self.settings.show_fps == ShowFps::Overlay
                            && self.settings.fps_overlay_position == FpsOverlayPosition::BottomLeft
                        {
                            32.0
                        } else {
                            8.0
                        };
                        let pos = egui::pos2(panel_avail.min.x + 8.0, panel_avail.max.y - y_offset);
                        let bg_rect = egui::Rect::from_min_size(
                            egui::pos2(pos.x - 4.0, pos.y - text_size.y - 2.0),
                            text_size + egui::vec2(8.0, 4.0),
                        );
                        ui.painter().rect_filled(
                            bg_rect,
                            egui::CornerRadius::ZERO,
                            egui::Color32::from_black_alpha(160),
                        );
                        ui.painter().text(
                            pos,
                            egui::Align2::LEFT_BOTTOM,
                            hud_text,
                            font_id,
                            egui::Color32::WHITE,
                        );
                    }
                }
                if self.settings.show_watch_hud && self.ram_watch.has_pinned() {
                    let lines: Vec<String> = self
                        .ram_watch
                        .entries
                        .iter()
                        .filter(|e| !e.is_sep && e.pinned)
                        .map(|e| {
                            if e.name.trim().is_empty() {
                                format!("{:04X}: {}", e.addr, e.format_value())
                            } else {
                                format!("{}: {}", e.name, e.format_value())
                            }
                        })
                        .collect();
                    if !lines.is_empty() {
                        let hud_text = lines.join("\n");
                        let font_id = egui::FontId::new(
                            12.0 * self.ui_font_size / BASE_UI_FONT_SIZE,
                            egui::FontFamily::Name("early_gameboy".into()),
                        );
                        let galley = ui.fonts_mut(|fonts| {
                            fonts.layout(
                                hud_text.clone(),
                                font_id.clone(),
                                egui::Color32::WHITE,
                                f32::INFINITY,
                            )
                        });
                        let text_size = galley.size();
                        let y_offset = if self.settings.show_fps == ShowFps::Overlay
                            && self.settings.fps_overlay_position == FpsOverlayPosition::TopRight
                        {
                            32.0
                        } else {
                            8.0
                        };
                        let pos = egui::pos2(panel_avail.max.x - 8.0, panel_avail.min.y + y_offset);
                        let bg_rect = egui::Rect::from_min_size(
                            egui::pos2(pos.x - text_size.x - 4.0, pos.y - 2.0),
                            text_size + egui::vec2(8.0, 4.0),
                        );
                        ui.painter().rect_filled(
                            bg_rect,
                            egui::CornerRadius::ZERO,
                            egui::Color32::from_black_alpha(160),
                        );
                        ui.painter().text(
                            pos,
                            egui::Align2::RIGHT_TOP,
                            hud_text,
                            font_id,
                            egui::Color32::WHITE,
                        );
                    }
                }
                if let Some(mv) = &self.movie {
                    if let Some(sub) = mv.subtitle_at(self.movie_frame) {
                        let font_id = egui::FontId::new(
                            13.0 * self.ui_font_size / BASE_UI_FONT_SIZE,
                            egui::FontFamily::Name("early_gameboy".into()),
                        );
                        let galley = ui.fonts_mut(|fonts| {
                            fonts.layout(
                                sub.to_owned(),
                                font_id.clone(),
                                egui::Color32::YELLOW,
                                panel_avail.width() - 32.0,
                            )
                        });
                        let text_size = galley.size();
                        let pos = egui::pos2(panel_avail.center().x, panel_avail.max.y - 12.0);
                        let bg_rect = egui::Rect::from_min_size(
                            egui::pos2(
                                pos.x - text_size.x * 0.5 - 6.0,
                                pos.y - text_size.y - 3.0,
                            ),
                            text_size + egui::vec2(12.0, 6.0),
                        );
                        ui.painter().rect_filled(
                            bg_rect,
                            egui::CornerRadius::ZERO,
                            egui::Color32::from_black_alpha(180),
                        );
                        ui.painter().text(
                            pos,
                            egui::Align2::CENTER_BOTTOM,
                            sub,
                            font_id,
                            egui::Color32::YELLOW,
                        );
                    }
                }
                if self.tas_script.running && !self.tas_script.last_draws.is_empty() {
                    if let Some(rect) = self.emu_image_rect {
                        let sx = rect.width() / self.disp_w.max(1) as f32;
                        let sy = rect.height() / self.disp_h.max(1) as f32;
                        let font_id = egui::FontId::new(
                            12.0 * self.ui_font_size / BASE_UI_FONT_SIZE,
                            egui::FontFamily::Name("early_gameboy".into()),
                        );
                        for draw in &self.tas_script.last_draws {
                            match draw {
                                accugb::script::GuiDraw::Text { x, y, text } => {
                                    let pos = egui::pos2(rect.min.x + *x * sx, rect.min.y + *y * sy);
                                    ui.painter().text(
                                        pos,
                                        egui::Align2::LEFT_TOP,
                                        text,
                                        font_id.clone(),
                                        egui::Color32::LIGHT_GREEN,
                                    );
                                }
                                accugb::script::GuiDraw::Rect { x, y, w, h } => {
                                    let r = egui::Rect::from_min_size(
                                        egui::pos2(rect.min.x + *x * sx, rect.min.y + *y * sy),
                                        egui::vec2(*w * sx, *h * sy),
                                    );
                                    ui.painter().rect_stroke(
                                        r,
                                        egui::CornerRadius::ZERO,
                                        egui::Stroke::new(1.5, egui::Color32::LIGHT_GREEN),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                accugb::script::GuiDraw::Line { x1, y1, x2, y2 } => {
                                    let p1 = egui::pos2(rect.min.x + *x1 * sx, rect.min.y + *y1 * sy);
                                    let p2 = egui::pos2(rect.min.x + *x2 * sx, rect.min.y + *y2 * sy);
                                    ui.painter().line_segment(
                                        [p1, p2],
                                        egui::Stroke::new(1.5, egui::Color32::LIGHT_GREEN),
                                    );
                                }
                                accugb::script::GuiDraw::Pixel { x, y } => {
                                    let r = egui::Rect::from_min_size(
                                        egui::pos2(rect.min.x + *x * sx, rect.min.y + *y * sy),
                                        egui::vec2(sx.max(1.0), sy.max(1.0)),
                                    );
                                    ui.painter().rect_filled(
                                        r,
                                        egui::CornerRadius::ZERO,
                                        egui::Color32::LIGHT_GREEN,
                                    );
                                }
                            }
                        }
                    }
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
            self.show_ram_search_window,
            self.show_ram_watch_window,
            self.show_script_window,
            self.show_gbs_window,
            self.show_ra_window,
            self.show_ra_list_window,
        ]
        .iter()
        .filter(|&&open| open)
        .count();
        let cascade_offset =
            egui::vec2(28.0, 28.0) * open_windows.saturating_sub(1) as f32;

        let update_snapshot = self
            .update_check_state
            .lock()
            .map(|s| s.clone())
            .unwrap_or(UpdateCheckState::Idle);
        if self.update_check_auto_popup {
            match &update_snapshot {
                UpdateCheckState::Available { .. } => {
                    self.show_updates_window = true;
                    self.center_updates_window = true;
                    self.update_check_auto_popup = false;
                }
                UpdateCheckState::UpToDate | UpdateCheckState::Error(_) => {
                    self.update_check_auto_popup = false;
                }
                _ => {}
            }
        }
        let mut recheck_updates = false;
        let mut open_update_url: Option<String> = None;
        let update_state_tag: u8 = match &update_snapshot {
            UpdateCheckState::Idle => 0,
            UpdateCheckState::Checking => 1,
            UpdateCheckState::UpToDate => 2,
            UpdateCheckState::Available { .. } => 3,
            UpdateCheckState::Error(_) => 4,
        };
        let updates_vp = egui::ViewportId::from_hash_of("show_updates_window");
        let updates_tag_id = egui::Id::new("updates_window_state_tag");
        let prev_tag: Option<u8> = ctx.data(|d| d.get_temp(updates_tag_id));
        if prev_tag != Some(update_state_tag) {
            ctx.data_mut(|d| {
                d.insert_temp(updates_tag_id, update_state_tag);
                d.remove::<egui::Vec2>(egui::Id::new("detached_window_size").with(updates_vp));
            });
        }
        let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
        detached_window(
            &ctx,
            "show_updates_window", "Check for Updates",
            &mut self.show_updates_window,
            &mut self.center_updates_window,
            cascade_offset,
            |ui| {
                ui.set_min_size(egui::vec2(360.0 * scale, 0.0));
                ui.vertical_centered(|ui| {
                    match &update_snapshot {
                        UpdateCheckState::Idle => {
                            ui.label(format!("Current version: v{}", env!("CARGO_PKG_VERSION")));
                            if ui.button("Check Now").clicked() {
                                recheck_updates = true;
                            }
                        }
                        UpdateCheckState::Checking => {
                            ui.label("Checking for updates...");
                        }
                        UpdateCheckState::UpToDate => {
                            ui.label(format!(
                                "You are on the latest version (v{}).",
                                env!("CARGO_PKG_VERSION")
                            ));
                            if ui.button("Check Again").clicked() {
                                recheck_updates = true;
                            }
                        }
                        UpdateCheckState::Available { version, date, url } => {
                            ui.label(format!("Update available: {}", version));
                            if !date.is_empty() {
                                ui.label(format!("Released: {}", date));
                            }
                            ui.label(format!("Current: v{}", env!("CARGO_PKG_VERSION")));
                            ui.horizontal(|ui| {
                                if ui.button("Download").clicked() {
                                    open_update_url = Some(url.clone());
                                }
                                if ui.button("Check Again").clicked() {
                                    recheck_updates = true;
                                }
                            });
                        }
                        UpdateCheckState::Error(err) => {
                            ui.label("Update check failed.");
                            ui.label(err.as_str());
                            if ui.button("Retry").clicked() {
                                recheck_updates = true;
                            }
                        }
                    }
                });
            },
        );
        if recheck_updates {
            spawn_update_check(Arc::clone(&self.update_check_state));
        }
        if let Some(url) = open_update_url {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }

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

        detached_window(
            &ctx,
            "show_about_window", "About",
            &mut self.show_about_window,
            &mut self.center_about_window,
            cascade_offset,
            |ui| {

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
        let mut profile_create = false;
        let mut profile_save = false;
        let mut profile_remove = false;
        detached_window(
            &ctx,
            "show_general_window", "General",
            &mut self.show_general_window,
            &mut self.center_general_window,
            cascade_offset,
            |ui| {

            let scale = effective_ui_scale(ui, self.ui_font_size / BASE_UI_FONT_SIZE);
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
            settings_row(ui, "Run-Ahead:", scale, |ui| {
                let options = [(0u32, "Off"), (1, "1 Frame"), (2, "2 Frames")];
                egui::ComboBox::from_id_salt("run_ahead_frames")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(
                        options
                            .iter()
                            .find(|(v, _)| *v == self.settings.run_ahead_frames)
                            .map_or("Off", |(_, l)| l),
                    )
                    .show_ui(ui, |ui| {
                        for (val, label) in options {
                            if ui
                                .selectable_value(&mut self.settings.run_ahead_frames, val, label)
                                .clicked()
                            {
                                save_settings(&self.settings);
                            }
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
            settings_row(ui, "Per-Game Profile:", scale, |ui| {
                let has_rom = self.emu.is_some();
                let field_w = SETTINGS_FIELD_WIDTH * scale;
                if self.active_game_profile.is_some() {
                    let gap = ui.spacing().item_spacing.x;
                    let half_w = ((field_w - gap) * 0.5).max(1.0);
                    if ui
                        .add(egui::Button::new("Remove").min_size(egui::vec2(half_w, 0.0)))
                        .clicked()
                    {
                        profile_remove = true;
                    }
                    if ui
                        .add(egui::Button::new("Save").min_size(egui::vec2(half_w, 0.0)))
                        .clicked()
                    {
                        profile_save = true;
                    }
                } else if ui
                    .add_enabled(
                        has_rom,
                        egui::Button::new("Create").min_size(egui::vec2(field_w, 0.0)),
                    )
                    .clicked()
                {
                    profile_create = true;
                }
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
        if profile_create {
            if let Some(crc) = self
                .emu
                .as_ref()
                .map(|emu| accugb::movie::crc32(emu.bus.debug_rom()))
            {
                if self.global_settings_backup.is_none() {
                    self.global_settings_backup = Some(self.settings.clone());
                }
                save_game_profile(crc, &self.settings);
                self.active_game_profile = Some(crc);
            }
        }
        if profile_save {
            if let Some(crc) = self.active_game_profile {
                save_game_profile(crc, &self.settings);
            }
        }
        if profile_remove {
            if let Some(crc) = self.active_game_profile.take() {
                remove_game_profile(crc);
            }
            if let Some(global) = self.global_settings_backup.take() {
                self.settings = global;
                self.sync_input_bindings();
                if let Some(emu) = &mut self.emu {
                    emu.bus.set_allow_opposites(self.settings.allow_opposites);
                    emu.bus.set_watchpoints(self.settings.watchpoints.clone());
                    emu.bus.set_apu_highpass_mode(self.settings.hp_filter);
                    emu.bus.set_apu_interference_volume(
                        self.settings.interference_volume as f32 / 100.0,
                    );
                }
                self.video_dirty = true;
            }
        }
        if boot_changed {
            self.reload_current_rom();
            if self.emu.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                    self.window_title.clone(),
                ));
            }
        }
        detached_window(
            &ctx,
            "show_directories_window", "Directories",
            &mut self.show_directories_window,
            &mut self.center_directories_window,
            cascade_offset,
            |ui| {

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
        let mut input_bound: Option<&'static str> = None;
        let mut input_cancel = false;
        let prev_allow_opposites = self.settings.allow_opposites;
        let prev_mouse_tilt = self.settings.mouse_tilt;
        detached_window(
            &ctx,
            "show_input_window", "Input",
            &mut self.show_input_window,
            &mut self.center_input_window,
            cascade_offset,
            |ui| {

            if self.input_listening.is_some() {
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    input_cancel = true;
                } else {
                    ui.input(|i| {
                        for def in bindable_keys().iter() {
                            if i.key_pressed(def.key) {
                                input_bound = Some(def.id.as_str());
                            }
                        }
                    });
                }
            }
            let scale = effective_ui_scale(ui, self.ui_font_size / BASE_UI_FONT_SIZE);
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
        if input_cancel {
            self.input_listening = None;
        } else if let Some(id) = input_bound {
            if let Some((player, action)) = self.input_listening {
                self.settings.input[player][action] = id.to_owned();
                self.sync_input_bindings();
                save_settings(&self.settings);
                self.input_listening = None;
            }
        }
        let mut hotkeys_reset = false;
        let mut hotkeys_clear = false;
        let mut hotkey_bound: Option<HotkeyStep> = None;
        let mut hotkey_cancel = false;
        detached_window(
            &ctx,
            "show_hotkeys_window", "Hotkeys",
            &mut self.show_hotkeys_window,
            &mut self.center_hotkeys_window,
            cascade_offset,
            |ui| {

            if self.hotkey_listening.is_some() {
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    hotkey_cancel = true;
                } else {
                    ui.input(|i| {
                        for def in bindable_keys().iter() {
                            if i.key_pressed(def.key) {
                                hotkey_bound = Some(HotkeyStep {
                                    ctrl: i.modifiers.ctrl,
                                    alt: i.modifiers.alt,
                                    shift: i.modifiers.shift,
                                    key: def.id.clone(),
                                });
                            }
                        }
                    });
                }
            }
            let scale = effective_ui_scale(ui, self.ui_font_size / BASE_UI_FONT_SIZE);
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
        if hotkey_cancel {
            self.hotkey_listening = None;
        } else if let Some(step) = hotkey_bound {
            if let Some(action) = self.hotkey_listening {
                if action < self.settings.hotkeys.len() {
                    self.settings.hotkeys[action] = vec![step];
                }
                save_settings(&self.settings);
                self.hotkey_listening = None;
            }
        }
        let prev_audio_enabled = self.settings.audio_enabled;
        let prev_hp_filter = self.settings.hp_filter;
        let prev_volume = self.settings.volume;
        let prev_interference_volume = self.settings.interference_volume;
        let prev_audio_depth = self.settings.audio_depth;
        let prev_sample_rate = self.settings.sample_rate;
        detached_window(
            &ctx,
            "show_audio_window", "Audio",
            &mut self.show_audio_window,
            &mut self.center_audio_window,
            cascade_offset,
            |ui| {

            let scale = effective_ui_scale(ui, self.ui_font_size / BASE_UI_FONT_SIZE);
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
            if let Some(player) = &mut self.gbs_player {
                player.set_highpass_mode(self.settings.hp_filter);
                player.set_interference_volume(self.settings.interference_volume as f32 / 100.0);
                if sample_rate_changed {
                    if let Some((_, _, rate)) = &self.audio {
                        player.set_sample_rate(*rate);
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
        let prev_lcd_grid = self.settings.lcd_grid;
        let prev_shader_preset = self.settings.shader_preset;
        let prev_pixel_aspect = self.settings.pixel_aspect;
        let prev_gbc_lcd_colors = self.settings.gbc_lcd_colors;
        let prev_borders = self.settings.borders;
        let prev_gb_colors = self.settings.gb_colors;
        detached_window(
            &ctx,
            "show_video_window", "Video",
            &mut self.show_video_window,
            &mut self.center_video_window,
            cascade_offset,
            |ui| {

            let scale = effective_ui_scale(ui, self.ui_font_size / BASE_UI_FONT_SIZE);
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
                    (accugb::video::FrameBlend::DmgPanel, "DMG Panel (heavy ghost)"),
                    (accugb::video::FrameBlend::Ghosting, "Ghosting (directional smear)"),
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
            settings_row(ui, "LCD Grid:", scale, |ui| {
                let options = [
                    (accugb::video::LcdGrid::Off, "Off"),
                    (accugb::video::LcdGrid::Subtle, "Subtle"),
                    (accugb::video::LcdGrid::Strong, "Strong"),
                    (accugb::video::LcdGrid::DmgMatrix, "DMG Matrix"),
                ];
                egui::ComboBox::from_id_salt("lcd_grid")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(
                        options
                            .iter()
                            .find(|(value, _)| *value == self.settings.lcd_grid)
                            .map_or("Off", |(_, label)| label),
                    )
                    .show_ui(ui, |ui| {
                        for (value, label) in options {
                            ui.selectable_value(&mut self.settings.lcd_grid, value, label);
                        }
                    });
            });
            settings_row(ui, "Shader Preset:", scale, |ui| {
                let options = [
                    (accugb::video::ShaderPreset::Off, "Off"),
                    (accugb::video::ShaderPreset::DotMatrixGlow, "Dot-Matrix Glow"),
                    (accugb::video::ShaderPreset::GbcSubpixel, "GBC Subpixel Bleed"),
                    (accugb::video::ShaderPreset::CrtScanlines, "CRT Scanlines"),
                ];
                egui::ComboBox::from_id_salt("shader_preset")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(
                        options
                            .iter()
                            .find(|(value, _)| *value == self.settings.shader_preset)
                            .map_or("Off", |(_, label)| label),
                    )
                    .show_ui(ui, |ui| {
                        for (value, label) in options {
                            ui.selectable_value(&mut self.settings.shader_preset, value, label);
                        }
                    });
            });
            settings_row(ui, "Sharpen:", scale, |ui| {
                let mut pct = self.settings.sharpen_percent as f32;
                if ui
                    .add(egui::Slider::new(&mut pct, 0.0..=200.0).text("%"))
                    .changed()
                {
                    self.settings.sharpen_percent = pct.round() as u32;
                    save_settings(&self.settings);
                }
            });
            settings_row(ui, "Integer Scale:", scale, |ui| {
                egui::ComboBox::from_id_salt("integer_scale")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(match self.settings.integer_scale {
                        accugb::video::IntegerScale::Auto => "Auto",
                        accugb::video::IntegerScale::Off => "Off",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.settings.integer_scale,
                            accugb::video::IntegerScale::Auto,
                            "Auto",
                        );
                        ui.selectable_value(
                            &mut self.settings.integer_scale,
                            accugb::video::IntegerScale::Off,
                            "Off",
                        );
                    });
            });
            settings_row(ui, "Bezel:", scale, |ui| {
                let options = [
                    (accugb::video::Bezel::Off, "Off"),
                    (accugb::video::Bezel::Minimal, "Minimal"),
                    (accugb::video::Bezel::Full, "Full"),
                ];
                egui::ComboBox::from_id_salt("bezel")
                    .width(SETTINGS_FIELD_WIDTH * scale)
                    .selected_text(
                        options
                            .iter()
                            .find(|(value, _)| *value == self.settings.bezel)
                            .map_or("Off", |(_, label)| label),
                    )
                    .show_ui(ui, |ui| {
                        for (value, label) in options {
                            ui.selectable_value(&mut self.settings.bezel, value, label);
                        }
                    });
            });
        });
        if self.settings.enable_intro != prev_enable_intro
            || self.settings.fullscreen != prev_fullscreen
            || self.settings.disable_sgb_colors != prev_disable_sgb_colors
            || self.settings.sgb_border != prev_sgb_border
            || self.settings.frame_blend != prev_frame_blend
            || self.settings.lcd_grid != prev_lcd_grid
            || self.settings.shader_preset != prev_shader_preset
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
        detached_window(
            &ctx,
            "show_cheats_window", "Cheats",
            &mut self.show_cheats_window,
            &mut self.center_cheats_window,
            cascade_offset,
            |ui| {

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
        let mut tas_edit_cells: Vec<(u64, u8)> = Vec::new();
        let mut tas_rewind = false;
        let mut tas_start = false;
        let mut tas_stop = false;
        let mut tas_save = false;
        let mut tas_save_as = false;
        let mut tas_open = false;
        let mut tas_reset = false;
        let mut tas_power_cycle = false;
        let mut tas_export_frames = false;
        let mut tas_export_avi = false;
        let mut tas_export_mp4 = false;
        let mut tas_chapter: String = String::new();
        let mut tas_subtitle: Option<(u64, u64, String)> = None;
        let mut tas_create_branch: Option<String> = None;
        let mut tas_switch_branch: Option<usize> = None;
        let mut tas_delete_branch: Option<usize> = None;
        if self.show_tas_window {
            let tas_vp = egui::ViewportId::from_hash_of("show_tas_window");
            let tas_state_id = egui::Id::new("tas_window_layout_key");
            let tas_key = (self.movie.is_some(), self.tas_tab);
            let prev_tas_key: Option<(bool, u8)> = ctx.data(|d| d.get_temp(tas_state_id));
            if prev_tas_key != Some(tas_key) {
                ctx.data_mut(|d| {
                    d.insert_temp(tas_state_id, tas_key);
                    d.remove::<egui::Vec2>(egui::Id::new("detached_window_size").with(tas_vp));
                });
            }
            detached_window(
                &ctx,
                "show_tas_window", "TAS Movie",
                &mut self.show_tas_window,
                &mut self.center_tas_window,
                cascade_offset,
                |ui| {

                let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
                let min_w = if self.movie.is_some() {
                    680.0 * scale
                } else {
                    420.0 * scale
                };
                ui.set_min_size(egui::vec2(min_w, 0.0));
                let row_gap = ui.spacing().item_spacing.x;
                let has_emu = self.emu.is_some();
                ui.horizontal(|ui| {
                    let count = if self.movie.is_some() { 5.0 } else { 2.0 };
                    let bw = ((ui.available_width() - row_gap * (count - 1.0)) / count).max(60.0);
                    ui.add_enabled_ui(has_emu, |ui| {
                        if ui.add(egui::Button::new("Record").min_size(egui::vec2(bw, 0.0))).clicked() {
                            tas_start = true;
                        }
                        if ui.add(egui::Button::new("Open...").min_size(egui::vec2(bw, 0.0))).clicked() {
                            tas_open = true;
                        }
                    });
                    if self.movie.is_some() {
                        if ui.add(egui::Button::new("Save").min_size(egui::vec2(bw, 0.0))).clicked() {
                            tas_save = true;
                        }
                        if ui.add(egui::Button::new("Save As...").min_size(egui::vec2(bw, 0.0))).clicked() {
                            tas_save_as = true;
                        }
                        if ui.add(egui::Button::new("Stop").min_size(egui::vec2(bw, 0.0))).clicked() {
                            tas_stop = true;
                        }
                    }
                });
                if let Some(mv) = &self.movie {
                    let total = mv.total_frames();
                    let cur = if self.movie_read_only {
                        mv.input_at_frame(self.movie_frame)
                    } else {
                        None
                    };
                    let byte = cur.unwrap_or_else(|| {
                        self.emu
                            .as_ref()
                            .map(|e| e.bus.frame_input_byte())
                            .unwrap_or(0)
                    });
                    let glyphs = ["R", "L", "U", "D", "A", "B", "S", "T"];
                    let mut disp = String::new();
                    for (i, g) in glyphs.iter().enumerate() {
                        disp.push(if byte & (1 << i) != 0 { g.chars().next().unwrap_or('.') } else { '.' });
                        disp.push(' ');
                    }
                    ui.label(format!(
                        "F:{}/{}  RR:{}  Lag:{}  H:{}  |  {}",
                        self.movie_frame,
                        total,
                        mv.rerecords,
                        mv.lag_count(),
                        mv.hashes.len(),
                        disp.trim_end()
                    ));
                    ui.horizontal(|ui| {
                        let bw = ((ui.available_width() - row_gap * 2.0) / 3.0).max(80.0);
                        let ro = self.movie_read_only;
                        if ui.add_sized([bw, 0.0], egui::Button::selectable(!ro, "Live (record)")).clicked() {
                            self.movie_read_only = false;
                        }
                        if ui.add_sized([bw, 0.0], egui::Button::selectable(ro, "Read-only")).clicked() {
                            self.movie_read_only = true;
                        }
                        if ui.add(egui::Button::new("Rewind").min_size(egui::vec2(bw, 0.0))).clicked() {
                            tas_rewind = true;
                        }
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        let tw = ((ui.available_width() - row_gap * 3.0) / 4.0).max(60.0);
                        for (idx, label) in [
                            (0u8, "Movie"),
                            (1, "Input"),
                            (2, "Branches"),
                            (3, "Editor"),
                        ] {
                            let selected = self.tas_tab == idx;
                            if ui.add_sized([tw, 0.0], egui::Button::selectable(selected, label)).clicked() {
                                self.tas_tab = idx;
                            }
                        }
                    });
                    ui.separator();
                    match self.tas_tab {
                        0 => {
                            ui.horizontal(|ui| {
                                ui.label("Author:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.movie_author_text)
                                        .desired_width(f32::INFINITY),
                                );
                            });
                            ui.horizontal(|ui| {
                                let bw = ((ui.available_width() - row_gap) / 2.0).max(100.0);
                                if ui.add(egui::Button::new("Reset (event)").min_size(egui::vec2(bw, 0.0))).clicked() {
                                    tas_reset = true;
                                }
                                if ui.add(egui::Button::new("Power Cycle (event)").min_size(egui::vec2(bw, 0.0))).clicked() {
                                    tas_power_cycle = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("Chapter:");
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button("Add").clicked() {
                                        tas_chapter = self.movie_chapter_text.clone();
                                        self.movie_chapter_text.clear();
                                    }
                                    ui.add_sized(
                                        [ui.available_width(), ui.spacing().interact_size.y],
                                        egui::TextEdit::singleline(&mut self.movie_chapter_text),
                                    );
                                });
                            });
                            ui.horizontal(|ui| {
                                ui.label("Sub:");
                                let num_w = 88.0 * scale;
                                ui.add_sized(
                                    [num_w, ui.spacing().interact_size.y],
                                    egui::TextEdit::singleline(&mut self.movie_sub_start_text)
                                        .hint_text("Start"),
                                );
                                ui.add_sized(
                                    [num_w, ui.spacing().interact_size.y],
                                    egui::TextEdit::singleline(&mut self.movie_sub_end_text)
                                        .hint_text("End"),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button("Add").clicked()
                                        && !self.movie_sub_text.trim().is_empty()
                                    {
                                        let s = self
                                            .movie_sub_start_text
                                            .trim()
                                            .parse::<u64>()
                                            .unwrap_or(self.movie_frame);
                                        let e = self
                                            .movie_sub_end_text
                                            .trim()
                                            .parse::<u64>()
                                            .unwrap_or(s + 120);
                                        tas_subtitle =
                                            Some((s, e, self.movie_sub_text.trim().to_owned()));
                                        self.movie_sub_text.clear();
                                    }
                                    ui.add_sized(
                                        [ui.available_width(), ui.spacing().interact_size.y],
                                        egui::TextEdit::singleline(&mut self.movie_sub_text)
                                            .hint_text("Subtitle text"),
                                    );
                                });
                            });
                            ui.horizontal(|ui| {
                                let count = if self.avi_export_state.is_some() { 4.0 } else { 3.0 };
                                let bw = ((ui.available_width() - row_gap * (count - 1.0)) / count).max(80.0);
                                if ui.add(egui::Button::new("Export PNG").min_size(egui::vec2(bw, 0.0))).clicked() {
                                    tas_export_frames = true;
                                }
                                if ui.add(egui::Button::new("Export AVI").min_size(egui::vec2(bw, 0.0))).clicked() {
                                    tas_export_avi = true;
                                }
                                if ui.add(egui::Button::new("Export MP4").min_size(egui::vec2(bw, 0.0))).clicked() {
                                    tas_export_mp4 = true;
                                }
                                if let Some(state) = &self.avi_export_state {
                                    if ui.add(egui::Button::new("Cancel").min_size(egui::vec2(bw, 0.0))).clicked() {
                                        if let Ok(p) = state.lock() {
                                            p.cancel.store(true, Ordering::Relaxed);
                                        }
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                let mut skip = self.settings.skip_lag_frames;
                                if ui.checkbox(&mut skip, "Skip lag frames").changed() {
                                    self.settings.skip_lag_frames = skip;
                                    save_settings(&self.settings);
                                }
                                let mut hud = self.settings.show_tas_hud;
                                if ui.checkbox(&mut hud, "On-Screen HUD").changed() {
                                    self.settings.show_tas_hud = hud;
                                    save_settings(&self.settings);
                                }
                            });
                            if let Some(p) = &self.movie_path {
                                ui.label(format!("File: {}", p.display()));
                            }
                        }
                        1 => {
                            let names = ["R", "L", "U", "D", "A", "B", "Sel", "Start"];
                            ui.label("Autofire (before recording):");
                            ui.horizontal(|ui| {
                                for (i, n) in names.iter().enumerate() {
                                    let mut on = self.settings.autofire_bits & (1 << i) != 0;
                                    if ui.checkbox(&mut on, *n).changed() {
                                        if on {
                                            self.settings.autofire_bits |= 1 << i;
                                        } else {
                                            self.settings.autofire_bits &= !(1 << i);
                                        }
                                        save_settings(&self.settings);
                                    }
                                }
                            });
                            let mut period = self.settings.autofire_period as f32;
                            if ui
                                .add(egui::Slider::new(&mut period, 1.0..=20.0).text("period"))
                                .changed()
                            {
                                self.settings.autofire_period = period.round() as u32;
                                save_settings(&self.settings);
                            }
                            ui.label("Auto-hold:");
                            ui.horizontal(|ui| {
                                for (i, n) in names.iter().enumerate() {
                                    let mut on = self.settings.autohold_bits & (1 << i) != 0;
                                    if ui.checkbox(&mut on, *n).changed() {
                                        if on {
                                            self.settings.autohold_bits |= 1 << i;
                                        } else {
                                            self.settings.autohold_bits &= !(1 << i);
                                        }
                                        save_settings(&self.settings);
                                    }
                                }
                            });
                            ui.separator();
                            ui.label("Macros:");
                            ui.horizontal(|ui| {
                                let name_w = 140.0 * scale;
                                ui.add_sized(
                                    [name_w, ui.spacing().interact_size.y],
                                    egui::TextEdit::singleline(&mut self.macro_name_text)
                                        .hint_text("Name"),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button("Add").clicked() {
                                        let seq = parse_macro_sequence(&self.macro_seq_text);
                                        if !seq.is_empty() {
                                            let name = if self.macro_name_text.trim().is_empty() {
                                                format!("Macro {}", self.tas_macros.len() + 1)
                                            } else {
                                                self.macro_name_text.trim().to_owned()
                                            };
                                            self.tas_macros.push(TasMacro {
                                                name,
                                                sequence: seq,
                                            });
                                            save_tas_macros(&self.tas_macros);
                                            self.macro_name_text.clear();
                                            self.macro_seq_text.clear();
                                        }
                                    }
                                    ui.add_sized(
                                        [ui.available_width(), ui.spacing().interact_size.y],
                                        egui::TextEdit::singleline(&mut self.macro_seq_text)
                                            .hint_text("A, R+A, ., B"),
                                    );
                                });
                            });
                            let mut remove_macro: Option<usize> = None;
                            egui::ScrollArea::vertical()
                                .id_salt("tas_macros_scroll")
                                .max_height(120.0 * scale)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    for (idx, m) in self.tas_macros.iter().enumerate() {
                                        ui.horizontal(|ui| {
                                            ui.label(format!("{} ({}f)", m.name, m.sequence.len()));
                                            if ui.button("Play").clicked() {
                                                self.macro_playing = Some((idx, 0));
                                            }
                                            if ui.button("X").clicked() {
                                                remove_macro = Some(idx);
                                            }
                                        });
                                    }
                                });
                            if let Some(idx) = remove_macro {
                                self.tas_macros.remove(idx);
                                save_tas_macros(&self.tas_macros);
                                self.macro_playing = None;
                            }
                        }
                        2 => {
                            ui.horizontal(|ui| {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button("New Branch").clicked() {
                                        let name = if self.branch_name_text.trim().is_empty() {
                                            format!("Branch {}", self.next_branch_id)
                                        } else {
                                            self.branch_name_text.trim().to_owned()
                                        };
                                        tas_create_branch = Some(name);
                                        self.branch_name_text.clear();
                                    }
                                    ui.add_sized(
                                        [ui.available_width(), ui.spacing().interact_size.y],
                                        egui::TextEdit::singleline(&mut self.branch_name_text)
                                            .hint_text("Branch name"),
                                    );
                                });
                            });
                            egui::ScrollArea::vertical()
                                .id_salt("tas_branches_scroll")
                                .max_height(200.0 * scale)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    if self.tas_branches.is_empty() {
                                        ui.label("No branches yet.");
                                    } else {
                                        let branches = &self.tas_branches;
                                        let active = self.active_branch;
                                        for b in branches {
                                            let mut depth = 0usize;
                                            let mut cur = b.parent;
                                            while let Some(pid) = cur {
                                                depth += 1;
                                                if depth > 8 {
                                                    break;
                                                }
                                                cur = branches
                                                    .iter()
                                                    .find(|x| x.id == pid)
                                                    .and_then(|x| x.parent);
                                            }
                                            ui.horizontal(|ui| {
                                                ui.add_space(depth as f32 * 14.0 * scale);
                                                let lbl = format!(
                                                    "{} (F{} RR:{})",
                                                    b.name, b.frame, b.rerecords
                                                );
                                                if ui
                                                    .selectable_label(active == Some(b.id), lbl)
                                                    .clicked()
                                                {
                                                    tas_switch_branch = Some(b.id);
                                                }
                                                if ui.button("X").clicked() {
                                                    tas_delete_branch = Some(b.id);
                                                }
                                            });
                                        }
                                    }
                                });
                        }
                        _ => {
                            ui.horizontal(|ui| {
                                if ui.button("Prev Chapter").clicked() {
                                    if let Some(f) = mv
                                        .chapters()
                                        .iter()
                                        .map(|(fr, _)| *fr)
                                        .filter(|fr| *fr < self.movie_frame)
                                        .max()
                                    {
                                        self.movie_frame = f;
                                        self.movie_alert =
                                            Some(format!("Jumped to chapter at frame {}.", f));
                                    }
                                }
                                if ui.button("Next Chapter").clicked() {
                                    if let Some(f) = mv.frame_of_next_chapter(self.movie_frame) {
                                        self.movie_frame = f;
                                        self.movie_alert =
                                            Some(format!("Jumped to chapter at frame {}.", f));
                                    }
                                }
                                let mut scrub = self.movie_frame as f32;
                                if ui
                                    .add(
                                        egui::Slider::new(&mut scrub, 0.0..=(total as f32))
                                            .text("scrub"),
                                    )
                                    .changed()
                                {
                                    self.movie_frame = scrub.round() as u64;
                                }
                            });
                            egui::ScrollArea::both()
                                .id_salt("tas_editor")
                                .max_width(640.0 * scale)
                                .max_height(220.0 * scale)
                                .show(ui, |ui| {
                                    ui.set_min_width(600.0 * scale);
                                    let cell_w = 14.0 * scale;
                                    let cell_h = 14.0 * scale;
                                    let frames_per_row = 40usize;
                                    let total = mv.total_frames() as usize;
                                    let rows = (total + frames_per_row - 1) / frames_per_row;
                                    let painting = ui.input(|i| i.pointer.primary_down());
                                    let btn_names =
                                        ["R", "L", "U", "D", "A", "B", "Sel", "Sta"];
                                    for bit in 0..8usize {
                                        ui.horizontal(|ui| {
                                            ui.label(format!("{:>4} ", btn_names[bit]));
                                            for r in 0..rows.min(120) {
                                                for c in 0..frames_per_row {
                                                    let f = (r * frames_per_row + c) as u64;
                                                    let (rect, resp) = ui.allocate_exact_size(
                                                        egui::vec2(cell_w, cell_h),
                                                        egui::Sense::click_and_drag(),
                                                    );
                                                    let byte = mv.input_at_frame(f).unwrap_or(0);
                                                    let on = byte & (1 << bit) != 0;
                                                    if resp.clicked()
                                                        || (painting && resp.hovered())
                                                    {
                                                        tas_edit_cells.push((f, bit as u8));
                                                    }
                                                    let col = if on {
                                                        egui::Color32::from_rgb(50, 120, 60)
                                                    } else if mv.is_lag(f) {
                                                        egui::Color32::from_rgb(120, 70, 20)
                                                    } else {
                                                        egui::Color32::from_gray(55)
                                                    };
                                                    ui.painter().rect_filled(
                                                        rect,
                                                        egui::CornerRadius::same(1),
                                                        col,
                                                    );
                                                    if f == self.movie_frame {
                                                        ui.painter().rect_stroke(
                                                            rect,
                                                            egui::CornerRadius::same(1),
                                                            egui::Stroke::new(
                                                                1.0,
                                                                egui::Color32::WHITE,
                                                            ),
                                                            egui::StrokeKind::Inside,
                                                        );
                                                    }
                                                }
                                            }
                                        });
                                    }
                                    if rows > 120 {
                                        ui.label("... (editor shows first 4800 frames)");
                                    }
                                });
                        }
                    }
                } else {
                    ui.label("No movie loaded or recording.");
                }
                if let Some(alert) = &self.movie_alert {
                    ui.add_space(6.0);
                    ui.label(alert.clone());
                }
            });
        }
        if let Some(state) = self.avi_export_state.clone() {
            if let Ok(p) = state.lock() {
                self.movie_alert = Some(p.message.clone());
                if p.finished {
                    self.avi_export_state = None;
                }
            }
        }
        if tas_start {
            self.movie_start_record();
        }
        if tas_open {
            self.movie_open();
        }
        if tas_save {
            self.movie_save();
        }
        if tas_save_as {
            self.movie_save_as();
        }
        if tas_reset {
            self.movie_reset();
        }
        if tas_power_cycle {
            self.movie_power_cycle();
        }
        if !tas_chapter.is_empty() {
            if let Some(mv) = &mut self.movie {
                mv.push_chapter(tas_chapter);
            }
        }
        if let Some((start, end, text)) = tas_subtitle {
            if let Some(mv) = &mut self.movie {
                mv.push_subtitle(start, end, text);
                self.movie_alert = Some(format!("Added subtitle for frames {}-{}.", start, end));
            }
        }
        if let Some(name) = tas_create_branch {
            if let (Some(emu), Some(mv)) = (&self.emu, &self.movie) {
                let id = self.next_branch_id;
                self.next_branch_id += 1;
                let snapshot_bytes =
                    snapshot_bytes_with_ra(self.ra_client.as_ref(), &emu.bus, &emu.cpu);
                self.tas_branches.push(TasBranch {
                    id,
                    parent: self.active_branch,
                    name,
                    frame: self.movie_frame,
                    rerecords: mv.rerecords,
                    snapshot_bytes,
                    movie: mv.clone(),
                });
                self.active_branch = Some(id);
                if let Some(rp) = &self.rom_path {
                    save_tas_branches(
                        &branches_path(rp, &self.settings.savestates_directory),
                        &self.tas_branches,
                        self.active_branch,
                        self.next_branch_id,
                    );
                }
                self.movie_alert = Some(format!("Created branch #{} at frame {}.", id, self.movie_frame));
            }
        }
        if let Some(id) = tas_switch_branch {
            if self.ra_hardcore() {
                self.ra_blocked("Loading save states is disabled in hardcore mode.");
            } else if let Some(b) = self.tas_branches.iter().find(|b| b.id == id).cloned() {
                if let Some(emu) = &mut self.emu {
                    if restore_snapshot_with_ra(
                        self.ra_client.as_ref(),
                        &mut emu.bus,
                        &mut emu.cpu,
                        &b.snapshot_bytes,
                    ) {
                        self.movie = Some(b.movie);
                        self.movie_frame = b.frame;
                        self.active_branch = Some(id);
                        self.video_dirty = true;
                        self.movie_alert = Some(format!("Switched to branch '{}' at frame {}.", b.name, b.frame));
                    }
                }
            }
        }
        if let Some(id) = tas_delete_branch {
            self.tas_branches.retain(|b| b.id != id);
            if self.active_branch == Some(id) {
                self.active_branch = None;
            }
            if let Some(rp) = &self.rom_path {
                save_tas_branches(
                    &branches_path(rp, &self.settings.savestates_directory),
                    &self.tas_branches,
                    self.active_branch,
                    self.next_branch_id,
                );
            }
        }
        if tas_export_frames {
            self.movie_export_frames();
        }
        if tas_export_avi {
            self.movie_export_avi(false);
        }
        if tas_export_mp4 {
            self.movie_export_avi(true);
        }
        if tas_stop {
            self.movie_stop();
        }
        if tas_rewind {
            let ra_hardcore_now = self.ra_hardcore();
            if let Some(bytes) = self.rewind_states.pop_back() {
                if let Some(emu) = &mut self.emu {
                    if !ra_hardcore_now {
                        restore_snapshot_with_ra(
                            self.ra_client.as_ref(),
                            &mut emu.bus,
                            &mut emu.cpu,
                            &bytes,
                        );
                        self.paused = true;
                        self.video_dirty = true;
                        self.rewind_last_presented = self.presented_frames;
                    }
                }
            }
        }
        if !tas_edit_cells.is_empty() {
            if let Some(mv) = &mut self.movie {
                for (frame, bit) in tas_edit_cells {
                    if frame >= mv.total_frames() {
                        let pad = frame - mv.total_frames();
                        for _ in 0..pad {
                            mv.push_input(0);
                        }
                    }
                    let mut rem = frame;
                    for seg in mv.segments.iter_mut() {
                        if let accugb::movie::Segment::Inputs(v) = seg {
                            if rem < v.len() as u64 {
                                v[rem as usize] ^= 1 << bit;
                                break;
                            }
                            rem -= v.len() as u64;
                        }
                    }
                }
                if !self.movie_read_only {
                    self.movie_read_only = true;
                    self.movie_alert = Some(
                        "Movie edited in the editor; switched to read-only to protect the edit."
                            .to_string(),
                    );
                }
            }
        }
        let mut debug_add_watch = false;
        let mut debug_del_watch: Option<usize> = None;
        let mut debug_add_cond_bp = false;
        let mut debug_del_cond_bp: Option<usize> = None;
        let mut debug_select_addr: Option<u16> = None;
        let mut debug_rewind_held = false;
        let mut debug_disasm_goto: Option<u16> = None;
        let mut debug_disasm_setpc: Option<u16> = None;
        let mut debug_filter: Option<bool> = None;
        let mut sym_open = false;
        let mut sym_clear = false;
        detached_window(
            &ctx,
            "show_debug_window", "Memory Viewer",
            &mut self.show_debug_window,
            &mut self.center_debug_window,
            cascade_offset,
            |ui| {

            let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
            ui.set_min_size(egui::vec2(920.0 * scale, 0.0));
            if self.emu.is_none() {
                ui.label("No ROM loaded.");
                return;
            }
            if let Some(v) = self.symbols.resolve_input(&self.debug_addr_text) {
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
                    ui.label("Cond BP:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.cond_bp_addr_text)
                            .desired_width(60.0 * scale)
                            .hint_text("C100"),
                    );
                    let mode_label = match self.cond_bp_mode {
                        0 => "R",
                        1 => "W",
                        _ => "RW",
                    };
                    egui::ComboBox::from_id_salt("cond_bp_mode")
                        .selected_text(mode_label)
                        .width(42.0 * scale)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.cond_bp_mode, 0u8, "R");
                            ui.selectable_value(&mut self.cond_bp_mode, 1u8, "W");
                            ui.selectable_value(&mut self.cond_bp_mode, 2u8, "RW");
                        });
                    let op_label = ["==", "!=", "<", "<=", ">", ">="]
                        [(self.cond_bp_op as usize).min(5)];
                    egui::ComboBox::from_id_salt("cond_bp_op")
                        .selected_text(op_label)
                        .width(42.0 * scale)
                        .show_ui(ui, |ui| {
                            for (idx, sym) in ["==", "!=", "<", "<=", ">", ">="].iter().enumerate() {
                                ui.selectable_value(&mut self.cond_bp_op, idx as u8, *sym);
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.cond_bp_val_text)
                            .desired_width(40.0 * scale)
                            .hint_text("05"),
                    );
                    if ui.button("Add Cond BP").clicked() {
                        debug_add_cond_bp = true;
                    }
                });
                if !self.cond_watchpoints.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        let ops = ["==", "!=", "<", "<=", ">", ">="];
                        let modes = ["R", "W", "RW"];
                        for (idx, &(addr, op, val, mode)) in self.cond_watchpoints.iter().enumerate() {
                            ui.label(format!(
                                "{:04X} {} {} {:02X}",
                                addr,
                                modes[(mode as usize).min(2)],
                                ops[(op as usize).min(5)],
                                val
                            ));
                            if ui.button("X").clicked() {
                                debug_del_cond_bp = Some(idx);
                            }
                        }
                    });
                }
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
                    if ui.button("Load .sym").clicked() {
                        sym_open = true;
                    }
                    if !self.symbols.is_empty() {
                        if ui.button("Clear .sym").clicked() {
                            sym_clear = true;
                        }
                        ui.label(format!("({} syms)", self.symbols.len()));
                    }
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
                                if !self.symbols.is_empty() {
                                    let mut row_syms = Vec::new();
                                    for i in 0..16u32 {
                                        let pos = row_addr + i;
                                        if pos > 0xFFFF {
                                            break;
                                        }
                                        if let Some(name) = self.symbols.lookup(
                                            pos as u16,
                                            rom_bank,
                                            vram_bank,
                                            wram_bank,
                                            sram_bank,
                                        ) {
                                            row_syms.push(format!("{:04X}={}", pos, name));
                                        }
                                    }
                                    if !row_syms.is_empty() {
                                        ui.label(format!("; {}", row_syms.join(" ")));
                                    }
                                }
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
        if debug_add_cond_bp {
            if let (Some(addr), Ok(val)) = (
                self.symbols.resolve_input(&self.cond_bp_addr_text),
                u8::from_str_radix(
                    self.cond_bp_val_text.trim().trim_start_matches("0x"),
                    16,
                ),
            ) {
                let entry = (addr, self.cond_bp_op, val, self.cond_bp_mode);
                if !self.cond_watchpoints.contains(&entry) {
                    self.cond_watchpoints.push(entry);
                    if let Some(emu) = &mut self.emu {
                        emu.bus.set_cond_watchpoints(self.cond_watchpoints.clone());
                    }
                }
            }
        }
        if let Some(idx) = debug_del_cond_bp {
            if idx < self.cond_watchpoints.len() {
                self.cond_watchpoints.remove(idx);
                if let Some(emu) = &mut self.emu {
                    emu.bus.set_cond_watchpoints(self.cond_watchpoints.clone());
                }
            }
        }
        if let Some(changed) = debug_filter {
            self.filter_debug_search(changed);
        }
        if debug_rewind_held {
            let ra_hardcore_now = self.ra_hardcore();
            if let Some(bytes) = self.rewind_states.pop_back() {
                if let Some(emu) = &mut self.emu {
                    if !ra_hardcore_now {
                        restore_snapshot_with_ra(
                            self.ra_client.as_ref(),
                            &mut emu.bus,
                            &mut emu.cpu,
                            &bytes,
                        );
                        self.paused = true;
                        self.video_dirty = true;
                        self.rewind_last_presented = self.presented_frames;
                    }
                }
            }
        }

        detached_window(
            &ctx,
            "show_disasm_window", "Disassembler",
            &mut self.show_disasm_window,
            &mut self.center_disasm_window,
            cascade_offset,
            |ui| {

            let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
            ui.set_min_size(egui::vec2(680.0 * scale, 0.0));
            if self.emu.is_none() {
                ui.label("No ROM loaded.");
                return;
            }
            if let Some(v) = self.symbols.resolve_input(&self.disasm_addr_text) {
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
                if ui.button("Load .sym").clicked() {
                    sym_open = true;
                }
                if !self.symbols.is_empty() {
                    if ui.button("Clear .sym").clicked() {
                        sym_clear = true;
                    }
                    ui.label(format!("({} syms)", self.symbols.len()));
                }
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
                    let text = self
                        .symbols
                        .annotate_disasm(&text, rom_bank, vram_bank, wram_bank, sram_bank);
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
                    if let Some(label) = self.symbols.lookup(
                        *line_addr,
                        rom_bank,
                        vram_bank,
                        wram_bank,
                        sram_bank,
                    ) {
                        ui.label(format!("  {}:", label));
                    }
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
                    ui.horizontal(|ui| {
                        ui.label("Trace Filter:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.trace_filter_text)
                                .desired_width(180.0 * scale)
                                .hint_text("e.g. CALL, FF44, Init"),
                        );
                        if !self.trace_filter_text.is_empty() && ui.button("Clear").clicked() {
                            self.trace_filter_text.clear();
                        }
                    });
                    let filter_lower = self.trace_filter_text.trim().to_ascii_lowercase();
                    egui::ScrollArea::vertical()
                        .max_height(140.0 * scale)
                        .auto_shrink([false, true])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            for line in &self.trace_lines {
                                if filter_lower.is_empty()
                                    || line.to_ascii_lowercase().contains(&filter_lower)
                                {
                                    ui.label(line);
                                }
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
        if sym_clear {
            self.symbols.clear();
        }
        if sym_open {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Open Symbol File")
                .add_filter("Symbol file", &["sym"])
                .pick_file()
            {
                if let Ok(text) = fs::read_to_string(&path) {
                    let mut table = accugb::sym::SymTable::parse(&text);
                    table.path = Some(path);
                    self.symbols = table;
                }
            }
        }

        detached_window(
            &ctx,
            "show_ppu_window", "PPU Viewer",
            &mut self.show_ppu_window,
            &mut self.center_ppu_window,
            cascade_offset,
            |ui| {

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
                if let Some(emu) = &self.emu {
                    let (dbg_bg, dbg_obj) = emu.bus.debug_layers();
                    let mut d_bg = dbg_bg;
                    let mut d_obj = dbg_obj;
                    if ui.checkbox(&mut d_bg, "Disable BG layer (debug)").changed() {
                        if let Some(e) = &mut self.emu {
                            e.bus.set_debug_layers(d_bg, d_obj);
                        }
                    }
                    if ui.checkbox(&mut d_obj, "Disable OBJ layer (debug)").changed() {
                        if let Some(e) = &mut self.emu {
                            e.bus.set_debug_layers(d_bg, d_obj);
                        }
                    }
                }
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

        let mut rs_do_search = false;
        let mut rs_do_reset = false;
        let mut rs_do_undo = false;
        let mut rs_do_elim = false;
        let mut rs_add_watch: Option<(u16, u8, bool, bool)> = None;
        let mut rs_add_cheat: Option<(u16, u8)> = None;
        detached_window(
            &ctx,
            "show_ram_search_window",
            "RAM Search",
            &mut self.show_ram_search_window,
            &mut self.center_ram_search_window,
            cascade_offset,
            |ui| {
                let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
                ui.set_min_size(egui::vec2(640.0 * scale, 0.0));
                if self.emu.is_none() {
                    ui.label("No ROM loaded.");
                    return;
                }
                ui.horizontal(|ui| {
                    ui.label("Domain:");
                    egui::ComboBox::from_id_salt("rs_domain")
                        .selected_text(match self.ram_search.domain {
                            accugb::ram_search::SearchDomain::AllRam => "All RAM",
                            accugb::ram_search::SearchDomain::Wram => "WRAM (C000-DFFF)",
                            accugb::ram_search::SearchDomain::Sram => "SRAM (A000-BFFF)",
                            accugb::ram_search::SearchDomain::Hram => "HRAM (FF80-FFFE)",
                            accugb::ram_search::SearchDomain::AllWithRom => "All + ROM",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.ram_search.domain,
                                accugb::ram_search::SearchDomain::AllRam,
                                "All RAM",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.domain,
                                accugb::ram_search::SearchDomain::Wram,
                                "WRAM (C000-DFFF)",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.domain,
                                accugb::ram_search::SearchDomain::Sram,
                                "SRAM (A000-BFFF)",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.domain,
                                accugb::ram_search::SearchDomain::Hram,
                                "HRAM (FF80-FFFE)",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.domain,
                                accugb::ram_search::SearchDomain::AllWithRom,
                                "All + ROM",
                            );
                        });
                    ui.label("Size:");
                    for (sz, lbl) in [(1u8, "1B"), (2, "2B"), (4, "4B")] {
                        ui.selectable_value(&mut self.ram_search.size, sz, lbl);
                    }
                    ui.label("Type:");
                    ui.selectable_value(
                        &mut self.ram_search.value_type,
                        accugb::ram_search::ValueType::Unsigned,
                        "Uns",
                    );
                    ui.selectable_value(
                        &mut self.ram_search.value_type,
                        accugb::ram_search::ValueType::Signed,
                        "Sgn",
                    );
                    ui.selectable_value(
                        &mut self.ram_search.value_type,
                        accugb::ram_search::ValueType::Hex,
                        "Hex",
                    );
                    ui.checkbox(&mut self.ram_search.aligned, "Aligned");
                });
                ui.horizontal(|ui| {
                    ui.label("Compare to:");
                    egui::ComboBox::from_id_salt("rs_compare_to")
                        .selected_text(match self.ram_search.compare_to {
                            accugb::ram_search::CompareTo::Previous => "Previous Value",
                            accugb::ram_search::CompareTo::SpecificValue => "Specific Value",
                            accugb::ram_search::CompareTo::SpecificAddress => "Specific Address",
                            accugb::ram_search::CompareTo::Changes => "Number of Changes",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.ram_search.compare_to,
                                accugb::ram_search::CompareTo::Previous,
                                "Previous Value",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.compare_to,
                                accugb::ram_search::CompareTo::SpecificValue,
                                "Specific Value",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.compare_to,
                                accugb::ram_search::CompareTo::SpecificAddress,
                                "Specific Address",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.compare_to,
                                accugb::ram_search::CompareTo::Changes,
                                "Number of Changes",
                            );
                        });
                    ui.label("Op:");
                    egui::ComboBox::from_id_salt("rs_op")
                        .selected_text(match self.ram_search.op {
                            accugb::ram_search::CompareOp::Equal => "==",
                            accugb::ram_search::CompareOp::NotEqual => "!=",
                            accugb::ram_search::CompareOp::Less => "<",
                            accugb::ram_search::CompareOp::Greater => ">",
                            accugb::ram_search::CompareOp::LessOrEqual => "<=",
                            accugb::ram_search::CompareOp::GreaterOrEqual => ">=",
                            accugb::ram_search::CompareOp::DiffBy => "Diff by",
                            accugb::ram_search::CompareOp::ModBy => "Mod by",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.ram_search.op,
                                accugb::ram_search::CompareOp::Equal,
                                "==",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.op,
                                accugb::ram_search::CompareOp::NotEqual,
                                "!=",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.op,
                                accugb::ram_search::CompareOp::Less,
                                "<",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.op,
                                accugb::ram_search::CompareOp::Greater,
                                ">",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.op,
                                accugb::ram_search::CompareOp::LessOrEqual,
                                "<=",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.op,
                                accugb::ram_search::CompareOp::GreaterOrEqual,
                                ">=",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.op,
                                accugb::ram_search::CompareOp::DiffBy,
                                "Diff by",
                            );
                            ui.selectable_value(
                                &mut self.ram_search.op,
                                accugb::ram_search::CompareOp::ModBy,
                                "Mod by",
                            );
                        });
                    if self.ram_search.compare_to != accugb::ram_search::CompareTo::Previous {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ram_search.value_text)
                                .desired_width(90.0 * scale)
                                .hint_text("Value"),
                        );
                    }
                    if matches!(
                        self.ram_search.op,
                        accugb::ram_search::CompareOp::DiffBy
                            | accugb::ram_search::CompareOp::ModBy
                    ) {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ram_search.param_text)
                                .desired_width(70.0 * scale)
                                .hint_text("Param"),
                        );
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Search").clicked() {
                        rs_do_search = true;
                    }
                    if ui.button("Reset").clicked() {
                        rs_do_reset = true;
                    }
                    if ui
                        .add_enabled(self.ram_search.can_undo(), egui::Button::new("Undo"))
                        .clicked()
                    {
                        rs_do_undo = true;
                    }
                    if ui
                        .add_enabled(self.ram_search.selected.is_some(), egui::Button::new("Eliminate"))
                        .clicked()
                    {
                        rs_do_elim = true;
                    }
                    if ui
                        .add_enabled(self.ram_search.selected.is_some(), egui::Button::new("Add Watch"))
                        .clicked()
                    {
                        if let Some(idx) = self.ram_search.selected {
                            if let Some(c) = self.ram_search.candidates.get(idx) {
                                rs_add_watch = Some((
                                    c.addr,
                                    self.ram_search.size,
                                    self.ram_search.value_type
                                        == accugb::ram_search::ValueType::Signed,
                                    self.ram_search.value_type
                                        == accugb::ram_search::ValueType::Hex,
                                ));
                            }
                        }
                    }
                    if ui
                        .add_enabled(self.ram_search.selected.is_some(), egui::Button::new("Add Cheat"))
                        .clicked()
                    {
                        if let Some(idx) = self.ram_search.selected {
                            if let Some(c) = self.ram_search.candidates.get(idx) {
                                rs_add_cheat = Some((c.addr, (c.cur & 0xFF) as u8));
                            }
                        }
                    }
                    ui.checkbox(&mut self.ram_search.auto_search, "Auto-search");
                });
                if !self.ram_search.note.is_empty() {
                    ui.label(&self.ram_search.note);
                }
                ui.separator();
                ui.label(format!(
                    "{:<8} {:<12} {:<12} {}",
                    "Addr", "Value", "Previous", "Changes"
                ));
                egui::ScrollArea::vertical()
                    .max_height(260.0 * scale)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let shown = self.ram_search.candidates.len().min(500);
                        for idx in 0..shown {
                            let c = &self.ram_search.candidates[idx];
                            let line = format!(
                                "{:04X}     {:<12} {:<12} {}",
                                c.addr,
                                self.ram_search.format_value(c.cur),
                                self.ram_search.format_value(c.prev),
                                c.changes
                            );
                            if ui
                                .selectable_label(self.ram_search.selected == Some(idx), line)
                                .clicked()
                            {
                                self.ram_search.selected = Some(idx);
                            }
                        }
                        if self.ram_search.candidates.len() > 500 {
                            ui.label(format!(
                                "... and {} more results",
                                self.ram_search.candidates.len() - 500
                            ));
                        }
                    });
            },
        );
        if rs_do_reset {
            if let Some(emu) = &self.emu {
                let bus = &emu.bus;
                let rom_bank = self.debug_rom_bank;
                let vram_bank = bus.debug_vram_bank();
                let wram_bank = bus.debug_wram_bank();
                let sram_bank = bus.debug_ram_bank();
                self.ram_search.reset(|a| bus.debug_read(a, rom_bank, vram_bank, wram_bank, sram_bank));
            }
        }
        if rs_do_search {
            if let Some(emu) = &self.emu {
                let bus = &emu.bus;
                let rom_bank = self.debug_rom_bank;
                let vram_bank = bus.debug_vram_bank();
                let wram_bank = bus.debug_wram_bank();
                let sram_bank = bus.debug_ram_bank();
                self.ram_search.search(|a| bus.debug_read(a, rom_bank, vram_bank, wram_bank, sram_bank));
            }
        }
        if rs_do_undo {
            self.ram_search.undo();
        }
        if rs_do_elim {
            self.ram_search.eliminate_selected();
        }
        if let Some((addr, size, signed, hex)) = rs_add_watch {
            self.ram_watch.add_from_search(addr, size, signed, hex);
            self.show_ram_watch_window = true;
        }
        if let Some((addr, val)) = rs_add_cheat {
            let code = format!("01{:02X}{:02X}{:02X}", val, addr & 0xFF, addr >> 8);
            self.cheats.push(CheatEntry {
                name: format!("RAM {:04X}", addr),
                code,
                enabled: true,
            });
            self.save_cheats_sidecar();
            self.show_cheats_window = true;
        }

        let mut rw_open = false;
        let mut rw_save = false;
        let mut rw_save_as = false;
        let mut rw_append = false;
        let mut rw_add_cheat: Option<(u16, u8, String)> = None;
        detached_window(
            &ctx,
            "show_ram_watch_window",
            "RAM Watch",
            &mut self.show_ram_watch_window,
            &mut self.center_ram_watch_window,
            cascade_offset,
            |ui| {
                let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
                ui.set_min_size(egui::vec2(560.0 * scale, 0.0));
                ui.horizontal(|ui| {
                    if ui.button("New List").clicked() {
                        self.ram_watch.entries.clear();
                        self.ram_watch.selected = None;
                        self.ram_watch.file_path = None;
                        self.ram_watch.editing = false;
                    }
                    if ui.button("Open...").clicked() {
                        rw_open = true;
                    }
                    if ui.button("Save").clicked() {
                        rw_save = true;
                    }
                    if ui.button("Save As...").clicked() {
                        rw_save_as = true;
                    }
                    if ui.button("Append...").clicked() {
                        rw_append = true;
                    }
                    let mut show_watch_hud = self.settings.show_watch_hud;
                    if ui.checkbox(&mut show_watch_hud, "HUD Overlay").changed() {
                        self.settings.show_watch_hud = show_watch_hud;
                        save_settings(&self.settings);
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("New").clicked() {
                        self.ram_watch.start_new();
                    }
                    if ui
                        .add_enabled(self.ram_watch.selected.is_some(), egui::Button::new("Edit"))
                        .clicked()
                    {
                        if let Some(idx) = self.ram_watch.selected {
                            self.ram_watch.start_edit(idx);
                        }
                    }
                    if ui
                        .add_enabled(
                            self.ram_watch.selected.is_some(),
                            egui::Button::new("Duplicate"),
                        )
                        .clicked()
                    {
                        if let Some(idx) = self.ram_watch.selected {
                            if let Some(e) = self.ram_watch.entries.get(idx).cloned() {
                                self.ram_watch.entries.insert(idx + 1, e);
                                self.ram_watch.selected = Some(idx + 1);
                            }
                        }
                    }
                    if ui
                        .add_enabled(
                            self.ram_watch.selected.is_some(),
                            egui::Button::new("Remove"),
                        )
                        .clicked()
                    {
                        if let Some(idx) = self.ram_watch.selected {
                            if idx < self.ram_watch.entries.len() {
                                self.ram_watch.entries.remove(idx);
                                if self.ram_watch.entries.is_empty() {
                                    self.ram_watch.selected = None;
                                } else if idx >= self.ram_watch.entries.len() {
                                    self.ram_watch.selected = Some(self.ram_watch.entries.len() - 1);
                                }
                            }
                        }
                    }
                    if ui.button("Separator").clicked() {
                        self.ram_watch.entries.push(accugb::ram_watch::RamWatchEntry {
                            name: "---".to_owned(),
                            addr: 0,
                            size: 1,
                            signed: false,
                            hex: false,
                            is_sep: true,
                            pinned: false,
                            val: 0,
                        });
                    }
                    let selected_pin_state = self
                        .ram_watch
                        .selected
                        .and_then(|i| self.ram_watch.entries.get(i))
                        .filter(|e| !e.is_sep)
                        .map(|e| e.pinned);
                    let pin_label = if selected_pin_state == Some(true) {
                        "Unpin"
                    } else {
                        "Pin"
                    };
                    if ui
                        .add_enabled(selected_pin_state.is_some(), egui::Button::new(pin_label))
                        .clicked()
                    {
                        if let Some(idx) = self.ram_watch.selected {
                            if let Some(e) = self.ram_watch.entries.get_mut(idx) {
                                if !e.is_sep {
                                    e.pinned = !e.pinned;
                                }
                            }
                        }
                    }
                    if ui
                        .add_enabled(
                            self.ram_watch.selected.map_or(false, |i| i > 0),
                            egui::Button::new("Up"),
                        )
                        .clicked()
                    {
                        if let Some(idx) = self.ram_watch.selected {
                            self.ram_watch.entries.swap(idx, idx - 1);
                            self.ram_watch.selected = Some(idx - 1);
                        }
                    }
                    if ui
                        .add_enabled(
                            self.ram_watch
                                .selected
                                .map_or(false, |i| i + 1 < self.ram_watch.entries.len()),
                            egui::Button::new("Down"),
                        )
                        .clicked()
                    {
                        if let Some(idx) = self.ram_watch.selected {
                            self.ram_watch.entries.swap(idx, idx + 1);
                            self.ram_watch.selected = Some(idx + 1);
                        }
                    }
                    if ui
                        .add_enabled(
                            self.ram_watch.selected.is_some(),
                            egui::Button::new("Add Cheat"),
                        )
                        .clicked()
                    {
                        if let Some(idx) = self.ram_watch.selected {
                            if let Some(e) = self.ram_watch.entries.get(idx) {
                                if !e.is_sep {
                                    rw_add_cheat =
                                        Some((e.addr, (e.val & 0xFF) as u8, e.name.clone()));
                                }
                            }
                        }
                    }
                });
                ui.separator();
                ui.label(format!("{:<5} {:<8} {:<12} {}", "HUD", "Addr", "Value", "Notes"));
                egui::ScrollArea::vertical()
                    .max_height(240.0 * scale)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for idx in 0..self.ram_watch.entries.len() {
                            let e = &self.ram_watch.entries[idx];
                            let line = if e.is_sep {
                                format!("      --- {} ---", e.name)
                            } else {
                                let pin = if e.pinned { "[PIN]" } else { "     " };
                                format!(
                                    "{} {:04X}     {:<12} {}",
                                    pin,
                                    e.addr,
                                    e.format_value(),
                                    e.name
                                )
                            };
                            if ui
                                .selectable_label(self.ram_watch.selected == Some(idx), line)
                                .clicked()
                            {
                                self.ram_watch.selected = Some(idx);
                            }
                        }
                    });
                if self.ram_watch.editing {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label("Addr:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ram_watch.edit_addr)
                                .desired_width(70.0 * scale),
                        );
                        ui.label("Name:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.ram_watch.edit_name)
                                .desired_width(180.0 * scale),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label("Size:");
                        for (sz, lbl) in [(1u8, "1B"), (2, "2B"), (4, "4B")] {
                            ui.selectable_value(&mut self.ram_watch.edit_size, sz, lbl);
                        }
                        let mut fmt = if self.ram_watch.edit_hex {
                            2u8
                        } else if self.ram_watch.edit_signed {
                            1
                        } else {
                            0
                        };
                        ui.label("Format:");
                        ui.selectable_value(&mut fmt, 0, "Unsigned");
                        ui.selectable_value(&mut fmt, 1, "Signed");
                        ui.selectable_value(&mut fmt, 2, "Hex");
                        self.ram_watch.edit_signed = fmt == 1;
                        self.ram_watch.edit_hex = fmt == 2;
                        if ui.button("Save").clicked() {
                            self.ram_watch.commit_edit();
                        }
                        if ui.button("Cancel").clicked() {
                            self.ram_watch.editing = false;
                        }
                    });
                }
                if !self.ram_watch.note.is_empty() {
                    ui.label(&self.ram_watch.note);
                }
            },
        );
        if rw_open {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Open RAM Watch")
                .add_filter("Watch List", &["wch", "txt"])
                .pick_file()
            {
                if let Ok(text) = fs::read_to_string(&path) {
                    self.ram_watch.entries = accugb::ram_watch::RamWatchState::parse_wch_text(&text);
                    self.ram_watch.file_path = Some(path);
                    self.ram_watch.selected = None;
                }
            }
        }
        if rw_append {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Append RAM Watch")
                .add_filter("Watch List", &["wch", "txt"])
                .pick_file()
            {
                if let Ok(text) = fs::read_to_string(&path) {
                    self.ram_watch
                        .entries
                        .extend(accugb::ram_watch::RamWatchState::parse_wch_text(&text));
                }
            }
        }
        if rw_save || rw_save_as {
            let target = if rw_save_as || self.ram_watch.file_path.is_none() {
                rfd::FileDialog::new()
                    .set_title("Save RAM Watch")
                    .add_filter("Watch List", &["wch", "txt"])
                    .save_file()
            } else {
                self.ram_watch.file_path.clone()
            };
            if let Some(path) = target {
                if fs::write(&path, self.ram_watch.to_wch_text()).is_ok() {
                    self.ram_watch.file_path = Some(path);
                    self.ram_watch.note = "Saved watch list".to_owned();
                }
            }
        }
        if let Some((addr, val, name)) = rw_add_cheat {
            let code = format!("01{:02X}{:02X}{:02X}", val, addr & 0xFF, addr >> 8);
            self.cheats.push(CheatEntry {
                name: if name.is_empty() {
                    format!("RAM {:04X}", addr)
                } else {
                    name
                },
                code,
                enabled: true,
            });
            self.save_cheats_sidecar();
            self.show_cheats_window = true;
        }

        let mut script_open = false;
        let mut script_save = false;
        detached_window(
            &ctx,
            "show_script_window",
            "Lua Script",
            &mut self.show_script_window,
            &mut self.center_script_window,
            cascade_offset,
            |ui| {
                let scale = self.ui_font_size / BASE_UI_FONT_SIZE;
                ui.set_min_size(egui::vec2(520.0 * scale, 0.0));
                ui.horizontal(|ui| {
                    if ui
                        .button(if self.tas_script.running {
                            "Restart"
                        } else {
                            "Run"
                        })
                        .clicked()
                    {
                        self.tas_script.compile_and_start();
                    }
                    if ui
                        .add_enabled(self.tas_script.running, egui::Button::new("Stop"))
                        .clicked()
                    {
                        self.tas_script.stop();
                    }
                    if ui.button("Open...").clicked() {
                        script_open = true;
                    }
                    if ui.button("Save...").clicked() {
                        script_save = true;
                    }
                });
                ui.label("API: emu.framecount(), emu.lagcount(), memory.readbyte/readword/writebyte, joypad.get/set, gui.text/rect, print");
                egui::ScrollArea::vertical()
                    .id_salt("lua_source_scroll")
                    .max_height(220.0 * scale)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.tas_script.source)
                                .desired_width(f32::INFINITY)
                                .desired_rows(12),
                        );
                    });
                ui.separator();
                ui.label("Output:");
                egui::ScrollArea::vertical()
                    .id_salt("lua_output_scroll")
                    .max_height(100.0 * scale)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for line in &self.tas_script.output {
                            ui.label(line);
                        }
                    });
            },
        );
        if script_open {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Open Lua Script")
                .add_filter("Lua Script", &["lua", "txt"])
                .pick_file()
            {
                if let Ok(text) = fs::read_to_string(&path) {
                    self.tas_script.source = text;
                }
            }
        }
        if script_save {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Save Lua Script")
                .add_filter("Lua Script", &["lua", "txt"])
                .save_file()
            {
                let _ = fs::write(&path, &self.tas_script.source);
            }
        }

        self.draw_gbs_window(&ctx);

        let ra_user = self.ra_client.as_ref().and_then(|c| c.user_info());
        let ra_fingerprint = format!(
            "{}|{}|{}",
            self.settings.ra_enabled,
            ra_user.is_some(),
            self.ra_status
        );
        if ra_fingerprint != self.ra_window_fingerprint {
            let old_fingerprint =
                std::mem::replace(&mut self.ra_window_fingerprint, ra_fingerprint);
            let mut old_parts = old_fingerprint.splitn(3, '|');
            let old_enabled = old_parts.next() == Some("true");
            let old_logged_in = old_parts.next() == Some("true");
            let old_status = old_parts.next().unwrap_or("");
            let grew = self.settings.ra_enabled
                && (old_enabled != self.settings.ra_enabled
                    || old_logged_in != ra_user.is_some()
                    || old_status != self.ra_status);
            if grew {
                let ra_vp = egui::ViewportId::from_hash_of("show_ra_window");
                ctx.data_mut(|d| {
                    d.insert_temp(
                        egui::Id::new("detached_window_grow_only").with(ra_vp),
                        true,
                    );
                    d.remove::<egui::Vec2>(
                        egui::Id::new("detached_window_size").with(ra_vp),
                    );
                    d.remove::<f32>(
                        egui::Id::new("detached_window_content_h").with(ra_vp),
                    );
                });
                ctx.request_repaint();
            }
        }
        let mut ra_login_click = false;
        let mut ra_logout_click = false;
        let mut ra_enabled_now: Option<bool> = None;
        let mut ra_hardcore_now: Option<bool> = None;
        detached_window(
            &ctx,
            "show_ra_window", "RetroAchievements",
            &mut self.show_ra_window,
            &mut self.center_ra_window,
            cascade_offset,
            |ui| {
                let scale = effective_ui_scale(ui, self.ui_font_size / BASE_UI_FONT_SIZE);
                ui.set_min_size(egui::vec2(
                    (SETTINGS_LABEL_WIDTH + SETTINGS_ROW_GAP + SETTINGS_FIELD_WIDTH) * scale,
                    0.0,
                ));
                let enabled_before = self.settings.ra_enabled;
                settings_row(ui, "RetroAchievements:", scale, |ui| {
                    egui::ComboBox::from_id_salt("ra_enabled")
                        .width(SETTINGS_FIELD_WIDTH * scale)
                        .selected_text(if self.settings.ra_enabled {
                            "On"
                        } else {
                            "Off"
                        })
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_value(&mut self.settings.ra_enabled, true, "On")
                                .clicked()
                            {
                                save_settings(&self.settings);
                            }
                            if ui
                                .selectable_value(&mut self.settings.ra_enabled, false, "Off")
                                .clicked()
                            {
                                save_settings(&self.settings);
                            }
                        });
                });
                if self.settings.ra_enabled != enabled_before {
                    ra_enabled_now = Some(self.settings.ra_enabled);
                }
                if RA_HARDCORE_AVAILABLE {
                    let hardcore_before = self.settings.ra_hardcore;
                    settings_row(ui, "Hardcore:", scale, |ui| {
                        egui::ComboBox::from_id_salt("ra_hardcore")
                            .width(SETTINGS_FIELD_WIDTH * scale)
                            .selected_text(if self.settings.ra_hardcore {
                                "On"
                            } else {
                                "Off"
                            })
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_value(&mut self.settings.ra_hardcore, true, "On")
                                    .clicked()
                                {
                                    save_settings(&self.settings);
                                }
                                if ui
                                    .selectable_value(&mut self.settings.ra_hardcore, false, "Off")
                                    .clicked()
                                {
                                    save_settings(&self.settings);
                                }
                            });
                    });
                    if self.settings.ra_hardcore != hardcore_before {
                        ra_hardcore_now = Some(self.settings.ra_hardcore);
                    }
                }
                if self.settings.ra_enabled {
                    if let Some(user) = &ra_user {
                        ui.label(format!(
                            "Logged in as {} ({} pts)",
                            if user.display_name.is_empty() {
                                user.username.as_str()
                            } else {
                                user.display_name.as_str()
                            },
                            user.score
                        ));
                        if ui.button("Log Out").clicked() {
                            ra_logout_click = true;
                        }
                        if ui.button("View Achievements").clicked() {
                            self.show_ra_list_window = true;
                            self.center_ra_list_window = true;
                        }
                    } else {
                        settings_row(ui, "Username:", scale, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.ra_username_text)
                                    .desired_width(SETTINGS_FIELD_WIDTH * scale),
                            );
                        });
                        settings_row(ui, "Password:", scale, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.ra_password_text)
                                    .password(!self.ra_show_password)
                                    .desired_width(SETTINGS_FIELD_WIDTH * scale),
                            );
                        });
                        settings_row(ui, "Show Password:", scale, |ui| {
                            egui::ComboBox::from_id_salt("ra_show_password")
                                .width(SETTINGS_FIELD_WIDTH * scale)
                                .selected_text(if self.ra_show_password {
                                    "On"
                                } else {
                                    "Off"
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.ra_show_password, true, "On");
                                    ui.selectable_value(&mut self.ra_show_password, false, "Off");
                                });
                        });
                        let can_login = !self.ra_login_pending
                            && !self.ra_username_text.trim().is_empty()
                            && !self.ra_password_text.is_empty();
                        if ui
                            .add_enabled(can_login, egui::Button::new("Login"))
                            .clicked()
                        {
                            ra_login_click = true;
                        }
                        if self.ra_login_pending {
                            ui.label("Logging in...");
                        }
                    }
                    if !self.ra_status.is_empty() {
                        ui.label(&self.ra_status);
                    }
                } else {
                    ui.add_space(96.0 * scale);
                }
            },
        );
        if let Some(enabled) = ra_hardcore_now {
            if let Some(client) = &self.ra_client {
                client.set_hardcore_enabled(enabled);
            }
        }
        if let Some(enabled) = ra_enabled_now {
            if !enabled {
                self.ra_unload_game();
                if let Some(client) = &self.ra_client {
                    client.logout();
                }
                self.ra_client = None;
                self.ra_login_pending = false;
                self.ra_raintegration_requested = false;
                self.ra_raintegration_loaded = false;
                self.ra_raintegration_failed = false;
                self.ra_auto_login_done = false;
                self.ra_raintegration_menu.clear();
            } else {
                self.ra_auto_login();
            }
        }
        if ra_login_click && self.ra_ensure_client() {
            let username = self.ra_username_text.trim().to_owned();
            let password = self.ra_password_text.clone();
            if let Some(client) = &self.ra_client {
                client.begin_login_with_password(&username, &password);
            }
            self.ra_login_pending = true;
            self.ra_status = "Logging in to RetroAchievements...".to_owned();
        }
        if ra_logout_click {
            self.ra_unload_game();
            if let Some(client) = &self.ra_client {
                client.logout();
            }
            self.settings.ra_token.clear();
            save_settings(&self.settings);
            self.ra_password_text.clear();
            self.ra_login_pending = false;
            self.ra_status = "Logged out.".to_owned();
        }
        let ra_list_game = self.ra_client.as_ref().and_then(|c| c.game_info());
        let ra_list_summary = self
            .ra_client
            .as_ref()
            .map_or_else(Default::default, |c| c.game_summary());
        let ra_list_rp = self
            .ra_client
            .as_ref()
            .map_or_else(String::new, |c| c.rich_presence());
        let ra_buckets = match &self.ra_client {
            Some(client) if client.game_loaded() => {
                client.achievement_list(self.settings.ra_show_unofficial)
            }
            _ => Vec::new(),
        };
        let mut ra_textures: HashMap<String, egui::TextureHandle> = HashMap::new();
        for bucket in &ra_buckets {
            for ach in &bucket.achievements {
                let url = if ach.unlocked {
                    &ach.badge_url
                } else {
                    &ach.badge_locked_url
                };
                let key = format!(
                    "{}{}.png",
                    ach.badge_name,
                    if ach.unlocked { "" } else { "_lock" }
                );
                if let Some(texture) = self.ra_texture_for(&ctx, url, &key) {
                    ra_textures.insert(key, texture);
                }
            }
        }
        detached_window(
            &ctx,
            "show_ra_list_window", "Achievements",
            &mut self.show_ra_list_window,
            &mut self.center_ra_list_window,
            cascade_offset,
            |ui| {
                let scale = effective_ui_scale(ui, self.ui_font_size / BASE_UI_FONT_SIZE);
                ui.set_min_size(egui::vec2(440.0 * scale, 0.0));
                if ra_list_game.is_none() {
                    ui.label("Log in and load a game to view its achievements.");
                } else {
                    if let Some(game) = &ra_list_game {
                        ui.label(egui::RichText::new(&game.title).strong());
                    }
                    ui.label(format!(
                        "You have {} of {} achievements unlocked",
                        ra_list_summary.num_unlocked_achievements,
                        ra_list_summary.num_core_achievements
                    ));
                    if !ra_list_rp.is_empty() {
                        ui.label(&ra_list_rp);
                    }
                    settings_row(ui, "Show Unofficial:", scale, |ui| {
                        egui::ComboBox::from_id_salt("ra_show_unofficial")
                            .width(SETTINGS_FIELD_WIDTH * scale)
                            .selected_text(if self.settings.ra_show_unofficial {
                                "On"
                            } else {
                                "Off"
                            })
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_value(
                                        &mut self.settings.ra_show_unofficial,
                                        true,
                                        "On",
                                    )
                                    .clicked()
                                {
                                    save_settings(&self.settings);
                                }
                                if ui
                                    .selectable_value(
                                        &mut self.settings.ra_show_unofficial,
                                        false,
                                        "Off",
                                    )
                                    .clicked()
                                {
                                    save_settings(&self.settings);
                                }
                            });
                    });
                    let icon_size = egui::vec2(32.0 * scale, 32.0 * scale);
                    egui::ScrollArea::vertical()
                        .max_height(420.0 * scale)
                        .show(ui, |ui| {
                            for bucket in &ra_buckets {
                                ui.label(egui::RichText::new(&bucket.label).strong());
                                for ach in &bucket.achievements {
                                    ui.horizontal(|ui| {
                                        let key = format!(
                                            "{}{}.png",
                                            ach.badge_name,
                                            if ach.unlocked { "" } else { "_lock" }
                                        );
                                        match ra_textures.get(&key) {
                                            Some(texture) => {
                                                ui.add(
                                                    egui::Image::new(
                                                        egui::load::SizedTexture::new(
                                                            texture.id(),
                                                            icon_size,
                                                        ),
                                                    )
                                                    .fit_to_exact_size(icon_size),
                                                );
                                            }
                                            None => {
                                                ui.allocate_space(icon_size);
                                            }
                                        }
                                        ui.vertical(|ui| {
                                            ui.label(format!(
                                                "{} (+{} pts)",
                                                ach.title, ach.points
                                            ));
                                            if !ach.description.is_empty() {
                                                ui.label(&ach.description);
                                            }
                                            let mut meta: Vec<String> = Vec::new();
                                            if ach.unlocked {
                                                meta.push("Unlocked".to_owned());
                                            }
                                            if ach.measured_percent > 0.0
                                                && !ach.measured_progress.is_empty()
                                            {
                                                meta.push(ach.measured_progress.clone());
                                            }
                                            if ach.category & 2 != 0 {
                                                meta.push("Unofficial".to_owned());
                                            }
                                            if !meta.is_empty() {
                                                ui.label(meta.join(" • "));
                                            }
                                        });
                                    });
                                    ui.add_space(6.0 * scale);
                                }
                            }
                        });
                }
            },
        );

        let mut link_listen = false;
        let mut link_connect = false;
        let mut link_disconnect = false;
        detached_window(
            &ctx,
            "show_link_window", "Link Cable",
            &mut self.show_link_window,
            &mut self.center_link_window,
            cascade_offset,
            |ui| {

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
        detached_window(
            &ctx,
            "show_confirm_exit_window", "Confirm Exit",
            &mut self.show_confirm_exit_window,
            &mut self.center_confirm_exit_window,
            cascade_offset,
            |ui| {

            ui.vertical_centered(|ui| {
                ui.label("Are you sure you want to exit?");
                ui.horizontal(|ui| {
                    let total_w = 90.0 * 2.0 + ui.spacing().item_spacing.x;
                    if !ui.is_sizing_pass() {
                        ui.add_space(((ui.available_width() - total_w) / 2.0).max(0.0));
                    }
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

fn game_profile_path(crc32: u32) -> PathBuf {
    settings_path()
        .with_file_name("game_profiles")
        .join(format!("{:08X}.cfg", crc32))
}

fn load_game_profile(crc32: u32) -> Option<Settings> {
    let text = fs::read_to_string(game_profile_path(crc32)).ok()?;
    Some(parse_settings_text(&text, Settings::default()))
}

fn save_game_profile(crc32: u32, settings: &Settings) {
    let path = game_profile_path(crc32);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut settings = settings.clone();
    settings.ra_username.clear();
    settings.ra_token.clear();
    let _ = fs::write(path, format_settings(&settings));
}

fn remove_game_profile(crc32: u32) {
    let _ = fs::remove_file(game_profile_path(crc32));
}

// legacy settings.txt format
fn load_settings() -> Settings {
    let text = match fs::read_to_string(settings_path()) {
        Ok(text) => text,
        Err(_) => match fs::read_to_string(settings_path().with_file_name("settings.txt")) {
            Ok(text) => text,
            Err(_) => return Settings::default(),
        },
    };
    parse_settings_text(&text, Settings::default())
}

fn parse_settings_text(text: &str, mut settings: Settings) -> Settings {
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
            ("frame_blend", "dmg_panel") => {
                settings.frame_blend = accugb::video::FrameBlend::DmgPanel
            }
            ("frame_blend", "ghosting") => {
                settings.frame_blend = accugb::video::FrameBlend::Ghosting
            }
            ("lcd_grid", "off") => settings.lcd_grid = accugb::video::LcdGrid::Off,
            ("lcd_grid", "subtle") => settings.lcd_grid = accugb::video::LcdGrid::Subtle,
            ("lcd_grid", "strong") => settings.lcd_grid = accugb::video::LcdGrid::Strong,
            ("lcd_grid", "dmg_matrix") => settings.lcd_grid = accugb::video::LcdGrid::DmgMatrix,
            ("shader_preset", "off") => {
                settings.shader_preset = accugb::video::ShaderPreset::Off
            }
            ("shader_preset", "dot_matrix_glow") => {
                settings.shader_preset = accugb::video::ShaderPreset::DotMatrixGlow
            }
            ("shader_preset", "gbc_subpixel") => {
                settings.shader_preset = accugb::video::ShaderPreset::GbcSubpixel
            }
            ("shader_preset", "crt_scanlines") => {
                settings.shader_preset = accugb::video::ShaderPreset::CrtScanlines
            }
            ("sharpen_percent", v) => {
                if let Ok(n) = v.parse::<u32>() {
                    settings.sharpen_percent = n.min(200);
                }
            }
            ("integer_scale", "auto") => settings.integer_scale = accugb::video::IntegerScale::Auto,
            ("integer_scale", "off") => settings.integer_scale = accugb::video::IntegerScale::Off,
            ("bezel", "off") => settings.bezel = accugb::video::Bezel::Off,
            ("bezel", "minimal") => settings.bezel = accugb::video::Bezel::Minimal,
            ("bezel", "full") => settings.bezel = accugb::video::Bezel::Full,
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
                    settings.speed_percent = v.clamp(1, 400);
                }
            }
            ("autofire_bits", v) => {
                if let Ok(n) = v.parse::<u8>() {
                    settings.autofire_bits = n;
                }
            }
            ("autofire_period", v) => {
                if let Ok(n) = v.parse::<u32>() {
                    settings.autofire_period = n.clamp(1, 60);
                }
            }
            ("autohold_bits", v) => {
                if let Ok(n) = v.parse::<u8>() {
                    settings.autohold_bits = n;
                }
            }
            ("skip_lag_frames", "true") => settings.skip_lag_frames = true,
            ("skip_lag_frames", "false") => settings.skip_lag_frames = false,
            ("show_tas_hud", "true") => settings.show_tas_hud = true,
            ("show_tas_hud", "false") => settings.show_tas_hud = false,
            ("show_watch_hud", "true") => settings.show_watch_hud = true,
            ("show_watch_hud", "false") => settings.show_watch_hud = false,
            ("run_ahead_frames", v) => {
                if let Ok(n) = v.parse::<u32>() {
                    settings.run_ahead_frames = n.min(2);
                }
            }
            ("ra_enabled", "true") => settings.ra_enabled = true,
            ("ra_enabled", "false") => settings.ra_enabled = false,
            ("ra_username", value) => settings.ra_username = value.to_owned(),
            ("ra_token", value) => settings.ra_token = value.to_owned(),
            ("ra_hardcore", "true") => settings.ra_hardcore = true,
            ("ra_hardcore", "false") => settings.ra_hardcore = false,
            ("ra_show_unofficial", "true") => settings.ra_show_unofficial = true,
            ("ra_show_unofficial", "false") => settings.ra_show_unofficial = false,
            ("borders_directory", value) => settings.borders_directory = value.to_owned(),
            ("gb_colors_file", value) => settings.gb_colors_file = value.to_owned(),
            ("gbc_lut_file", value) => settings.gbc_lut_file = value.to_owned(),
            _ => {}
        }
    }
    settings
}

fn save_settings(settings: &Settings) {
    let _ = fs::write(settings_path(), format_settings(settings));
}

fn format_settings(settings: &Settings) -> String {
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
        accugb::video::FrameBlend::DmgPanel => "dmg_panel",
        accugb::video::FrameBlend::Ghosting => "ghosting",
    };
    let lcd_grid = match settings.lcd_grid {
        accugb::video::LcdGrid::Off => "off",
        accugb::video::LcdGrid::Subtle => "subtle",
        accugb::video::LcdGrid::Strong => "strong",
        accugb::video::LcdGrid::DmgMatrix => "dmg_matrix",
    };
    let shader_preset = match settings.shader_preset {
        accugb::video::ShaderPreset::Off => "off",
        accugb::video::ShaderPreset::DotMatrixGlow => "dot_matrix_glow",
        accugb::video::ShaderPreset::GbcSubpixel => "gbc_subpixel",
        accugb::video::ShaderPreset::CrtScanlines => "crt_scanlines",
    };
    let integer_scale = match settings.integer_scale {
        accugb::video::IntegerScale::Auto => "auto",
        accugb::video::IntegerScale::Off => "off",
    };
    let bezel = match settings.bezel {
        accugb::video::Bezel::Off => "off",
        accugb::video::Bezel::Minimal => "minimal",
        accugb::video::Bezel::Full => "full",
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
        "enable_intro={}\ndisable_sgb_colors={}\nsgb_border={}\nframe_blend={}\nlcd_grid={}\nshader_preset={}\nsharpen_percent={}\ninteger_scale={}\nbezel={}\npixel_aspect_ratio={}\ngbc_lcd_colors={}\nborders={}\ngb_colors={}\nborders_directory={}\ngb_colors_file={}\ngbc_lut_file={}\n",
        settings.enable_intro,
        settings.disable_sgb_colors,
        settings.sgb_border,
        frame_blend,
        lcd_grid,
        shader_preset,
        settings.sharpen_percent,
        integer_scale,
        bezel,
        pixel_aspect_ratio,
        gbc_lcd_colors,
        borders,
        gb_colors,
        settings.borders_directory,
        settings.gb_colors_file,
        settings.gbc_lut_file,
    ));
    text.push_str(&format!("speed={}\n", settings.speed_percent));
    text.push_str(&format!("autofire_bits={}\n", settings.autofire_bits));
    text.push_str(&format!("autofire_period={}\n", settings.autofire_period));
    text.push_str(&format!("autohold_bits={}\n", settings.autohold_bits));
    text.push_str(&format!("skip_lag_frames={}\n", settings.skip_lag_frames));
    text.push_str(&format!("show_tas_hud={}\n", settings.show_tas_hud));
    text.push_str(&format!("show_watch_hud={}\n", settings.show_watch_hud));
    text.push_str(&format!("run_ahead_frames={}\n", settings.run_ahead_frames));
    text.push_str(&format!("ra_enabled={}\n", settings.ra_enabled));
    text.push_str(&format!("ra_username={}\n", settings.ra_username));
    text.push_str(&format!("ra_token={}\n", settings.ra_token));
    text.push_str(&format!("ra_hardcore={}\n", settings.ra_hardcore));
    text.push_str(&format!(
        "ra_show_unofficial={}\n",
        settings.ra_show_unofficial
    ));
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
    text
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
        if name.ends_with(".gb")
            || name.ends_with(".gbc")
            || name.ends_with(".bin")
            || name.ends_with(".gbs")
        {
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
        .add_filter("Game Boy ROM / GBS", &["gb", "gbc", "bin", "gbs", "zip"]);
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
    let builtin_boot_rom: Vec<u8> = match effective_console {
        ConsoleKind::Dmg => match revision {
            RevisionKind::Dmg0 => accugb::bootroms::DMG0_BOOT_ROM.to_vec(),
            RevisionKind::Mgb => accugb::bootroms::MGB_BOOT_ROM.to_vec(),
            _ => accugb::bootroms::DMG_BOOT_ROM.to_vec(),
        },
        ConsoleKind::Sgb => {
            if sgb2_flag {
                accugb::bootroms::SGB2_BOOT_ROM.to_vec()
            } else {
                accugb::bootroms::SGB_BOOT_ROM.to_vec()
            }
        }
        ConsoleKind::Cgb => match revision {
            RevisionKind::Cgb0 => accugb::bootroms::CGB0_BOOT_ROM.to_vec(),
            RevisionKind::CgbE => accugb::bootroms::CGBE_BOOT_ROM.to_vec(),
            _ => accugb::bootroms::CGB_BOOT_ROM.to_vec(),
        },
        ConsoleKind::Agb => {
            if revision == RevisionKind::Agb0 {
                accugb::bootroms::AGB0_BOOT_ROM.to_vec()
            } else {
                accugb::bootroms::AGB_BOOT_ROM.to_vec()
            }
        }
        ConsoleKind::Auto => unreachable!(),
    };
    let custom_boot_rom: Option<Vec<u8>> =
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
                ConsoleKind::Cgb => match revision {
                    RevisionKind::Cgb0 => ("cgb0.bin", 2048usize),
                    RevisionKind::CgbE => ("cgbE.bin", 2048usize),
                    _ => ("cgb.bin", 2048usize),
                },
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
        } else {
            None
        };
    let fast_boot = settings.boot != BootMode::BootRom && !settings.enable_intro;
    let (boot_rom, fast_boot) = match custom_boot_rom {
        Some(bytes) => (Some(bytes), false),
        None => (Some(builtin_boot_rom), fast_boot),
    };
    let mut cpu = if boot_rom.is_some() {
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
    if fast_boot {
        let mut guard: u64 = 0;
        while bus.is_boot_rom_enabled() && guard < 100_000_000 {
            cpu.step(&mut bus);
            guard += 1;
        }
        let _ = bus.take_audio_samples();
        let _ = bus.take_frame_ready();
    }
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
        let resolved = std::cell::RefCell::new((
            std::array::from_fn(|_| String::new()),
            [(0u8, 0u8); 8],
        ));
        move || {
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
            states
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
    let update_check_state = Arc::new(Mutex::new(UpdateCheckState::Idle));
    if check_updates_on_startup {
        spawn_update_check(Arc::clone(&update_check_state));
    }
    let mut app = App {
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
        undo_save: None,
        paused: false,
        show_updates_window: false,
        show_about_window: false,
        center_updates_window: false,
        center_about_window: false,
        update_check_state,
        update_check_auto_popup: check_updates_on_startup,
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
        show_ra_window: false,
        center_ra_window: false,
        show_ra_list_window: false,
        center_ra_list_window: false,
        ra_images: HashMap::new(),
        ra_image_pending: HashMap::new(),
        ra_trackers: Vec::new(),
        ra_lboard_titles: HashMap::new(),
        ra_progress_overlay: None,
        ra_challenge_overlay: None,
        ra_client: None,
        ra_username_text: settings.ra_username.clone(),
        ra_password_text: String::new(),
        ra_show_password: false,
        ra_status: String::new(),
        ra_login_pending: false,
        ra_toasts: VecDeque::new(),
        ra_rom_bytes: None,
        ra_last_idle: Instant::now(),
        ra_window_fingerprint: String::new(),
        ra_prev_focus_wanted: false,
        ra_focus_pause_denied: false,
        ra_hwnd: 0,
        ra_raintegration_requested: false,
        ra_raintegration_loaded: false,
        ra_raintegration_failed: false,
        ra_auto_login_done: false,
        ra_raintegration_menu: Vec::new(),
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
        show_ram_search_window: false,
        center_ram_search_window: false,
        show_ram_watch_window: false,
        center_ram_watch_window: false,
        ram_search: accugb::ram_search::RamSearchState::default(),
        ram_watch: accugb::ram_watch::RamWatchState::default(),
        symbols: accugb::sym::SymTable::default(),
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
        cond_watchpoints: Vec::new(),
        cond_bp_addr_text: String::new(),
        cond_bp_val_text: String::new(),
        cond_bp_op: 0,
        cond_bp_mode: 1,
        trace_on: false,
        trace_lines: VecDeque::new(),
        trace_filter_text: String::new(),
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
        movie: None,
        movie_path: None,
        movie_read_only: true,
        movie_frame: 0,
        gambatte_next_blank_t: 0,
        movie_alert: None,
        show_tas_window: false,
        center_tas_window: false,
        tas_tab: 0,
        movie_author_text: String::new(),
        movie_chapter_text: String::new(),
        movie_sub_start_text: String::new(),
        movie_sub_end_text: String::new(),
        movie_sub_text: String::new(),
        extra_players_state: [[false; 8]; 3],
        tas_macros: load_tas_macros(),
        macro_name_text: String::new(),
        macro_seq_text: String::new(),
        macro_playing: None,
        tas_branches: Vec::new(),
        active_branch: None,
        next_branch_id: 1,
        branch_name_text: String::new(),
        tas_script: accugb::script::TasScriptState::default(),
        show_script_window: false,
        center_script_window: false,
        avi_export_state: None,
        wav_writer: None,
        audio_record_error: None,
        run_ahead_snapshot: None,
        gbs_player: None,
        gbs_path: None,
        show_gbs_window: false,
        center_gbs_window: false,
        gbs_error: None,
        icon_texture: None,
        icon_size: egui::Vec2::ZERO,
        console_setting: ConsoleKind::Auto,
        revision_setting: RevisionKind::Dmg,
        settings,
        active_game_profile: None,
        global_settings_backup: None,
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
    app.ra_auto_login();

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
            if let Some(rs) = cc.wgpu_render_state.as_ref() {
                accugb::shader::init_shader_resources(rs);
            }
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
