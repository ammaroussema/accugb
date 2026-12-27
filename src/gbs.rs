// gbs player!!
use crate::apu::HighPassMode;
use crate::bus::MemoryBus;
use crate::cartridge::Cartridge;
use crate::cpu::Cpu;

const SENTINEL_PC: u16 = 0xFF00;
const INIT_CYCLE_LIMIT: u64 = 2_000_000;

#[derive(Debug, Clone)]
pub struct GbsHeader {
    pub version: u8,
    pub song_count: u8,
    pub first_song: u8,
    pub load_address: u16,
    pub init_address: u16,
    pub play_address: u16,
    pub stack_pointer: u16,
    pub tma: u8,
    pub tac: u8,
    pub title: String,
    pub author: String,
    pub copyright: String,
}

#[derive(Debug, Clone)]
pub struct GbsFile {
    pub header: GbsHeader,
    pub rom: Vec<u8>,
}

fn decode_header_str(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

impl GbsFile {
    pub fn parse(data: &[u8]) -> Result<Self, String> {
        if data.len() < 0x70 || &data[0..3] != b"GBS" {
            return Err("Not a valid GBS file.".to_string());
        }
        let version = data[0x03];
        let song_count = data[0x04].max(1);
        let first_song = data[0x05].clamp(1, song_count);
        let load_address = u16::from_le_bytes([data[0x06], data[0x07]]);
        let init_address = u16::from_le_bytes([data[0x08], data[0x09]]);
        let play_address = u16::from_le_bytes([data[0x0A], data[0x0B]]);
        let stack_pointer = u16::from_le_bytes([data[0x0C], data[0x0D]]);
        let tma = data[0x0E];
        let tac = data[0x0F];
        let title = decode_header_str(&data[0x10..0x30]);
        let author = decode_header_str(&data[0x30..0x50]);
        let copyright = decode_header_str(&data[0x50..0x70]);

        let payload = &data[0x70..];
        let base = load_address as usize;
        let min_len = (base + payload.len()).max(0x8000);
        let padded_len = (min_len + 0x3FFF) & !0x3FFF;
        let mut rom = vec![0xFFu8; padded_len];
        rom[base..base + payload.len()].copy_from_slice(payload);

        if load_address >= 0x40 {
            for vec_addr in [0x00u16, 0x08, 0x10, 0x18, 0x20, 0x28, 0x30, 0x38] {
                let target = load_address.wrapping_add(vec_addr).to_le_bytes();
                let idx = vec_addr as usize;
                rom[idx] = 0xC3;
                rom[idx + 1] = target[0];
                rom[idx + 2] = target[1];
            }
        }
        if load_address > 0x60 {
            for irq_addr in [0x40usize, 0x48, 0x50, 0x58, 0x60] {
                rom[irq_addr] = 0xD9;
            }
        }

        Ok(Self {
            header: GbsHeader {
                version,
                song_count,
                first_song,
                load_address,
                init_address,
                play_address,
                stack_pointer,
                tma,
                tac,
                title,
                author,
                copyright,
            },
            rom,
        })
    }
}

pub struct GbsPlayer {
    pub file: GbsFile,
    pub cpu: Cpu,
    pub bus: MemoryBus,
    pub current_song: u8,
    pub playing: bool,
    pub elapsed_frames: u64,
    sample_rate: u64,
    hp_mode: HighPassMode,
    interference_volume: f32,
    in_play: bool,
}

impl GbsPlayer {
    pub fn new(
        file: GbsFile,
        sample_rate: u64,
        hp_mode: HighPassMode,
        interference_volume: f32,
    ) -> Self {
        let first_song = file.header.first_song;
        let is_cgb = (file.header.tac & 0x80) != 0;
        let cart = Cartridge::from_gbs_rom(file.rom.clone());
        let bus = MemoryBus::new_with_model_and_boot_joypad(
            cart, None, is_cgb, None, false, false, false, false, false, false,
        );
        let cpu = if is_cgb {
            Cpu::new_cgb_post_boot()
        } else {
            Cpu::new_dmg_post_boot()
        };
        let mut player = Self {
            file,
            cpu,
            bus,
            current_song: first_song,
            playing: true,
            elapsed_frames: 0,
            sample_rate,
            hp_mode,
            interference_volume,
            in_play: false,
        };
        player.select_song(first_song);
        player
    }

    pub fn select_song(&mut self, song: u8) {
        let song = song.clamp(1, self.file.header.song_count);
        self.current_song = song;
        let is_cgb = (self.file.header.tac & 0x80) != 0;
        let cart = Cartridge::from_gbs_rom(self.file.rom.clone());
        let mut bus = MemoryBus::new_with_model_and_boot_joypad(
            cart, None, is_cgb, None, false, false, false, false, false, false,
        );
        bus.set_apu_sample_rate(self.sample_rate);
        bus.set_apu_highpass_mode(self.hp_mode);
        bus.set_apu_interference_volume(self.interference_volume);
        if is_cgb {
            bus.set_double_speed(true);
        }

        bus.gbs_write(0xFF26, 0x00);
        bus.gbs_write(0xFF26, 0x80);
        bus.gbs_write(0xFF24, 0x77);
        bus.gbs_write(0xFF25, 0xFF);
        bus.gbs_write(0xFF06, self.file.header.tma);
        bus.gbs_write(0xFF07, self.file.header.tac & 0x07);

        let mut cpu = if is_cgb {
            Cpu::new_cgb_post_boot()
        } else {
            Cpu::new_dmg_post_boot()
        };
        cpu.a = song.saturating_sub(1);
        cpu.ime = false;
        cpu.ime_scheduled = false;
        cpu.halted = false;
        cpu.stopped = false;
        cpu.sp = self.file.header.stack_pointer;
        Self::push_sentinel(&mut cpu, &mut bus);
        cpu.pc = self.file.header.init_address;

        let start = bus.m_cycles();
        while cpu.pc != SENTINEL_PC && bus.m_cycles().saturating_sub(start) < INIT_CYCLE_LIMIT {
            cpu.step(&mut bus);
        }
        let _ = bus.take_audio_samples();

        self.cpu = cpu;
        self.bus = bus;
        self.elapsed_frames = 0;
        self.in_play = false;
    }

    pub fn next_song(&mut self) {
        let next = if self.current_song >= self.file.header.song_count {
            1
        } else {
            self.current_song + 1
        };
        self.select_song(next);
    }

    pub fn prev_song(&mut self) {
        let prev = if self.current_song <= 1 {
            self.file.header.song_count
        } else {
            self.current_song - 1
        };
        self.select_song(prev);
    }

    pub fn set_sample_rate(&mut self, sample_rate: u64) {
        self.sample_rate = sample_rate;
        self.bus.set_apu_sample_rate(sample_rate);
    }

    pub fn set_highpass_mode(&mut self, mode: HighPassMode) {
        self.hp_mode = mode;
        self.bus.set_apu_highpass_mode(mode);
    }

    pub fn set_interference_volume(&mut self, volume: f32) {
        self.interference_volume = volume;
        self.bus.set_apu_interference_volume(volume);
    }

    pub fn take_audio_samples(&mut self) -> Vec<f32> {
        self.bus.take_audio_samples()
    }

    pub fn elapsed_seconds(&self) -> f64 {
        self.elapsed_frames as f64 / 59.7275
    }

    fn push_sentinel(cpu: &mut Cpu, bus: &mut MemoryBus) {
        let [lo, hi] = SENTINEL_PC.to_le_bytes();
        cpu.sp = cpu.sp.wrapping_sub(1);
        bus.gbs_write(cpu.sp, hi);
        cpu.sp = cpu.sp.wrapping_sub(1);
        bus.gbs_write(cpu.sp, lo);
    }

    fn call_play(&mut self) {
        if self.in_play {
            return;
        }
        Self::push_sentinel(&mut self.cpu, &mut self.bus);
        self.cpu.pc = self.file.header.play_address;
        self.cpu.halted = false;
        self.in_play = true;
    }

    pub fn step_frame(&mut self) {
        if !self.playing {
            return;
        }
        let frame_m_cycles: u64 = if self.bus.is_double_speed() {
            35_112
        } else {
            17_556
        };
        let timer_mode = (self.file.header.tac & 0x04) != 0;
        if !timer_mode {
            self.call_play();
        }

        let mut elapsed: u64 = 0;
        while elapsed < frame_m_cycles {
            if timer_mode && (self.bus.gbs_read(0xFF0F) & 0x04) != 0 {
                let if_val = self.bus.gbs_read(0xFF0F);
                self.bus.gbs_write(0xFF0F, if_val & !0x04);
                self.call_play();
            }

            if self.in_play {
                let before = self.bus.m_cycles();
                self.cpu.step(&mut self.bus);
                let delta = self.bus.m_cycles().saturating_sub(before).max(1);
                elapsed += delta;
                if self.cpu.pc == SENTINEL_PC {
                    self.in_play = false;
                }
            } else {
                self.bus.tick_m_cycle();
                self.bus.flush_pending_cycles();
                elapsed += 1;
            }
        }
        self.elapsed_frames += 1;
    }
}
