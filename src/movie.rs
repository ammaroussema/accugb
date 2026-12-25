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
        })
    }
}
