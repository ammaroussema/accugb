// video output!
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// frame blending modes!
pub enum FrameBlend {
    Off,
    Simple,
    Dmg,
    Gbc,
    AutoLcd,
    Mgb,
    DmgPanel,
    Ghosting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LcdGrid {
    Off,
    Subtle,
    Strong,
    DmgMatrix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderPreset {
    Off,
    DotMatrixGlow,
    GbcSubpixel,
    CrtScanlines,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegerScale {
    Auto,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bezel {
    Off,
    Minimal,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelAspect {
    Ratio1To1,
    Ratio8To7,
    Ratio3To2,
}

impl PixelAspect {
    pub fn multiplier(&self) -> f32 {
        match self {
            Self::Ratio1To1 => 1.0,
            Self::Ratio8To7 => 8.0 / 7.0,
            Self::Ratio3To2 => 1.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GbcLcdColors {
    Uncorrected,
    Bgb15,
    Bgb16,
    Gbc,
    CustomLut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderSource {
    BuiltIn,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GbColors {
    Bgb03,
    Bgb,
    Monochrome,
    NoGmb,
    GbLight,
    GbKiosk,
    KiGb,
    Yellow,
    Red,
    Blue,
    GreysContrast,
    Dmg,
    Mgb,
    Custom,
}

pub const DMG_PALETTE: [u32; 4] = [0x00E0_F8D0, 0x0088_C070, 0x0034_6856, 0x0008_1820];

pub fn gb_palette(mode: GbColors, custom: Option<[u32; 4]>) -> [u32; 4] {
    match mode {
        GbColors::Bgb03 => [0x0078_A93B, 0x005D_964E, 0x0046_8359, 0x0038_6E56],
        GbColors::Bgb => [0x009B_BC0F, 0x008B_AC0F, 0x0030_6230, 0x000F_380F],
        GbColors::Monochrome => [0x00FF_FFFF, 0x00C6_C6C6, 0x008A_8A8A, 0x004A_4A4A],
        GbColors::NoGmb => [0x00C8_C8A8, 0x00A0_A088, 0x0070_7058, 0x0038_3830],
        GbColors::GbLight => [0x00DC_E8BE, 0x00AA_BE96, 0x006E_8269, 0x003C_4B3C],
        GbColors::GbKiosk => [0x00E6_F5B4, 0x0096_C878, 0x0050_8C5A, 0x0014_281E],
        GbColors::KiGb => [0x0080_A040, 0x0060_9048, 0x0040_6030, 0x0018_2818],
        GbColors::Yellow => [0x00FA_F0AA, 0x00E6_D26E, 0x00BE_AA46, 0x0078_682A],
        GbColors::Red => [0x00F8_C8B0, 0x00E0_8A6E, 0x00B0_503C, 0x0058_2018],
        GbColors::Blue => [0x00B8_D8F8, 0x007A_A8E0, 0x0040_68B0, 0x0018_2848],
        GbColors::GreysContrast => [0x00FF_FFFF, 0x00C0_C0C0, 0x0060_6060, 0x0000_0000],
        GbColors::Dmg => DMG_PALETTE,
        GbColors::Mgb => [0x00B7_B7B7, 0x008C_8C8C, 0x0058_5858, 0x0028_2828],
        GbColors::Custom => custom.unwrap_or(DMG_PALETTE),
    }
}

pub fn parse_gb_custom_palette(data: &[u8]) -> Option<[u32; 4]> {
    let text = String::from_utf8_lossy(data);
    let mut values = Vec::new();
    for token in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        let token = token.trim().trim_start_matches('#');
        let token = token.strip_prefix("0x").unwrap_or(token);
        if token.len() == 6 {
            if let Ok(v) = u32::from_str_radix(token, 16) {
                values.push(v);
            }
        }
        if values.len() == 4 {
            break;
        }
    }
    if values.len() == 4 {
        return Some([values[0], values[1], values[2], values[3]]);
    }
    if data.len() >= 12 {
        let mut palette = [0u32; 4];
        for i in 0..4 {
            palette[i] = ((data[i * 3] as u32) << 16)
                | ((data[i * 3 + 1] as u32) << 8)
                | data[i * 3 + 2] as u32;
        }
        return Some(palette);
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_gb_custom_palette(path: &str) -> Option<[u32; 4]> {
    if path.is_empty() {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    parse_gb_custom_palette(&data)
}

pub fn expand5(v: u16) -> u8 {
    ((v << 3) | (v >> 2)) as u8
}

// rgb555 color correction and blending
pub fn correct_rgb555(px: u16, mode: GbcLcdColors, lut: Option<&[[u8; 3]]>) -> [u8; 3] {
    let raw = [
        expand5(px & 0x1F),
        expand5((px >> 5) & 0x1F),
        expand5((px >> 10) & 0x1F),
    ];
    match mode {
        GbcLcdColors::Uncorrected => raw,
        GbcLcdColors::CustomLut => lut
            .and_then(|table| table.get((px & 0x7FFF) as usize).copied())
            .unwrap_or(raw),
        GbcLcdColors::Bgb15 => correct_gamma(raw, 1.5, 1.0),
        GbcLcdColors::Bgb16 => correct_gamma(raw, 1.6, 0.92),
        GbcLcdColors::Gbc => {
            let powered = correct_gamma(raw, 1.8, 1.0);
            let luma = 0.2126 * powered[0] as f32 + 0.7152 * powered[1] as f32 + 0.0722 * powered[2] as f32;
            [
                (powered[0] as f32 * 0.85 + luma * 0.15).round().clamp(0.0, 255.0) as u8,
                (powered[1] as f32 * 0.85 + luma * 0.15).round().clamp(0.0, 255.0) as u8,
                (powered[2] as f32 * 0.85 + luma * 0.15).round().clamp(0.0, 255.0) as u8,
            ]
        }
    }
}

fn correct_gamma(raw: [u8; 3], exponent: f32, blue_scale: f32) -> [u8; 3] {
    let mut out = [0u8; 3];
    for i in 0..3 {
        let mut c = raw[i] as f32 / 255.0;
        if i == 2 {
            c *= blue_scale;
        }
        out[i] = (c.powf(exponent) * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    out
}

pub fn parse_gbc_lut(data: &[u8]) -> Option<Vec<[u8; 3]>> {
    if data.len() == 32768 * 2 {
        let mut lut = vec![[0u8; 3]; 32768];
        for (i, entry) in lut.iter_mut().enumerate() {
            let px = u16::from_le_bytes([data[i * 2], data[i * 2 + 1]]);
            *entry = [
                expand5(px & 0x1F),
                expand5((px >> 5) & 0x1F),
                expand5((px >> 10) & 0x1F),
            ];
        }
        Some(lut)
    } else if data.len() == 32768 * 3 {
        let mut lut = vec![[0u8; 3]; 32768];
        for (i, entry) in lut.iter_mut().enumerate() {
            entry.copy_from_slice(&data[i * 3..i * 3 + 3]);
        }
        Some(lut)
    } else if data.len() == 32768 * 4 {
        let mut lut = vec![[0u8; 3]; 32768];
        for (i, entry) in lut.iter_mut().enumerate() {
            entry.copy_from_slice(&data[i * 4..i * 4 + 3]);
        }
        Some(lut)
    } else {
        None
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_gbc_lut(path: &str) -> Option<Vec<[u8; 3]>> {
    if path.is_empty() {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    parse_gbc_lut(&data)
}

pub fn apply_blend(state: &mut Vec<f32>, ready: &mut bool, rgba: &mut [u8], mode: FrameBlend) {
    let pixels = rgba.len() / 4;
    if state.len() != pixels * 3 {
        state.clear();
        state.resize(pixels * 3, 0.0);
        *ready = false;
    }
    if mode == FrameBlend::Off {
        *ready = false;
        return;
    }
    if !*ready {
        for (i, px) in rgba.chunks_exact_mut(4).enumerate() {
            state[i * 3] = px[0] as f32;
            state[i * 3 + 1] = px[1] as f32;
            state[i * 3 + 2] = px[2] as f32;
        }
        *ready = true;
        return;
    }
    match mode {
        FrameBlend::Off => {}
        FrameBlend::AutoLcd => {
            for (i, px) in rgba.chunks_exact_mut(4).enumerate() {
                state[i * 3] = px[0] as f32;
                state[i * 3 + 1] = px[1] as f32;
                state[i * 3 + 2] = px[2] as f32;
            }
        }
        FrameBlend::Simple => {
            for (i, px) in rgba.chunks_exact_mut(4).enumerate() {
                for c in 0..3 {
                    let target = px[c] as f32;
                    px[c] = ((state[i * 3 + c] + target) * 0.5).round().clamp(0.0, 255.0) as u8;
                    state[i * 3 + c] = target;
                }
            }
        }
        FrameBlend::Ghosting => {
            for (i, px) in rgba.chunks_exact_mut(4).enumerate() {
                let x = i % 160.max(1);
                for c in 0..3 {
                    let target = px[c] as f32;
                    let prev = state[i * 3 + c];
                    let (alpha, dir) = if target > prev { (0.30, 0.15) } else { (0.55, 0.35) };
                    let mut out = prev + (target - prev) * alpha;
                    if x > 0 {
                        out = (out + state[(i - 1) * 3 + c] * dir) / (1.0 + dir);
                    }
                    state[i * 3 + c] = out;
                    px[c] = out.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        FrameBlend::Dmg | FrameBlend::Mgb | FrameBlend::Gbc | FrameBlend::DmgPanel => {
            let (rise, fall) = match mode {
                FrameBlend::Dmg => (0.32, 0.48),
                FrameBlend::Mgb => (0.52, 0.66),
                FrameBlend::DmgPanel => (0.16, 0.30),
                _ => (0.72, 0.82),
            };
            for (i, px) in rgba.chunks_exact_mut(4).enumerate() {
                for c in 0..3 {
                    let target = px[c] as f32;
                    let prev = state[i * 3 + c];
                    let alpha = if target > prev { rise } else { fall };
                    let out = prev + (target - prev) * alpha;
                    state[i * 3 + c] = out;
                    px[c] = out.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

pub fn apply_sharpen(rgba: &mut [u8], width: usize, height: usize, amount: f32) {
    if amount <= 0.0 || width < 3 || height < 3 {
        return;
    }
    let src: Vec<u8> = rgba.to_vec();
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let idx = (y * width + x) * 4;
            for c in 0..3 {
                let center = src[idx + c] as f32;
                let neighbors = (src[idx - 4 + c] as f32
                    + src[idx + 4 + c] as f32
                    + src[idx - width * 4 + c] as f32
                    + src[idx + width * 4 + c] as f32)
                    / 4.0;
                rgba[idx + c] =
                    (center + (center - neighbors) * amount).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

pub fn posterize_to_gb(
    rgba: &mut [u8],
    width: usize,
    palette: [u32; 4],
    region: Option<(usize, usize, usize, usize)>,
) {
    let lums: [f32; 4] = palette.map(|c| {
        0.2126 * ((c >> 16) & 0xFF) as f32
            + 0.7152 * ((c >> 8) & 0xFF) as f32
            + 0.0722 * (c & 0xFF) as f32
    });
    let (x0, y0, w, h) = region.unwrap_or((0, 0, width, rgba.len() / 4 / width.max(1)));
    for y in y0..(y0 + h).min(rgba.len() / 4 / width.max(1)) {
        for x in x0..(x0 + w).min(width) {
            let idx = (y * width + x) * 4;
            if idx + 2 >= rgba.len() {
                continue;
            }
            let lum = 0.2126 * rgba[idx] as f32
                + 0.7152 * rgba[idx + 1] as f32
                + 0.0722 * rgba[idx + 2] as f32;
            let mut best = 0usize;
            let mut best_diff = f32::MAX;
            for (i, entry) in lums.iter().enumerate() {
                let diff = (lum - entry).abs();
                if diff < best_diff {
                    best_diff = diff;
                    best = i;
                }
            }
            let c = palette[best];
            rgba[idx] = (c >> 16) as u8;
            rgba[idx + 1] = (c >> 8) as u8;
            rgba[idx + 2] = (c & 0xFF) as u8;
        }
    }
}

pub fn load_custom_border(directory: &str, title: &str) -> Option<Vec<u8>> {
    if directory.is_empty() || title.trim().is_empty() {
        return None;
    }
    let trimmed = title.trim();
    let underscored = trimmed.replace(' ', "_");
    let stems = [trimmed.to_owned(), underscored];
    for stem in &stems {
        for ext in ["png", "jpg", "jpeg", "bmp"] {
            let path = Path::new(directory).join(format!("{}.{}", stem, ext));
            if let Ok(img) = image::open(&path) {
                let resized = img.resize_exact(256, 224, image::imageops::FilterType::Triangle);
                return Some(resized.to_rgba8().into_raw());
            }
        }
    }
    None
}
