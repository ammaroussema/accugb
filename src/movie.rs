// tas movie format for our emulator!
pub const MOVIE_MAGIC: &[u8; 4] = b"ACGB";
pub const MOVIE_TEXT_MAGIC: &str = "ACGB_TEXT";
pub const MOVIE_VERSION: u32 = 3;
pub const HASH_INTERVAL: u64 = 600;
pub const STATE_HASH_SEED: u64 = 0xcbf2_9ce5_8422_2325;

pub fn mix_hash(mut h: u64, v: u64) -> u64 {
    h ^= v;
    h.wrapping_mul(0x0000_0100_0000_01b3)
}

pub fn frame_state_hash(
    pc: u16,
    af: u16,
    bc: u16,
    de: u16,
    hl: u16,
    sp: u16,
    div: u16,
    ly: u8,
    dot: u16,
    wram: &[u8],
    vram: &[u8],
    cart_ram: &[u8],
) -> u64 {
    let mut h = STATE_HASH_SEED;
    h = mix_hash(h, pc as u64);
    h = mix_hash(h, af as u64);
    h = mix_hash(h, bc as u64);
    h = mix_hash(h, de as u64);
    h = mix_hash(h, hl as u64);
    h = mix_hash(h, sp as u64);
    h = mix_hash(h, div as u64);
    h = mix_hash(h, ly as u64);
    h = mix_hash(h, dot as u64);
    for arr in [wram, vram, cart_ram] {
        h = mix_hash(h, arr.len() as u64);
        for (i, &b) in arr.iter().enumerate() {
            if i % 37 == 0 {
                h = mix_hash(h, b as u64);
            }
        }
    }
    h
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
        }
        table[i as usize] = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

#[derive(Debug, Clone)]
pub struct SyncBlock {
    pub console_kind: u8,
    pub revision: u8,
    pub boot_mode: u8,
    pub enable_intro: bool,
    pub rtc_mode: u8,
    pub rtc_seed: u64,
    pub allow_opposites: bool,
    pub mouse_tilt: bool,
    pub sgb_border: bool,
    pub disable_sgb_colors: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Segment {
    Inputs(Vec<u8>),
    Reset,
    PowerCycle,
    Chapter(String),
    Peripheral(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subtitle {
    pub start: u64,
    pub end: u64,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Movie {
    pub sync: SyncBlock,
    pub rom_crc32: u32,
    pub rom_size: u32,
    pub emu_version: String,
    pub rerecords: u64,
    pub author: String,
    pub segments: Vec<Segment>,
    pub hashes: Vec<(u64, u64)>,
    pub lag_frames: Vec<u64>,
    pub extra_inputs: Vec<(u64, [u8; 3])>,
    pub subtitles: Vec<Subtitle>,
    pub input_delay: u64,
    pub boot_combo: u8,
    pub is_bk2: bool,
    pub is_gambatte_vblank: bool,
    pub skip_disk_sram: bool,
    pub embedded_sram: Vec<u8>,
    pub vbm_savestate_start: bool,
}

const PAD_GLYPHS: [char; 8] = ['R', 'L', 'U', 'D', 'A', 'B', 'S', 'T'];

fn encode_pad(byte: u8) -> String {
    let mut s = String::with_capacity(8);
    for (i, &g) in PAD_GLYPHS.iter().enumerate() {
        s.push(if byte & (1 << i) != 0 { g } else { '.' });
    }
    s
}

fn decode_pad(s: &str) -> Option<u8> {
    if s.len() != 8 {
        return None;
    }
    let mut b = 0u8;
    for (i, ch) in s.chars().enumerate() {
        if ch != '.' {
            b |= 1 << i;
        }
    }
    Some(b)
}

impl Movie {
    pub fn new(sync: SyncBlock, rom_crc32: u32, rom_size: u32, emu_version: String) -> Self {
        Self {
            sync,
            rom_crc32,
            rom_size,
            emu_version,
            rerecords: 0,
            author: String::new(),
            segments: Vec::new(),
            hashes: Vec::new(),
            lag_frames: Vec::new(),
            extra_inputs: Vec::new(),
            subtitles: Vec::new(),
            input_delay: 0,
            boot_combo: 0,
            is_bk2: false,
            is_gambatte_vblank: false,
            skip_disk_sram: false,
            embedded_sram: Vec::new(),
            vbm_savestate_start: false,
        }
    }

    pub fn record_hash(&mut self, frame: u64, hash: u64) {
        if let Some(last) = self.hashes.last_mut() {
            if last.0 == frame {
                last.1 = hash;
                return;
            }
        }
        self.hashes.push((frame, hash));
    }

    pub fn hash_at(&self, frame: u64) -> Option<u64> {
        self.hashes.iter().find(|(f, _)| *f == frame).map(|(_, h)| *h)
    }

    pub fn record_lag(&mut self, frame: u64) {
        if self.lag_frames.last().copied() != Some(frame) {
            self.lag_frames.push(frame);
        }
    }

    pub fn is_lag(&self, frame: u64) -> bool {
        self.lag_frames.binary_search(&frame).is_ok()
    }

    pub fn lag_count(&self) -> u64 {
        self.lag_frames.len() as u64
    }

    pub fn set_extra_input(&mut self, frame: u64, ports: [u8; 3]) {
        if ports == [0, 0, 0] {
            return;
        }
        if let Some(last) = self.extra_inputs.last_mut() {
            if last.0 == frame {
                last.1 = ports;
                return;
            }
        }
        self.extra_inputs.push((frame, ports));
    }

    pub fn extra_input_at(&self, frame: u64) -> [u8; 3] {
        match self.extra_inputs.binary_search_by_key(&frame, |(f, _)| *f) {
            Ok(idx) => self.extra_inputs[idx].1,
            Err(_) => [0, 0, 0],
        }
    }

    pub fn push_subtitle(&mut self, start: u64, end: u64, text: String) {
        self.subtitles.push(Subtitle {
            start,
            end: end.max(start),
            text,
        });
    }

    pub fn subtitle_at(&self, frame: u64) -> Option<&str> {
        self.subtitles
            .iter()
            .rev()
            .find(|s| frame >= s.start && frame <= s.end)
            .map(|s| s.text.as_str())
    }

    pub fn total_frames(&self) -> u64 {
        self.segments
            .iter()
            .map(|s| match s {
                Segment::Inputs(v) => v.len() as u64,
                _ => 0,
            })
            .sum()
    }

    pub fn input_at_frame(&self, frame: u64) -> Option<u8> {
        let mut remaining = frame;
        for seg in &self.segments {
            if let Segment::Inputs(v) = seg {
                if remaining < v.len() as u64 {
                    return Some(v[remaining as usize]);
                }
                remaining -= v.len() as u64;
            }
        }
        None
    }

    pub fn push_input(&mut self, byte: u8) {
        if let Some(Segment::Inputs(v)) = self.segments.last_mut() {
            v.push(byte);
        } else {
            self.segments.push(Segment::Inputs(vec![byte]));
        }
    }

    pub fn set_last_input(&mut self, byte: u8) {
        for seg in self.segments.iter_mut().rev() {
            if let Segment::Inputs(v) = seg {
                if let Some(last) = v.last_mut() {
                    *last = byte;
                    return;
                }
            }
        }
    }

    pub fn push_reset(&mut self) {
        if let Some(Segment::Inputs(v)) = self.segments.last_mut() {
            if v.is_empty() {
                self.segments.pop();
            }
        }
        self.segments.push(Segment::Reset);
    }

    pub fn push_power_cycle(&mut self) {
        if let Some(Segment::Inputs(v)) = self.segments.last_mut() {
            if v.is_empty() {
                self.segments.pop();
            }
        }
        self.segments.push(Segment::PowerCycle);
    }

    pub fn push_chapter(&mut self, title: String) {
        self.segments.push(Segment::Chapter(title));
    }

    pub fn push_peripheral(&mut self, data: Vec<u8>) {
        self.segments.push(Segment::Peripheral(data));
    }

    pub fn is_power_cycle_at(&self, frame: u64) -> bool {
        let mut seen = 0u64;
        for seg in &self.segments {
            match seg {
                Segment::Inputs(v) => seen += v.len() as u64,
                Segment::PowerCycle if seen == frame => return true,
                _ => {}
            }
        }
        false
    }

    pub fn is_reset_at(&self, frame: u64) -> bool {
        let mut seen = 0u64;
        for seg in &self.segments {
            match seg {
                Segment::Inputs(v) => seen += v.len() as u64,
                Segment::Reset if seen == frame => return true,
                _ => {}
            }
        }
        false
    }

    pub fn frame_of_next_chapter(&self, after: u64) -> Option<u64> {
        self.chapters()
            .into_iter()
            .map(|(f, _)| f)
            .find(|f| *f > after)
    }

    pub fn peripheral_events(&self) -> Vec<(u64, Vec<u8>)> {
        let mut out = Vec::new();
        let mut frame = 0u64;
        for seg in &self.segments {
            match seg {
                Segment::Inputs(v) => frame += v.len() as u64,
                Segment::Peripheral(d) => out.push((frame, d.clone())),
                _ => {}
            }
        }
        out
    }

    pub fn chapters(&self) -> Vec<(u64, String)> {
        let mut out = Vec::new();
        let mut frame = 0u64;
        for seg in &self.segments {
            match seg {
                Segment::Inputs(v) => frame += v.len() as u64,
                Segment::Chapter(t) => out.push((frame, t.clone())),
                _ => {}
            }
        }
        out
    }

    pub fn truncate_to_frame(&mut self, frame: u64) {
        self.hashes.retain(|(f, _)| *f <= frame);
        self.lag_frames.retain(|f| *f < frame);
        self.extra_inputs.retain(|(f, _)| *f < frame);
        self.subtitles.retain(|s| s.start < frame);
        let mut remaining = frame;
        let mut out: Vec<Segment> = Vec::new();
        for seg in std::mem::take(&mut self.segments) {
            match seg {
                Segment::Inputs(v) => {
                    if remaining == 0 {
                        break;
                    } else if (v.len() as u64) <= remaining {
                        remaining -= v.len() as u64;
                        out.push(Segment::Inputs(v));
                    } else {
                        let mut v = v;
                        v.truncate(remaining as usize);
                        out.push(Segment::Inputs(v));
                        remaining = 0;
                    }
                }
                Segment::Reset | Segment::PowerCycle | Segment::Chapter(_) | Segment::Peripheral(_) => {
                    if remaining > 0 {
                        out.push(seg);
                    }
                }
            }
        }
        self.segments = out;
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MOVIE_MAGIC);
        out.extend_from_slice(&MOVIE_VERSION.to_le_bytes());
        out.extend_from_slice(&self.rom_crc32.to_le_bytes());
        out.extend_from_slice(&self.rom_size.to_le_bytes());
        out.extend_from_slice(&(self.emu_version.len() as u32).to_le_bytes());
        out.extend_from_slice(self.emu_version.as_bytes());
        out.extend_from_slice(&self.rerecords.to_le_bytes());
        out.extend_from_slice(&(self.author.len() as u32).to_le_bytes());
        out.extend_from_slice(self.author.as_bytes());
        out.push(self.sync.console_kind);
        out.push(self.sync.revision);
        out.push(self.sync.boot_mode);
        out.push(self.sync.enable_intro as u8);
        out.push(self.sync.rtc_mode);
        out.extend_from_slice(&self.sync.rtc_seed.to_le_bytes());
        out.push(self.sync.allow_opposites as u8);
        out.push(self.sync.mouse_tilt as u8);
        out.push(self.sync.sgb_border as u8);
        out.push(self.sync.disable_sgb_colors as u8);
        out.extend_from_slice(&(self.segments.len() as u32).to_le_bytes());
        for seg in &self.segments {
            match seg {
                Segment::Inputs(v) => {
                    out.push(0u8);
                    out.extend_from_slice(&(v.len() as u32).to_le_bytes());
                    out.extend_from_slice(v);
                }
                Segment::Reset => {
                    out.push(1u8);
                }
                Segment::PowerCycle => {
                    out.push(2u8);
                }
                Segment::Chapter(t) => {
                    out.push(3u8);
                    out.extend_from_slice(&(t.len() as u32).to_le_bytes());
                    out.extend_from_slice(t.as_bytes());
                }
                Segment::Peripheral(d) => {
                    out.push(4u8);
                    out.extend_from_slice(&(d.len() as u32).to_le_bytes());
                    out.extend_from_slice(d);
                }
            }
        }
        out.extend_from_slice(&(self.hashes.len() as u32).to_le_bytes());
        for (frame, hash) in &self.hashes {
            out.extend_from_slice(&frame.to_le_bytes());
            out.extend_from_slice(&hash.to_le_bytes());
        }
        out.extend_from_slice(&(self.lag_frames.len() as u32).to_le_bytes());
        for frame in &self.lag_frames {
            out.extend_from_slice(&frame.to_le_bytes());
        }
        out.extend_from_slice(&(self.extra_inputs.len() as u32).to_le_bytes());
        for (frame, ports) in &self.extra_inputs {
            out.extend_from_slice(&frame.to_le_bytes());
            out.extend_from_slice(ports);
        }
        out.extend_from_slice(&(self.subtitles.len() as u32).to_le_bytes());
        for sub in &self.subtitles {
            out.extend_from_slice(&sub.start.to_le_bytes());
            out.extend_from_slice(&sub.end.to_le_bytes());
            out.extend_from_slice(&(sub.text.len() as u32).to_le_bytes());
            out.extend_from_slice(sub.text.as_bytes());
        }
        out
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("{}\n", MOVIE_TEXT_MAGIC));
        out.push_str(&format!("[format] {}\n", MOVIE_VERSION));
        out.push_str(&format!("[emulator] {}\n", self.emu_version));
        out.push_str(&format!("[romCrc32] {:08X}\n", self.rom_crc32));
        out.push_str(&format!("[romSize] {}\n", self.rom_size));
        out.push_str(&format!("[rerecords] {}\n", self.rerecords));
        out.push_str(&format!("[author] {}\n", self.author));
        out.push_str(&format!("[console] {}\n", self.sync.console_kind));
        out.push_str(&format!("[revision] {}\n", self.sync.revision));
        out.push_str(&format!("[bootMode] {}\n", self.sync.boot_mode));
        out.push_str(&format!("[enableIntro] {}\n", self.sync.enable_intro as u8));
        out.push_str(&format!("[rtcMode] {}\n", self.sync.rtc_mode));
        out.push_str(&format!("[rtcSeed] {}\n", self.sync.rtc_seed));
        out.push_str(&format!("[allowOpposites] {}\n", self.sync.allow_opposites as u8));
        out.push_str(&format!("[mouseTilt] {}\n", self.sync.mouse_tilt as u8));
        out.push_str(&format!("[sgbBorder] {}\n", self.sync.sgb_border as u8));
        out.push_str(&format!(
            "[disableSgbColors] {}\n",
            self.sync.disable_sgb_colors as u8
        ));
        let total = self.total_frames();
        out.push_str(&format!("[totalFrames] {}\n", total));
        out.push_str("[frames]\n");
        for frame in 0..total {
            let p1 = self.input_at_frame(frame).unwrap_or(0);
            let extra = self.extra_input_at(frame);
            if p1 != 0 || extra != [0, 0, 0] {
                if extra == [0, 0, 0] {
                    out.push_str(&format!("|{:X}|{}|\n", frame, encode_pad(p1)));
                } else {
                    out.push_str(&format!(
                        "|{:X}|{}|{}|{}|{}|\n",
                        frame,
                        encode_pad(p1),
                        encode_pad(extra[0]),
                        encode_pad(extra[1]),
                        encode_pad(extra[2]),
                    ));
                }
            }
        }
        let mut events = Vec::new();
        let mut chapters = Vec::new();
        let mut frame = 0u64;
        for seg in &self.segments {
            match seg {
                Segment::Inputs(v) => frame += v.len() as u64,
                Segment::Reset => events.push(format!("F{:X} RESET\n", frame)),
                Segment::PowerCycle => events.push(format!("F{:X} POWER\n", frame)),
                Segment::Chapter(t) => chapters.push(format!("F{:X} {}\n", frame, t)),
                Segment::Peripheral(d) => {
                    let hex: String = d.iter().map(|b| format!("{:02X}", b)).collect();
                    events.push(format!("F{:X} PERIPHERAL {}\n", frame, hex));
                }
            }
        }
        if !events.is_empty() {
            out.push_str("[events]\n");
            for e in events {
                out.push_str(&e);
            }
        }
        if !chapters.is_empty() {
            out.push_str("[chapters]\n");
            for c in chapters {
                out.push_str(&c);
            }
        }
        if !self.subtitles.is_empty() {
            out.push_str("[subtitles]\n");
            for s in &self.subtitles {
                out.push_str(&format!("F{:X}-F{:X} {}\n", s.start, s.end, s.text));
            }
        }
        if !self.hashes.is_empty() {
            out.push_str("[hashes]\n");
            for (f, h) in &self.hashes {
                out.push_str(&format!("F{:X} {:016X}\n", f, h));
            }
        }
        if !self.lag_frames.is_empty() {
            out.push_str("[lag]\n");
            for f in &self.lag_frames {
                out.push_str(&format!("F{:X}\n", f));
            }
        }
        out
    }

    pub fn from_text(text: &str) -> Option<Movie> {
        let mut lines = text.lines();
        let first = lines.next()?.trim();
        if first != MOVIE_TEXT_MAGIC {
            return None;
        }
        let mut sync = SyncBlock {
            console_kind: 0,
            revision: 0,
            boot_mode: 0,
            enable_intro: false,
            rtc_mode: 0,
            rtc_seed: 0,
            allow_opposites: true,
            mouse_tilt: true,
            sgb_border: true,
            disable_sgb_colors: false,
        };
        let mut rom_crc32 = 0u32;
        let mut rom_size = 0u32;
        let mut emu_version = String::new();
        let mut rerecords = 0u64;
        let mut author = String::new();
        let mut total_frames = 0u64;
        let mut frames_map: Vec<(u64, u8)> = Vec::new();
        let mut extra_inputs: Vec<(u64, [u8; 3])> = Vec::new();
        let mut events: Vec<(u64, Segment)> = Vec::new();
        let mut subtitles: Vec<Subtitle> = Vec::new();
        let mut hashes: Vec<(u64, u64)> = Vec::new();
        let mut lag_frames: Vec<u64> = Vec::new();

        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Section {
            Header,
            Frames,
            Events,
            Chapters,
            Subtitles,
            Hashes,
            Lag,
        }
        let mut sec = Section::Header;
        for raw_line in lines {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            match line {
                "[frames]" => {
                    sec = Section::Frames;
                    continue;
                }
                "[events]" => {
                    sec = Section::Events;
                    continue;
                }
                "[chapters]" => {
                    sec = Section::Chapters;
                    continue;
                }
                "[subtitles]" => {
                    sec = Section::Subtitles;
                    continue;
                }
                "[hashes]" => {
                    sec = Section::Hashes;
                    continue;
                }
                "[lag]" => {
                    sec = Section::Lag;
                    continue;
                }
                _ => {}
            }
            match sec {
                Section::Header => {
                    let Some((k, v)) = line.split_once(' ') else {
                        continue;
                    };
                    let v = v.trim();
                    match k {
                        "[format]" => {
                            if v.parse::<u32>().ok()? != MOVIE_VERSION {
                                return None;
                            }
                        }
                        "[emulator]" => emu_version = v.to_owned(),
                        "[romCrc32]" => rom_crc32 = u32::from_str_radix(v, 16).ok()?,
                        "[romSize]" => rom_size = v.parse().ok()?,
                        "[rerecords]" => rerecords = v.parse().ok()?,
                        "[author]" => author = v.to_owned(),
                        "[console]" => sync.console_kind = v.parse().ok()?,
                        "[revision]" => sync.revision = v.parse().ok()?,
                        "[bootMode]" => sync.boot_mode = v.parse().ok()?,
                        "[enableIntro]" => sync.enable_intro = v != "0",
                        "[rtcMode]" => sync.rtc_mode = v.parse().ok()?,
                        "[rtcSeed]" => sync.rtc_seed = v.parse().ok()?,
                        "[allowOpposites]" => sync.allow_opposites = v != "0",
                        "[mouseTilt]" => sync.mouse_tilt = v != "0",
                        "[sgbBorder]" => sync.sgb_border = v != "0",
                        "[disableSgbColors]" => sync.disable_sgb_colors = v != "0",
                        "[totalFrames]" => total_frames = v.parse().ok()?,
                        _ => {}
                    }
                }
                Section::Frames => {
                    let parts: Vec<&str> = line.split('|').filter(|s| !s.is_empty()).collect();
                    if parts.len() >= 2 {
                        let frame = u64::from_str_radix(parts[0], 16).ok()?;
                        let p1 = decode_pad(parts[1])?;
                        frames_map.push((frame, p1));
                        if parts.len() >= 5 {
                            let p2 = decode_pad(parts[2])?;
                            let p3 = decode_pad(parts[3])?;
                            let p4 = decode_pad(parts[4])?;
                            if [p2, p3, p4] != [0, 0, 0] {
                                extra_inputs.push((frame, [p2, p3, p4]));
                            }
                        }
                        if frame + 1 > total_frames {
                            total_frames = frame + 1;
                        }
                    }
                }
                Section::Events => {
                    let Some((ftok, rest)) = line.split_once(' ') else {
                        continue;
                    };
                    let frame = u64::from_str_radix(ftok.strip_prefix('F')?, 16).ok()?;
                    let rest = rest.trim();
                    if rest == "RESET" {
                        events.push((frame, Segment::Reset));
                    } else if rest == "POWER" {
                        events.push((frame, Segment::PowerCycle));
                    } else if let Some(hex) = rest.strip_prefix("PERIPHERAL ") {
                        let hex = hex.trim();
                        let mut bytes = Vec::with_capacity(hex.len() / 2);
                        for i in (0..hex.len()).step_by(2) {
                            if let Some(sub) = hex.get(i..i + 2) {
                                bytes.push(u8::from_str_radix(sub, 16).ok()?);
                            }
                        }
                        events.push((frame, Segment::Peripheral(bytes)));
                    }
                }
                Section::Chapters => {
                    let Some((ftok, title)) = line.split_once(' ') else {
                        continue;
                    };
                    let frame = u64::from_str_radix(ftok.strip_prefix('F')?, 16).ok()?;
                    events.push((frame, Segment::Chapter(title.to_owned())));
                }
                Section::Subtitles => {
                    let Some((range, sub_text)) = line.split_once(' ') else {
                        continue;
                    };
                    let Some((s_tok, e_tok)) = range.split_once('-') else {
                        continue;
                    };
                    let start = u64::from_str_radix(s_tok.strip_prefix('F')?, 16).ok()?;
                    let end = u64::from_str_radix(e_tok.strip_prefix('F')?, 16).ok()?;
                    subtitles.push(Subtitle {
                        start,
                        end,
                        text: sub_text.to_owned(),
                    });
                }
                Section::Hashes => {
                    let Some((ftok, htok)) = line.split_once(' ') else {
                        continue;
                    };
                    let frame = u64::from_str_radix(ftok.strip_prefix('F')?, 16).ok()?;
                    let hash = u64::from_str_radix(htok.trim(), 16).ok()?;
                    hashes.push((frame, hash));
                }
                Section::Lag => {
                    let frame = u64::from_str_radix(line.strip_prefix('F')?, 16).ok()?;
                    lag_frames.push(frame);
                }
            }
        }

        let mut p1_frames = vec![0u8; total_frames as usize];
        for (f, b) in frames_map {
            if (f as usize) < p1_frames.len() {
                p1_frames[f as usize] = b;
            }
        }
        events.sort_by_key(|(f, _)| *f);
        let mut segments = Vec::new();
        let mut cursor = 0usize;
        for (f, seg) in events {
            let idx = (f as usize).min(p1_frames.len());
            if idx > cursor {
                segments.push(Segment::Inputs(p1_frames[cursor..idx].to_vec()));
                cursor = idx;
            }
            segments.push(seg);
        }
        if cursor < p1_frames.len() {
            segments.push(Segment::Inputs(p1_frames[cursor..].to_vec()));
        }

        Some(Movie {
            sync,
            rom_crc32,
            rom_size,
            emu_version,
            rerecords,
            author,
            segments,
            hashes,
            lag_frames,
            extra_inputs,
            subtitles,
            input_delay: 0,
            boot_combo: 0,
            is_bk2: false,
            is_gambatte_vblank: false,
            skip_disk_sram: false,
            embedded_sram: Vec::new(),
            vbm_savestate_start: false,
        })
    }

    pub fn from_bytes(data: &[u8]) -> Option<Movie> {
        if let Ok(text) = std::str::from_utf8(data) {
            if text.trim_start().starts_with(MOVIE_TEXT_MAGIC) {
                return Self::from_text(text);
            }
        }
        let mut pos = 0usize;
        fn rd<'a>(data: &'a [u8], pos: &mut usize, n: usize) -> Option<&'a [u8]> {
            let end = pos.checked_add(n)?;
            let s = data.get(*pos..end)?;
            *pos = end;
            Some(s)
        }
        if rd(data, &mut pos, 4)? != MOVIE_MAGIC {
            return None;
        }
        let u32v = |data: &[u8], pos: &mut usize| -> Option<u32> {
            let b = rd(data, pos, 4)?;
            Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        let u64v = |data: &[u8], pos: &mut usize| -> Option<u64> {
            let b = rd(data, pos, 8)?;
            Some(u64::from_le_bytes([
                b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
            ]))
        };
        if u32v(data, &mut pos)? != MOVIE_VERSION {
            return None;
        }
        let rom_crc32 = u32v(data, &mut pos)?;
        let rom_size = u32v(data, &mut pos)?;
        let vlen = u32v(data, &mut pos)? as usize;
        let emu_version = String::from_utf8(rd(data, &mut pos, vlen)?.to_vec()).ok()?;
        let rerecords = u64v(data, &mut pos)?;
        let alen = u32v(data, &mut pos)? as usize;
        let author = String::from_utf8(rd(data, &mut pos, alen)?.to_vec()).ok()?;
        let console_kind = rd(data, &mut pos, 1)?[0];
        let revision = rd(data, &mut pos, 1)?[0];
        let boot_mode = rd(data, &mut pos, 1)?[0];
        let enable_intro = rd(data, &mut pos, 1)?[0] != 0;
        let rtc_mode = rd(data, &mut pos, 1)?[0];
        let rtc_seed = u64v(data, &mut pos)?;
        let allow_opposites = rd(data, &mut pos, 1)?[0] != 0;
        let mouse_tilt = rd(data, &mut pos, 1)?[0] != 0;
        let sgb_border = rd(data, &mut pos, 1)?[0] != 0;
        let disable_sgb_colors = rd(data, &mut pos, 1)?[0] != 0;
        let sync = SyncBlock {
            console_kind,
            revision,
            boot_mode,
            enable_intro,
            rtc_mode,
            rtc_seed,
            allow_opposites,
            mouse_tilt,
            sgb_border,
            disable_sgb_colors,
        };
        let nseg = u32v(data, &mut pos)? as usize;
        let mut segments = Vec::with_capacity(nseg);
        for _ in 0..nseg {
            let kind = rd(data, &mut pos, 1)?[0];
            match kind {
                0 => {
                    let len = u32v(data, &mut pos)? as usize;
                    segments.push(Segment::Inputs(rd(data, &mut pos, len)?.to_vec()));
                }
                1 => segments.push(Segment::Reset),
                2 => segments.push(Segment::PowerCycle),
                3 => {
                    let len = u32v(data, &mut pos)? as usize;
                    let title = String::from_utf8(rd(data, &mut pos, len)?.to_vec()).ok()?;
                    segments.push(Segment::Chapter(title));
                }
                4 => {
                    let len = u32v(data, &mut pos)? as usize;
                    segments.push(Segment::Peripheral(rd(data, &mut pos, len)?.to_vec()));
                }
                _ => return None,
            }
        }
        let mut hashes = Vec::new();
        let mut lag_frames = Vec::new();
        let mut extra_inputs = Vec::new();
        let mut subtitles = Vec::new();
        if pos < data.len() {
            let nhash = u32v(data, &mut pos)? as usize;
            hashes.reserve(nhash);
            for _ in 0..nhash {
                let frame = u64v(data, &mut pos)?;
                let hash = u64v(data, &mut pos)?;
                hashes.push((frame, hash));
            }
            let nlag = u32v(data, &mut pos)? as usize;
            lag_frames.reserve(nlag);
            for _ in 0..nlag {
                lag_frames.push(u64v(data, &mut pos)?);
            }
            if pos < data.len() {
                let nextra = u32v(data, &mut pos)? as usize;
                extra_inputs.reserve(nextra);
                for _ in 0..nextra {
                    let frame = u64v(data, &mut pos)?;
                    let p = rd(data, &mut pos, 3)?;
                    extra_inputs.push((frame, [p[0], p[1], p[2]]));
                }
                let nsub = u32v(data, &mut pos)? as usize;
                subtitles.reserve(nsub);
                for _ in 0..nsub {
                    let start = u64v(data, &mut pos)?;
                    let end = u64v(data, &mut pos)?;
                    let tlen = u32v(data, &mut pos)? as usize;
                    let text = String::from_utf8(rd(data, &mut pos, tlen)?.to_vec()).ok()?;
                    subtitles.push(Subtitle { start, end, text });
                }
            }
        }
        Some(Movie {
            sync,
            rom_crc32,
            rom_size,
            emu_version,
            rerecords,
            author,
            segments,
            hashes,
            lag_frames,
            extra_inputs,
            subtitles,
            input_delay: 0,
            boot_combo: 0,
            is_bk2: false,
            is_gambatte_vblank: false,
            skip_disk_sram: false,
            embedded_sram: Vec::new(),
            vbm_savestate_start: false,
        })
    }

    pub fn to_bk2_bytes(&self) -> std::io::Result<Vec<u8>> {
        use std::io::Write;
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut cursor);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);

            let platform = match self.sync.console_kind {
                2 => "SGB",
                3 | 4 => "GBC",
                _ => "GB",
            };
            let header = format!(
                "MovieVersion BizHawk v2.0\nPlatform {platform}\nCore AccuGB\nemuVersion {}\nAuthor {}\nrerecordCount {}\n",
                self.emu_version, self.author, self.rerecords
            );
            zip.start_file("Header.txt", opts)?;
            zip.write_all(header.as_bytes())?;

            let mut log = String::from("[Input]\nLogKey:#Up|Down|Left|Right|Start|Select|B|A|Power|\n");
            for seg in &self.segments {
                match seg {
                    Segment::Inputs(bytes) => {
                        for &b in bytes {
                            log.push('|');
                            log.push(if b & 0x04 != 0 { 'U' } else { '.' });
                            log.push(if b & 0x08 != 0 { 'D' } else { '.' });
                            log.push(if b & 0x02 != 0 { 'L' } else { '.' });
                            log.push(if b & 0x01 != 0 { 'R' } else { '.' });
                            log.push(if b & 0x80 != 0 { 'S' } else { '.' });
                            log.push(if b & 0x40 != 0 { 's' } else { '.' });
                            log.push(if b & 0x20 != 0 { 'B' } else { '.' });
                            log.push(if b & 0x10 != 0 { 'A' } else { '.' });
                            log.push_str(".|\n");
                        }
                    }
                    Segment::PowerCycle | Segment::Reset => {
                        log.push_str("|........P|\n");
                    }
                    Segment::Chapter(_) | Segment::Peripheral(_) => {}
                }
            }
            log.push_str("[/Input]\n");
            zip.start_file("Input Log.txt", opts)?;
            zip.write_all(log.as_bytes())?;

            if !self.subtitles.is_empty() {
                let mut subs = String::new();
                for sub in &self.subtitles {
                    let dur = sub.end.saturating_sub(sub.start).max(1);
                    subs.push_str(&format!(
                        "subtitle {} 0 0 {} FFFFFFFF {}\n",
                        sub.start, dur, sub.text
                    ));
                }
                zip.start_file("Subtitles.txt", opts)?;
                zip.write_all(subs.as_bytes())?;
            }
            zip.finish()?;
        }
        Ok(cursor.into_inner())
    }

    pub fn from_bk2_bytes(data: &[u8], default_sync: SyncBlock) -> Option<Movie> {
        use std::io::Read;
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data)).ok()?;

        let mut sync = default_sync;
        sync.rtc_mode = 0;
        sync.allow_opposites = true;
        let mut author = String::new();
        let mut emu_version = String::from("BizHawk");
        let mut rerecords: u64 = 0;
        let mut core_name = String::new();
        let mut equal_length_frames = false;
        let mut bios_explicitly_enabled = false;
        let mut bios_explicitly_disabled = false;
        let mut use_sram = false;

        if let Ok(mut f) = archive.by_name("Header.txt") {
            let mut text = String::new();
            let _ = f.read_to_string(&mut text);
            for line in text.lines() {
                let line = line.trim();
                if let Some((k, v)) = line.split_once(' ') {
                    let v = v.trim();
                    match k {
                        "Platform" => {
                            sync.console_kind = match v {
                                "SGB" | "SNES" => 2,
                                "GBC" => 3,
                                "GBA" => 4,
                                "GB" => 1,
                                _ => sync.console_kind,
                            };
                        }
                        "BoardName" => {
                            if v.eq_ignore_ascii_case("SGB") || v.eq_ignore_ascii_case("SGB2") {
                                sync.console_kind = 2;
                            } else if v.eq_ignore_ascii_case("GBC") || v.eq_ignore_ascii_case("CGB") {
                                sync.console_kind = 3;
                            }
                        }
                        "IsCGBDMGMode" => {
                            if v == "1" || v.eq_ignore_ascii_case("true") {
                                if sync.console_kind != 4 {
                                    sync.console_kind = 3;
                                }
                            }
                        }
                        "GBC_Firmware_World" | "GB_Firmware_World" => {
                            sync.boot_mode = 1;
                            sync.enable_intro = true;
                        }
                        "Core" => core_name = v.to_string(),
                        "Author" => author = v.to_string(),
                        "emuVersion" => emu_version = v.to_string(),
                        "rerecordCount" => rerecords = v.parse().unwrap_or(0),
                        _ => {}
                    }
                }
            }
        }

        if let Ok(mut f) = archive.by_name("SyncSettings.json") {
            let mut text = String::new();
            if f.read_to_string(&mut text).is_ok() {
                let lower = text.to_ascii_lowercase();
                if lower.contains("\"consolemode\"") {
                    if lower.contains("\"dmg\"") || lower.contains("\"consolemode\":1") || lower.contains("\"consolemode\": 1") {
                        sync.console_kind = 1;
                        sync.revision = 1;
                    } else if lower.contains("\"sgb2\"") {
                        sync.console_kind = 2;
                        sync.revision = 5;
                    } else if lower.contains("\"sgb\"") {
                        sync.console_kind = 2;
                    } else if lower.contains("\"cgb\"") || lower.contains("\"gbc\"") || lower.contains("\"consolemode\":2") || lower.contains("\"consolemode\": 2") {
                        sync.console_kind = 3;
                        sync.revision = 9;
                    } else if lower.contains("\"consolemode\":3") || lower.contains("\"consolemode\": 3") || lower.contains("\"agb\"") || lower.contains("\"gba\"") {
                        sync.console_kind = 4;
                        sync.revision = 13;
                    } else if lower.contains("\"auto\"") || lower.contains("\"consolemode\":0") || lower.contains("\"consolemode\": 0") {
                        sync.console_kind = 0;
                    }
                }
                if lower.contains("\"use_sram\":true") || lower.contains("\"use_sram\": true") {
                    use_sram = true;
                } else if lower.contains("\"use_sram\":false") || lower.contains("\"use_sram\": false") {
                    use_sram = false;
                }
                if lower.contains("\"equallengthframes\":true")
                    || lower.contains("\"equallengthframes\": true")
                    || lower.contains("\"framelength\":1")
                    || lower.contains("\"framelength\": 1")
                    || lower.contains("\"framelength\":\"equallengthframes\"")
                    || lower.contains("\"framelength\": \"equallengthframes\"")
                {
                    equal_length_frames = true;
                }
                if (lower.contains("\"gbacgb\":true") || lower.contains("\"gbacgb\": true"))
                    && sync.console_kind == 3
                {
                    sync.console_kind = 4;
                    sync.revision = 13;
                }
                if lower.contains("\"enablebios\":true")
                    || lower.contains("\"enablebios\": true")
                    || lower.contains("\"useofficialbootrom\":true")
                    || lower.contains("\"useofficialbootrom\": true")
                {
                    sync.boot_mode = 1;
                    bios_explicitly_enabled = true;
                } else if lower.contains("\"enablebios\":false")
                    || lower.contains("\"enablebios\": false")
                    || lower.contains("\"useofficialbootrom\":false")
                    || lower.contains("\"useofficialbootrom\": false")
                {
                    sync.boot_mode = 0;
                    sync.enable_intro = false;
                    bios_explicitly_disabled = true;
                }
            }
        }

        if core_name.eq_ignore_ascii_case("Gambatte")
            && !bios_explicitly_enabled
            && !bios_explicitly_disabled
        {
            sync.boot_mode = 0;
            sync.enable_intro = false;
        }

        let mut input_text = String::new();
        {
            let mut f = archive.by_name("Input Log.txt").ok()?;
            f.read_to_string(&mut input_text).ok()?;
        }

        #[derive(Clone, Copy)]
        enum Bk2Col {
            Bit(u8),
            Power,
            Reset,
            Ignore,
        }

        let mut cols = vec![
            Bk2Col::Bit(0x04),
            Bk2Col::Bit(0x08),
            Bk2Col::Bit(0x02),
            Bk2Col::Bit(0x01),
            Bk2Col::Bit(0x80),
            Bk2Col::Bit(0x40),
            Bk2Col::Bit(0x20),
            Bk2Col::Bit(0x10),
            Bk2Col::Power,
        ];

        let mut movie = Movie::new(sync, 0, 0, emu_version);
        movie.author = author;
        movie.rerecords = rerecords;

        let mut in_input = false;
        for raw_line in input_text.lines() {
            let line = raw_line.trim();
            if line == "[Input]" {
                in_input = true;
                continue;
            }
            if line == "[/Input]" {
                break;
            }
            if !in_input {
                continue;
            }
            if let Some(key_str) = line.strip_prefix("LogKey:#") {
                cols = key_str
                    .split('|')
                    .filter(|s| !s.is_empty())
                    .map(|k| {
                        let k = k.trim();
                        let k = k.strip_prefix("P1 ").unwrap_or(k);
                        if k.eq_ignore_ascii_case("Up") {
                            Bk2Col::Bit(0x04)
                        } else if k.eq_ignore_ascii_case("Down") {
                            Bk2Col::Bit(0x08)
                        } else if k.eq_ignore_ascii_case("Left") {
                            Bk2Col::Bit(0x02)
                        } else if k.eq_ignore_ascii_case("Right") {
                            Bk2Col::Bit(0x01)
                        } else if k.eq_ignore_ascii_case("Start") {
                            Bk2Col::Bit(0x80)
                        } else if k.eq_ignore_ascii_case("Select") {
                            Bk2Col::Bit(0x40)
                        } else if k.eq_ignore_ascii_case("B") {
                            Bk2Col::Bit(0x20)
                        } else if k.eq_ignore_ascii_case("A") {
                            Bk2Col::Bit(0x10)
                        } else if k.eq_ignore_ascii_case("Power") {
                            Bk2Col::Power
                        } else if k.eq_ignore_ascii_case("Reset") {
                            Bk2Col::Reset
                        } else {
                            Bk2Col::Ignore
                        }
                    })
                    .collect();
                continue;
            }
            if let Some(inner) = line.strip_prefix('|').and_then(|s| s.strip_suffix('|')) {
                let cleaned: Vec<char> = inner.chars().filter(|&c| c != '|').collect();
                let mut byte = 0u8;
                let mut power = false;
                let mut reset = false;
                for (i, ch) in cleaned.iter().enumerate() {
                    if *ch == '.' || *ch == ' ' {
                        continue;
                    }
                    if let Some(col) = cols.get(i) {
                        match col {
                            Bk2Col::Bit(mask) => byte |= *mask,
                            Bk2Col::Power => power = true,
                            Bk2Col::Reset => reset = true,
                            Bk2Col::Ignore => {}
                        }
                    }
                }
                if power {
                    movie.push_power_cycle();
                } else if reset {
                    movie.push_reset();
                } else {
                    movie.push_input(byte);
                }
            }
        }

        if let Ok(mut f) = archive.by_name("Subtitles.txt") {
            let mut sub_text = String::new();
            if f.read_to_string(&mut sub_text).is_ok() {
                for line in sub_text.lines() {
                    let rest = match line.trim().strip_prefix("subtitle ") {
                        Some(r) => r,
                        None => continue,
                    };
                    let mut parts = rest.splitn(6, ' ');
                    let start: u64 = match parts.next().and_then(|s| s.parse().ok()) {
                        Some(v) => v,
                        None => continue,
                    };
                    let _x = parts.next();
                    let _y = parts.next();
                    let dur: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(60);
                    let _col = parts.next();
                    let text = parts.next().unwrap_or("").trim().to_string();
                    if !text.is_empty() {
                        movie.push_subtitle(start, start + dur, text);
                    }
                }
            }
        }

        let use_gbhawk_timing = core_name.eq_ignore_ascii_case("GBHawk")
            || core_name.eq_ignore_ascii_case("SubGBHawk")
            || equal_length_frames;
        movie.is_bk2 = use_gbhawk_timing;
        movie.is_gambatte_vblank = !use_gbhawk_timing && core_name.eq_ignore_ascii_case("Gambatte");
        movie.skip_disk_sram = !use_sram;
        movie.input_delay = 0;
        movie.boot_combo = 0;

        Some(movie)
    }

    pub fn from_vbm_bytes(data: &[u8], default_sync: SyncBlock) -> Option<Movie> {
        if data.len() < 0x100 || &data[0..4] != b"VBM\x1A" {
            return None;
        }
        fn u32le(data: &[u8], off: usize) -> u32 {
            u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
        }
        if u32le(data, 0x04) != 1 {
            return None;
        }
        let declared_frames = u32le(data, 0x0C) as usize;
        let rerecords = u32le(data, 0x10) as u64;
        let start_flags = data[0x14];
        let controller_flags = data[0x15];
        let system_flags = data[0x16];
        let emu_options = data[0x17];
        if start_flags & 0x03 == 0x03 {
            return None;
        }
        let system_bits = system_flags & 0x07;
        if system_bits.count_ones() > 1 || system_bits & 0x01 != 0 {
            return None;
        }
        let console_kind = if system_bits & 0x02 != 0 {
            3
        } else if system_bits & 0x04 != 0 {
            2
        } else {
            1
        };
        let save_off = u32le(data, 0x38) as usize;
        let ctrl_off = u32le(data, 0x3C) as usize;
        if ctrl_off < 0x100 || ctrl_off > data.len() {
            return None;
        }
        if save_off != 0 && (save_off < 0x100 || save_off >= ctrl_off) {
            return None;
        }
        let mut controllers: Vec<usize> = (0..4)
            .filter(|&port| controller_flags & (1 << port) != 0)
            .collect();
        if controllers.is_empty() {
            controllers.push(0);
        }
        fn info_text(data: &[u8], begin: usize, end: usize) -> String {
            let slice = &data[begin..end];
            let stop = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
            String::from_utf8_lossy(&slice[..stop]).trim().to_string()
        }
        let author = info_text(data, 0x40, 0x80);
        let mut sync = default_sync;
        sync.console_kind = console_kind;
        sync.rtc_mode = 0;
        sync.allow_opposites = true;
        sync.boot_mode = 0;
        sync.enable_intro = false;
        let mut movie = Movie::new(sync, 0, 0, "VBA".to_string());
        movie.author = author;
        movie.rerecords = rerecords;
        movie.input_delay = if emu_options & 0x08 != 0 { 1 } else { 0 };
        movie.vbm_savestate_start = start_flags & 0x01 != 0;
        movie.skip_disk_sram = movie.vbm_savestate_start;
        if start_flags & 0x02 != 0 && save_off != 0 {
            movie.embedded_sram = data[save_off..ctrl_off].to_vec();
        }
        let frame_size = controllers.len() * 2;
        let available = (data.len() - ctrl_off) / frame_size;
        if available == 0 {
            return None;
        }
        let frames = if declared_frames > 0 {
            declared_frames.min(available)
        } else {
            available
        };
        fn word_to_pad(word: u16) -> u8 {
            let mut byte = 0u8;
            if word & 0x0001 != 0 { byte |= 0x10; }
            if word & 0x0002 != 0 { byte |= 0x20; }
            if word & 0x0004 != 0 { byte |= 0x40; }
            if word & 0x0008 != 0 { byte |= 0x80; }
            if word & 0x0010 != 0 { byte |= 0x01; }
            if word & 0x0020 != 0 { byte |= 0x02; }
            if word & 0x0040 != 0 { byte |= 0x04; }
            if word & 0x0080 != 0 { byte |= 0x08; }
            byte
        }
        let mut input_frame: u64 = 0;
        for frame in 0..frames {
            let base = ctrl_off + frame * frame_size;
            let mut p1_byte = 0u8;
            let mut reset = false;
            let mut extra = [0u8; 3];
            for (slot, &port) in controllers.iter().enumerate() {
                let word = u16::from_le_bytes([
                    data[base + slot * 2],
                    data[base + slot * 2 + 1],
                ]);
                if port == 0 {
                    p1_byte = word_to_pad(word);
                    reset = word & 0x0C00 != 0;
                } else {
                    extra[port - 1] = word_to_pad(word);
                }
            }
            if reset {
                movie.push_reset();
            } else {
                movie.push_input(p1_byte);
                if extra != [0, 0, 0] {
                    movie.set_extra_input(input_frame, extra);
                }
                input_frame += 1;
            }
        }
        Some(movie)
    }

    pub fn to_vbm_bytes(&self) -> Vec<u8> {
        fn pad_to_word(byte: u8) -> u16 {
            let mut word = 0u16;
            if byte & 0x10 != 0 { word |= 0x0001; }
            if byte & 0x20 != 0 { word |= 0x0002; }
            if byte & 0x40 != 0 { word |= 0x0004; }
            if byte & 0x80 != 0 { word |= 0x0008; }
            if byte & 0x01 != 0 { word |= 0x0010; }
            if byte & 0x02 != 0 { word |= 0x0020; }
            if byte & 0x04 != 0 { word |= 0x0040; }
            if byte & 0x08 != 0 { word |= 0x0080; }
            word
        }
        let use_sram = !self.embedded_sram.is_empty();
        let max_extra_port = self
            .extra_inputs
            .iter()
            .flat_map(|(_, ports)| ports.iter().enumerate().filter(|(_, v)| **v != 0).map(|(i, _)| i + 1))
            .max()
            .unwrap_or(0);
        let num_controllers = max_extra_port + 1;
        let mut records: Vec<[u16; 4]> = Vec::new();
        let mut input_frame: u64 = 0;
        for seg in &self.segments {
            match seg {
                Segment::Inputs(bytes) => {
                    for &byte in bytes {
                        let mut words = [0u16; 4];
                        words[0] = pad_to_word(byte);
                        let extra = self.extra_input_at(input_frame);
                        for port in 1..num_controllers {
                            words[port] = pad_to_word(extra[port - 1]);
                        }
                        records.push(words);
                        input_frame += 1;
                    }
                }
                Segment::Reset | Segment::PowerCycle => {
                    let mut words = [0u16; 4];
                    words[0] = 0x0800;
                    records.push(words);
                }
                Segment::Chapter(_) | Segment::Peripheral(_) => {}
            }
        }
        let frames = records.len() as u32;
        let mut out = vec![0u8; 0x100];
        out[0..4].copy_from_slice(b"VBM\x1A");
        out[0x04..0x08].copy_from_slice(&1u32.to_le_bytes());
        let uid = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()) as u32;
        out[0x08..0x0C].copy_from_slice(&uid.to_le_bytes());
        out[0x0C..0x10].copy_from_slice(&frames.to_le_bytes());
        out[0x10..0x14].copy_from_slice(&(self.rerecords as u32).to_le_bytes());
        out[0x14] = if use_sram { 0x02 } else { 0 };
        out[0x15] = (1u8 << num_controllers) - 1;
        out[0x16] = match self.sync.console_kind {
            2 => 0x04,
            3 => 0x02,
            4 => 0x01,
            _ => 0,
        };
        let mut emu_options = 0x40u8;
        if self.sync.rtc_mode == 0 {
            emu_options |= 0x04;
        }
        if self.input_delay > 0 {
            emu_options |= 0x08;
        }
        out[0x17] = emu_options;
        out[0x30] = 1;
        let save_off: u32 = if use_sram { 0x100 } else { 0 };
        let ctrl_off: u32 = 0x100 + if use_sram { self.embedded_sram.len() as u32 } else { 0 };
        out[0x38..0x3C].copy_from_slice(&save_off.to_le_bytes());
        out[0x3C..0x40].copy_from_slice(&ctrl_off.to_le_bytes());
        let author_bytes = self.author.as_bytes();
        let author_len = author_bytes.len().min(63);
        out[0x40..0x40 + author_len].copy_from_slice(&author_bytes[..author_len]);
        if use_sram {
            out.extend_from_slice(&self.embedded_sram);
        }
        for words in &records {
            for &word in words.iter().take(num_controllers) {
                out.extend_from_slice(&word.to_le_bytes());
            }
        }
        out
    }
}
