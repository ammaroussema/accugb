// the cartridges and their memory bank controllers!
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// the supported mbc types!
pub enum MbcType {
    RomOnly,
    Mbc1,
    Mbc2,
    Mbc3,
    Mbc5,
    Mbc6,
    Mbc7,
    Mmm01,
    M161,
    HuC1,
    HuC3,
    Ems,
    WisdomTree,
    PocketCam,
    Tama5,
}

#[derive(Debug, Clone)]
pub struct Cartridge {
    rom: Vec<u8>,
    ram: Vec<u8>,
    mbc: MbcType,
    mbc1_multicart: bool,
    rom_banks: usize,
    ram_banks: usize,
    ram_enabled: bool,
    pub last_read_open_bus: std::cell::Cell<bool>,
    rom_bank_low: u16,
    rom_bank_high: u8,
    ram_bank: u8,
    banking_mode: u8,
    has_rtc: bool,
    has_rumble: bool,
    rumble_on: bool,
    light_level: u8,
    mbc30: bool,
    mbc7_secondary_enable: bool,
    mbc7_latch_ready: bool,
    mbc7_x_latch: u16,
    mbc7_y_latch: u16,
    accel_x: f32,
    accel_y: f32,
    eeprom_cs: bool,
    eeprom_di: bool,
    eeprom_clk: bool,
    eeprom_do: bool,
    eeprom_command: u16,
    eeprom_read_bits: u16,
    eeprom_argument_bits_left: u8,
    eeprom_write_enabled: bool,
    mbc6_bank_a: u8,
    mbc6_bank_b: u8,
    mbc6_flash_a: bool,
    mbc6_flash_b: bool,
    mbc6_ram_bank_a: u8,
    mbc6_ram_bank_b: u8,
    flash_enabled: bool,
    flash_write_enable: bool,
    flash: Vec<u8>,
    flash_hidden: Vec<u8>,
    flash_sector0_protected: bool,
    flash_unlock_step: u8,
    flash_stage: u8,
    flash_mode: u8,
    program_base: usize,
    program_buf: [u8; 128],
    program_last: usize,
    program_written: bool,
    program_hidden: bool,
    mmm01_mapped: bool,
    mmm01_rom_bank_low: u8,
    mmm01_rom_bank_mid: u8,
    mmm01_rom_bank_high: u8,
    mmm01_rom_bank_mask: u8,
    mmm01_ram_bank_low: u8,
    mmm01_ram_bank_high: u8,
    mmm01_ram_bank_mask: u8,
    mmm01_mode: bool,
    mmm01_multiplex: bool,
    mmm01_mode_disable: bool,
    m161_bank: u8,
    m161_latched: bool,
    ir_mode: bool,
    ir_input: bool,
    ir_transmitter: bool,
    huc3_mode: u8,
    huc3_mailbox_cmd: u8,
    huc3_mailbox_arg: u8,
    huc3_response: u8,
    huc3_access_index: u8,
    huc3_rtc_mem: [u8; 256],
    huc3_minutes_total: u64,
    huc3_prescaler: u32,
    huc3_last_ext_cmd: u8,
    huc3_tone_on: bool,
    ems_configure: bool,
    ems_latch2000: u8,
    ems_or_mask: u8,
    wisdom_bank: u8,
    cam_regs_mapped: bool,
    cam_regs: [u8; 128],
    cam_busy: bool,
    cam_clocks_left: u32,
    camera_frame: Option<Vec<u8>>,
    tama5_unlocked: bool,
    tama5_reg_select: u8,
    tama5_data_in_lo: u8,
    tama5_data_in_hi: u8,
    tama5_data_out_lo: u8,
    tama5_data_out_hi: u8,
    tama5_cmd_hi: u8,
    tama5_cmd_lo: u8,
    tama5_bank_lo: u8,
    tama5_bank_hi: u8,
    tama5_pages: [[u8; 13]; 4],
    tama5_page_reg: u8,
    t5_sec: u8,
    t5_min: u8,
    t5_hour: u8,
    t5_weekday: u8,
    t5_day: u8,
    t5_month: u8,
    t5_year: u8,
    t5_prescaler: u32,
    rtc_seconds: u8,
    rtc_minutes: u8,
    rtc_hours: u8,
    rtc_day: u16,
    rtc_halt: bool,
    rtc_day_carry: bool,
    rtc_latched: [u8; 5],
    rtc_latch_armed: bool,
    rtc_subsecond_t: u16,
    rtc_prescaler: u16,
    rtc_sync_to_system: bool,
    ram_dirty: bool,
}

impl Cartridge {
    // rom info parsing!
    pub fn from_rom(mut rom: Vec<u8>) -> Self {
        if rom.len() < 0x8000 {
            rom.resize(0x8000, 0xFF);
        }

        let cart_type = rom.get(0x0147).copied().unwrap_or(0x00);
        let mbc = match cart_type {
            0x00 | 0x08 | 0x09 => MbcType::RomOnly,
            0x01..=0x03 => MbcType::Mbc1,
            0x05 | 0x06 => MbcType::Mbc2,
            0x0B..=0x0D => MbcType::Mmm01,
            0x0F..=0x13 => MbcType::Mbc3,
            0x19..=0x1E => MbcType::Mbc5,
            0x20 => MbcType::Mbc6,
            0x22 => MbcType::Mbc7,
            0xFC => MbcType::PocketCam,
            0xFD => MbcType::Tama5,
            0xFE => MbcType::HuC3,
            0xFF => MbcType::HuC1,
            _ => MbcType::Mbc1,
        };
        let mbc = if cart_type == 0x00 && rom.len() == 0x40000 {
            MbcType::M161
        } else {
            mbc
        };
        let mut title_end = 0x144;
        while title_end > 0x134 && rom[title_end - 1] == 0 {
            title_end -= 1;
        }
        let header_title = &rom[0x134..title_end];
        let ems_detected = header_title == b"EMSMENU"
            || header_title == b"GB16M"
            || (cart_type == 0x1B && rom[0x014A] == 0xE1);
        let mbc = if ems_detected { MbcType::Ems } else { mbc };
        let wisdom_title = &rom[0x134..0x13F];
        let wisdom_magic = rom.len() > 0x8000
            && ((wisdom_title[..6] == *b"WISDOM"
                && (wisdom_title[6] == 0x20 || wisdom_title[6] == 0x00)
                && wisdom_title[7..11] == *b"TREE"
                && cart_type == 0x00
                && rom[0x0148] == 0x00)
                || (cart_type == 0xC0 && rom[0x014A] == 0xD1));
        let wisdom_scan = rom[0x134..0x14C].iter().all(|&b| b == 0)
            && rom[0x014D] == 0xE7
            && rom.windows(6).enumerate().any(|(i, w)| {
                i >= 0x300 && i + 11 <= rom.len() && w == b"WISDOM" && rom[i + 7..i + 11] == *b"TREE"
            });
        let mbc = if wisdom_magic || wisdom_scan {
            MbcType::WisdomTree
        } else {
            mbc
        };

        let rom_banks = (rom.len() / 0x4000).max(2);

        let ram_size = if mbc == MbcType::Mbc2 {
            512
        } else {
            match rom.get(0x0149).copied().unwrap_or(0x00) {
                0x01 => 0x800,
                0x02 => 0x2000,
                0x03 => 0x8000,
                0x04 => 0x20000,
                0x05 => 0x10000,
                _ => 0,
            }
        };

        let ram_size = if ram_size == 0
            && matches!(
                cart_type,
                0x02 | 0x03 | 0x08 | 0x09 | 0x0C | 0x0D | 0x10 | 0x12 | 0x13 | 0x1A | 0x1B | 0x1D
                    | 0x1E | 0xFF
            )
        {
            0x2000
        } else {
            ram_size
        };
        let ram_size = if mbc == MbcType::Mbc7 {
            0x100
        } else if mbc == MbcType::Tama5 {
            32
        } else if mbc == MbcType::Mbc6 && ram_size == 0 {
            0x2000
        } else {
            ram_size
        };

        let ram_banks = if ram_size == 0 {
            0
        } else {
            (ram_size / 0x2000).max(1)
        };

        let mbc1_multicart = mbc == MbcType::Mbc1
            && rom.len() >= 0x44000
            && rom[0x0104..0x0134] == rom[0x40104..0x40134];

        let has_rtc = matches!(cart_type, 0x0F | 0x10);
        let (rtc_seconds, rtc_minutes, rtc_hours, rtc_day) = if has_rtc {
            rtc_seed_from_epoch(rtc_epoch_seconds())
        } else {
            (0, 0, 0, 0)
        };
        let rtc_latched =
            encode_rtc_registers(rtc_seconds, rtc_minutes, rtc_hours, rtc_day, false, false);

        Self {
            rom,
            ram: vec![0xFF; ram_size],
            mbc,
            has_rumble: matches!(cart_type, 0x1C | 0x1D | 0x1E),
            rumble_on: false,
            light_level: 3,
            mbc7_secondary_enable: false,
            mbc7_latch_ready: false,
            mbc7_x_latch: 0x8000,
            mbc7_y_latch: 0x8000,
            accel_x: 0.0,
            accel_y: 0.0,
            eeprom_cs: false,
            eeprom_di: false,
            eeprom_clk: false,
            eeprom_do: false,
            eeprom_command: 0,
            eeprom_read_bits: 0,
            eeprom_argument_bits_left: 0,
            eeprom_write_enabled: false,
            mbc6_bank_a: 2,
            mbc6_bank_b: 3,
            mbc6_flash_a: false,
            mbc6_flash_b: false,
            mbc6_ram_bank_a: 0,
            mbc6_ram_bank_b: 0,
            flash_enabled: false,
            flash_write_enable: false,
            flash: if mbc == MbcType::Mbc6 {
                vec![0xFF; 0x100000]
            } else {
                Vec::new()
            },
            flash_hidden: if mbc == MbcType::Mbc6 {
                vec![0xFF; 256]
            } else {
                Vec::new()
            },
            flash_sector0_protected: false,
            flash_unlock_step: 0,
            flash_stage: 0,
            flash_mode: 0,
            program_base: 0,
            program_buf: [0xFF; 128],
            program_last: usize::MAX,
            program_written: false,
            program_hidden: false,
            mmm01_mapped: false,
            mmm01_rom_bank_low: 0,
            mmm01_rom_bank_mid: 0,
            mmm01_rom_bank_high: 0,
            mmm01_rom_bank_mask: 0,
            mmm01_ram_bank_low: 0,
            mmm01_ram_bank_high: 0,
            mmm01_ram_bank_mask: 0,
            mmm01_mode: false,
            mmm01_multiplex: false,
            mmm01_mode_disable: false,
            m161_bank: 0,
            m161_latched: false,
            ir_mode: false,
            ir_input: false,
            ir_transmitter: false,
            huc3_mode: 0,
            huc3_mailbox_cmd: 0,
            huc3_mailbox_arg: 0,
            huc3_response: 0,
            huc3_access_index: 0,
            huc3_rtc_mem: [0; 256],
            huc3_minutes_total: 0,
            huc3_prescaler: 0,
            huc3_last_ext_cmd: 0,
            huc3_tone_on: false,
            ems_configure: false,
            ems_latch2000: 0,
            ems_or_mask: 0,
            wisdom_bank: 0,
            cam_regs_mapped: false,
            cam_regs: [0; 128],
            cam_busy: false,
            cam_clocks_left: 0,
            camera_frame: None,
            tama5_unlocked: false,
            tama5_reg_select: 0,
            tama5_data_in_lo: 0,
            tama5_data_in_hi: 0,
            tama5_data_out_lo: 0,
            tama5_data_out_hi: 0,
            tama5_cmd_hi: 0,
            tama5_cmd_lo: 0,
            tama5_bank_lo: 0,
            tama5_bank_hi: 0,
            tama5_pages: [[0; 13]; 4],
            tama5_page_reg: 0,
            t5_sec: 0,
            t5_min: 0,
            t5_hour: 0,
            t5_weekday: 0,
            t5_day: 1,
            t5_month: 1,
            t5_year: 0,
            t5_prescaler: 0,
            mbc30: mbc == MbcType::Mbc3 && ram_size == 0x10000,
            mbc1_multicart,
            rom_banks,
            ram_banks,
            ram_enabled: matches!(cart_type, 0x08 | 0x09),
            rom_bank_low: 1,
            rom_bank_high: 0,
            ram_bank: 0,
            banking_mode: 0,
            has_rtc,
            rtc_seconds,
            rtc_minutes,
            rtc_hours,
            rtc_day,
            rtc_halt: false,
            rtc_day_carry: false,
            rtc_latched,
            rtc_latch_armed: false,
            last_read_open_bus: std::cell::Cell::new(false),
            rtc_subsecond_t: 0,
            rtc_prescaler: 0,
            rtc_sync_to_system: false,
            ram_dirty: false,
        }
    }

    pub fn empty() -> Self {
        Self::from_rom(vec![0xFF; 0x8000])
    }

    pub fn from_gbs_rom(mut rom: Vec<u8>) -> Self {
        if rom.len() < 0x8000 {
            rom.resize(0x8000, 0xFF);
        }
        let rom_banks = (rom.len() / 0x4000).max(2);
        let mut cart = Self::from_rom(vec![0xFF; 0x8000]);
        cart.rom = rom;
        cart.rom_banks = rom_banks;
        cart.mbc = MbcType::Mbc3;
        cart.mbc30 = true;
        cart.mbc1_multicart = false;
        cart.ram = vec![0xFF; 0x2000];
        cart.ram_banks = 1;
        cart.ram_enabled = true;
        cart.has_rtc = false;
        cart.has_rumble = false;
        cart
    }

    pub fn mbc_type(&self) -> MbcType {
        self.mbc
    }

    pub fn is_pocket_camera(&self) -> bool {
        self.mbc == MbcType::PocketCam
    }

    pub fn camera_frame_data(&self) -> Option<Vec<u8>> {
        self.camera_frame.clone()
    }

    pub fn set_camera_frame(&mut self, frame: Vec<u8>) {
        if frame.len() >= 128 * 120 {
            self.camera_frame = Some(frame);
        } else {
            self.camera_frame = None;
        }
    }

    pub fn cgb_flag(&self) -> u8 {
        self.rom.get(0x0143).copied().unwrap_or(0)
    }

    pub fn sgb_flag(&self) -> bool {
        self.rom.get(0x0146).copied().unwrap_or(0) & 0x01 != 0
    }

    fn nintendo_title_checksum(&self) -> Option<u8> {
        let old_licensee = self.rom.get(0x014B).copied().unwrap_or(0);
        let nintendo = if old_licensee == 0x33 {
            self.rom.get(0x0144).copied() == Some(0x30)
                && self.rom.get(0x0145).copied() == Some(0x31)
        } else {
            old_licensee == 0x01
        };
        if !nintendo {
            return None;
        }
        Some(self.rom[0x0134..=0x0143]
            .iter()
            .fold(0u8, |sum, &b| sum.wrapping_add(b)))
    }

    pub fn compat_boot_b(&self) -> u8 {
        self.nintendo_title_checksum().unwrap_or(0)
    }

    pub fn compat_palette_index(&self) -> u8 {
        let Some(checksum) = self.nintendo_title_checksum() else {
            return 0;
        };
        let Some(pos) = TITLE_CHECKS
            .iter()
            .position(|&b| b == checksum)
        else {
            return 0;
        };
        if pos < AMBIGUOUS_START {
            pos as u8
        } else {
            let fourth = self.rom.get(0x0137).copied().unwrap_or(0);
            AMBIGUOUS_RESOLUTION[pos - AMBIGUOUS_START]
                [fourth as usize]
        }
    }

    // palette entry bits!
    fn compat_triplet(entry: u8) -> [[u8; 8]; 3] {
        let idx = (entry & 0x1F) as usize;
        let flags = entry >> 5;
        let o0 = PALETTE_OFFSETS[idx * 3] as usize;
        let o1 = PALETTE_OFFSETS[idx * 3 + 1] as usize;
        let o2 = PALETTE_OFFSETS[idx * 3 + 2] as usize;
        let obp0 = if flags & 1 != 0 { o0 } else { o2 };
        let obp1 = if flags & 4 != 0 {
            o1
        } else if flags & 2 != 0 {
            o0
        } else {
            o2
        };
        let mut out = [[0u8; 8]; 3];
        for (slot, off) in [obp0, obp1, o2].iter().enumerate() {
            for k in 0..8 {
                out[slot][k] = PALETTE_BYTES
                    .get(off + k)
                    .copied()
                    .unwrap_or(0);
            }
        }
        out
    }

    pub fn compat_palettes(&self) -> [[u8; 8]; 3] {
        Self::compat_triplet(
            PALETTE_INDEX_FLAGS[self.compat_palette_index() as usize],
        )
    }

    pub fn compat_palettes_with_override(&self, combo: usize) -> [[u8; 8]; 3] {
        Self::compat_triplet(JOYPAD_COMBO_ENTRIES[combo])
    }

    pub fn compat_override_for_held(held: u8) -> Option<usize> {
        JOYPAD_COMBOS
            .iter()
            .position(|&b| b == held)
    }

    pub fn compat_logo_tilemap(&self) -> bool {
        LOGO_TILEMAP_CHECKS.contains(&self.compat_boot_b())
    }

    // cgb boot cycle cost accounting!
    pub fn cgb_handoff(&self, compat: bool, cgb0: bool, agb: bool) -> (u16, u8, u16) {
        fn decode_half_cost() -> u64 {
            let mut total: u64 = 8;
            for c in 0..24u32 {
                let bit1 = (c >> 1) & 1;
                let bit0 = c & 1;
                let mut it: u64 = 8 + 8 + 8 + if bit1 != 0 { 8 } else { 12 };
                it += if bit1 != 0 { 8 } else { 0 };
                it += 4 + 8 + 8 + 4 + 8;
                it += 8 + 8 + 8 + (if bit1 != 0 { 12 } else { 8 });
                it += if bit1 != 0 { 0 } else { 8 };
                it += 4 + 8 + 8 + 4 + 8;
                it += 8;
                it += 8 + (if bit0 != 0 { 8 } else { 12 });
                if bit0 != 0 {
                    it += 16 + 12 + 8 + (if bit1 != 0 { 8 } else { 12 });
                    it += if bit1 != 0 { 12 } else { 0 };
                    it += 8 + 12;
                }
                it += 4 + 4 + 8 + (if c == 23 { 8 } else { 12 });
                total += it;
            }
            total + 16
        }

        fn shuffle_cost(flags: u8) -> u64 {
            let mut per: u64 = 8 + if flags & 1 != 0 { 12 } else { 8 + 16 };
            per += 8 + 8;
            per += if flags & 1 != 0 { 12 } else { 8 + 16 };
            per += 8 + if flags & 2 != 0 { 12 } else { 8 + 16 };
            per += 8 + 8 + 16 + 12 + 16;
            per += 8 + if flags & 4 != 0 { 8 + 40 } else { 12 };
            per += 8 + 8 + 8 + 4 + 12;
            52 + per * 30 - 4 + 24 + (24 + 96 * 472 - 4 + 16) + 16
        }

        fn wait_vblank(entry: u64, origin: u64) -> u64 {
            let clear_done = entry + 68;
            let mut boundary = origin + 65664;
            while boundary <= clear_done {
                boundary += 70224;
            }
            let mut s = entry + 78;
            while s <= boundary {
                s += 24;
            }
            s + 38
        }

        const CLEAR_VRAM: u64 = 229428;
        const COMMIT: u64 = 2332;
        const MEMCPY5: u64 = 236;

        let old_lic = self.rom.get(0x014B).copied().unwrap_or(0);
        let new0 = self.rom.get(0x0144).copied().unwrap_or(0);
        let new1 = self.rom.get(0x0145).copied().unwrap_or(0);
        let nintendo = if old_lic == 0x33 {
            new0 == 0x30 && new1 == 0x31
        } else {
            old_lic == 0x01
        };
        let mut lic_cost: u64;
        let mut index: usize = 0;
        if old_lic == 0x33 && new0 == 0x30 && new1 == 0x31 {
            lic_cost = 104;
        } else if old_lic == 0x33 && new0 == 0x30 {
            lic_cost = 112;
        } else if old_lic == 0x33 {
            lic_cost = 84;
        } else if old_lic == 0x01 {
            lic_cost = 80;
        } else {
            lic_cost = 88;
        }
        if nintendo {
            lic_cost += 544;
            let checksum = self.nintendo_title_checksum().unwrap_or(0);
            match TITLE_CHECKS
                .iter()
                .position(|&b| b == checksum)
            {
                Some(pos) => {
                    lic_cost += 20 + 48 * pos as u64 + 24;
                    if pos < AMBIGUOUS_START {
                        index = pos;
                    } else {
                        let e = pos - AMBIGUOUS_START;
                        let fourth = self.rom.get(0x0137).copied().unwrap_or(0);
                        index = AMBIGUOUS_RESOLUTION[e]
                            [fourth as usize] as usize;
                        let misses =
                            AMBIGUOUS_MISS_COUNT[e][fourth as usize]
                                as u64;
                        lic_cost += 48 + misses * 92;
                        if index != 0 {
                            lic_cost += 44;
                        } else {
                            lic_cost -= 4;
                        }
                    }
                }
                None => {
                    lic_cost += 3808;
                }
            }
        }
        let flags = (PALETTE_INDEX_FLAGS[index] >> 5) & 7;

        let mut t: u64 = 0;
        t += 36 + 32;
        t += 24 + 92 + 468 + 16;
        t += CLEAR_VRAM;
        t += 114736;
        t += 3860;
        t += 28 + 616 * 47 + 612;
        t += 400;
        t += 24 + 16 + 20;
        t += CLEAR_VRAM;
        t += 32;
        t += 64 * 191 + 60;
        let dec = decode_half_cost();
        t += (24 + dec + 16 + 20) * 2;
        t += 400;
        t += 3416;
        t += 3496;
        t += 1852;
        t += COMMIT;
        t += lic_cost + 124 + shuffle_cost(flags);
        t += 20 + 20 + 28 + 24;
        let lcdon = t - 52;

        let mut hl_low: u32 = 0xB2;
        let mut b_sfx: u32 = 0x4E;
        let mut c: i32 = 68;
        loop {
            t = wait_vblank(t, lcdon);
            t += COMMIT;
            if c == 56 {
                t += 1616;
            }
            if compat {
                t += 16 + 16 + 12 + 12 + (24 + 232 + 4 + 8 + 12 + 12 + 16) + 12 + 12;
            } else {
                t += 92;
            }
            t = wait_vblank(t, lcdon);
            if c >= 48 {
                t += 28;
            } else if c == 1 {
                t += 52;
            } else {
                t += 68;
                if hl_low != 0xD1 {
                    t += 2620;
                    hl_low = (hl_low + 1) & 0xFF;
                } else {
                    t += 4;
                }
                b_sfx += 1;
                t += 60;
                if b_sfx == 0x62 {
                    t += 44;
                } else if b_sfx == 0x64 {
                    t += 36;
                }
            }
            t += 16 + 8 + 12 + 4;
            c -= 1;
            if c != 0 {
                t += 16;
                continue;
            }
            t += 12 + 16;
            break;
        }

        t += 16;
        t += 1272;
        t += 736;
        t += 24 + 8;
        for i in 0..38 {
            t += 8204;
            t = wait_vblank(t, lcdon);
            t += COMMIT;
            t += 4 + (if i < 37 { 12 } else { 8 });
        }
        t = wait_vblank(t, lcdon);
        t += 20;
        t += 24 + 12 + 12 + 8 + MEMCPY5 + 16 + 576;
        t += 24 + 12 + 8 + MEMCPY5 + 16 + 2048;
        t += 4 + 12;
        t += 24 + 12 + 12 + 8 + MEMCPY5 + 16 + 576;
        t += 16;
        t += 24;
        t = wait_vblank(t, lcdon);
        if compat {
            t += 88;
            t += 24 + (16 + 12 + 4 + (32 * index as u64 + 16)) + 16;
            t += 24;
            t += 24 + 8 + 12 + 12 + 8 + (32 * 15 + 28) + 4 + 8 + 8 + (32 * 7 + 28) + 16;
            t += 40;
            let wtc = self.compat_boot_b();
            let matched_pos = LOGO_TILEMAP_CHECKS
                .iter()
                .position(|&b| b == wtc);
            match matched_pos {
                None => {
                    t += 40 + 36;
                }
                Some(k) => {
                    t += 40 * k as u64;
                    t += 8 + 4 + 24;
                    t += 8 + 16 + 12;
                    let mut a: i32 = 25;
                    'write_logo: loop {
                        t += 8;
                        let mut cc = 12;
                        loop {
                            t += 4;
                            a -= 1;
                            if a == 0 {
                                t += 12;
                                break 'write_logo;
                            }
                            t += 8 + 8 + 4;
                            cc -= 1;
                            if cc != 0 {
                                t += 12;
                            } else {
                                t += 8;
                                break;
                            }
                        }
                        t += 8 + 12;
                    }
                    t += 16 + 4 + 12;
                    for i in 0..11 {
                        t += 8 + 4 + 12 + 4 + (if i < 10 { 12 } else { 8 });
                    }
                }
            }
            t += 16;
        } else {
            t += 72;
        }
        t += 4 + 12 + 8 + 12;

        let rel = (t - lcdon + 120 + if agb { 4 } else { 0 }) % 70224;
        let ly = (rel / 456) as u8;
        let dot = (rel % 456) as u16;
        let div = (t.wrapping_add(856 + if cgb0 { 524 } else { 0 } + if agb { 4 } else { 0 })) as u16;
        (div, ly, dot)
    }

    // sgb boot cycle cost accounting!
    pub fn sgb_handoff(&self) -> (u16, u8, u16) {
        fn poll_ly144(entry: u64, origin: u64) -> u64 {
            let mut s = entry + 10;
            while ((s - origin) % 70224) / 456 != 144 {
                s += 32;
            }
            s + 18
        }

        let mut buf = [0u8; 96];
        {
            let mut hl: i32 = 95;
            let mut de: usize = 0x14F;
            let mut pid: u8 = 0xFB;
            let mut first = true;
            loop {
                let n = if first { 6 } else { 14 };
                first = false;
                let mut sum: u8 = 0;
                for _ in 0..n {
                    let b = self.rom.get(de).copied().unwrap_or(0xFF);
                    buf[hl as usize] = b;
                    hl -= 1;
                    sum = sum.wrapping_add(b);
                    de -= 1;
                }
                buf[hl as usize] = sum;
                hl -= 1;
                buf[hl as usize] = pid;
                hl -= 1;
                if pid == 0xF1 {
                    break;
                }
                pid -= 2;
            }
        }

        let mut t: u64 = 0;
        t += 12;
        t += 20;
        t += 4;
        t += 12;
        t += 28 * 8191 + 24;
        t += 88;
        t += 20;
        t += 12 + 8 + 4 + (24 * 7 + 20);
        t += 28;
        let mut pid: u8 = 0xFB;
        let mut first = true;
        loop {
            let n: u64 = if first { 6 } else { 14 };
            first = false;
            t += 16 + 8;
            t += 48 * (n - 1) + 44;
            t += 8 + 12 + 8 + 8 + 8 + 8;
            if pid == 0xF1 {
                t += 8;
                break;
            }
            t += 12;
            pid -= 2;
        }
        t += 24 + (740 * 47 + 736);
        t += 400;
        t += 24;
        t += 12;
        let mut a: i32 = 0x19;
        let mut c: i32 = 12;
        loop {
            t += 8;
            t += 4 + 8;
            a -= 1;
            if a == 0 {
                t += 12;
                break;
            }
            t += 8 + 4 + 12;
            c -= 1;
            if c == 0 {
                t += 16;
                c = 12;
            }
        }
        t += 20;
        let lcdon = t;
        let origin = lcdon + 22;
        t += 20;
        for pkt in 0..6 {
            t += 32 + 8;
            for bi in 0..16 {
                let byte = buf[pkt * 16 + bi];
                t += 20;
                for bit_i in 0..8 {
                    let bit = (byte >> bit_i) & 1;
                    t += if bit != 0 { 76 } else { 80 };
                    if bit_i == 7 {
                        t -= 4;
                    }
                }
            }
            t += 32;
            t += 24;
            t += 8;
            for g in 0..4 {
                t = poll_ly144(t, origin);
                t += 8 + 4092 + 4;
                t += if g < 3 { 12 } else { 8 };
            }
            t += 16;
            t += 4 + 8;
            t += if pkt < 5 { 12 } else { 8 };
        }
        t += 8 + 8 + 8 + 4 + 8 + 8 + 12;
        t += 8 + 12;

        let rel = (t - origin) % 70224;
        let ly = (rel / 456) as u8;
        let dot = (rel % 456) as u16;
        let div = t.wrapping_sub(200) as u16;
        (div, ly, dot)
    }

    pub fn rom(&self) -> &[u8] {
        &self.rom
    }

    pub fn ram(&self) -> &[u8] {
        &self.ram
    }

    pub fn load_ram(&mut self, data: &[u8]) {
        let len = data.len().min(self.ram.len());
        self.ram[..len].copy_from_slice(&data[..len]);
        self.ram_dirty = false;
    }

    pub fn ram_dirty(&self) -> bool {
        self.ram_dirty
    }

    pub fn clear_ram_dirty(&mut self) {
        self.ram_dirty = false;
    }

    pub fn set_rtc_sync_to_system(&mut self, sync: bool) {
        self.rtc_sync_to_system = sync;
    }

    pub fn save_data(&self) -> Vec<u8> {
        let mut data = self.ram.clone();
        if self.has_rtc {
            data.extend_from_slice(&encode_rtc_registers(
                self.rtc_seconds,
                self.rtc_minutes,
                self.rtc_hours,
                self.rtc_day,
                self.rtc_halt,
                self.rtc_day_carry,
            ));
            data.extend_from_slice(&self.rtc_latched);
            data.extend_from_slice(&rtc_epoch_seconds().to_le_bytes());
        }
        if self.mbc == MbcType::Mbc6 {
            data.extend_from_slice(&self.flash);
            data.extend_from_slice(&self.flash_hidden);
            data.push(self.flash_sector0_protected as u8);
        }
        if self.mbc == MbcType::HuC3 {
            data.extend_from_slice(&self.huc3_minutes_total.to_le_bytes());
            data.extend_from_slice(&self.huc3_rtc_mem);
        }
        if self.mbc == MbcType::Tama5 {
            for page in 1..4 {
                data.extend_from_slice(&self.tama5_pages[page]);
            }
            data.push(self.tama5_page_reg);
            data.extend_from_slice(&[
                self.t5_sec,
                self.t5_min,
                self.t5_hour,
                self.t5_weekday,
                self.t5_day,
                self.t5_month,
                self.t5_year,
            ]);
        }
        data
    }

    pub fn load_save_data(&mut self, data: &[u8]) {
        self.load_ram(data);
        if self.has_rtc && data.len() >= self.ram.len() + 18 {
            let footer = &data[self.ram.len()..self.ram.len() + 18];
            let (seconds, minutes, hours, day, halt, carry) =
                decode_rtc_registers(&footer[0..5]);
            self.rtc_seconds = seconds;
            self.rtc_minutes = minutes;
            self.rtc_hours = hours;
            self.rtc_day = day;
            self.rtc_halt = halt;
            self.rtc_day_carry = carry;
            self.rtc_latched = [
                footer[5] & 0x3F,
                footer[6] & 0x3F,
                footer[7] & 0x1F,
                footer[8],
                footer[9] & 0xC1,
            ];
            self.rtc_subsecond_t = 0;
            self.rtc_prescaler = 0;
            if !self.rtc_halt && self.rtc_sync_to_system {
                let saved_at = u64::from_le_bytes(footer[10..18].try_into().unwrap());
                let elapsed = rtc_epoch_seconds().saturating_sub(saved_at);
                if elapsed > 0 {
                    self.advance_rtc_seconds(elapsed);
                }
            }
        }
        if self.mbc == MbcType::Tama5 {
            let start = self.ram.len();
            if data.len() >= start + 39 + 1 + 7 {
                for page in 1..4 {
                    let off = start + (page - 1) * 13;
                    self.tama5_pages[page].copy_from_slice(&data[off..off + 13]);
                }
                let base = start + 39;
                self.tama5_page_reg = data[base];
                self.t5_sec = data[base + 1];
                self.t5_min = data[base + 2];
                self.t5_hour = data[base + 3];
                self.t5_weekday = data[base + 4];
                self.t5_day = data[base + 5];
                self.t5_month = data[base + 6];
                self.t5_year = data[base + 7];
            }
        }
        if self.mbc == MbcType::HuC3 {
            let start = self.ram.len();
            if data.len() >= start + 8 + 256 {
                self.huc3_minutes_total =
                    u64::from_le_bytes(data[start..start + 8].try_into().unwrap());
                self.huc3_rtc_mem
                    .copy_from_slice(&data[start + 8..start + 8 + 256]);
            }
        }
        if self.mbc == MbcType::Mbc6 {
            let start = self.ram.len();
            if data.len() >= start + 0x100000 + 256 {
                self.flash
                    .copy_from_slice(&data[start..start + 0x100000]);
                self.flash_hidden
                    .copy_from_slice(&data[start + 0x100000..start + 0x100000 + 256]);
                if data.len() > start + 0x100000 + 256 {
                    self.flash_sector0_protected = data[start + 0x100000 + 256] != 0;
                }
            }
        }
        self.ram_dirty = false;
    }

    pub fn rom_hash(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        for &byte in &self.rom {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash
    }

    pub fn snapshot_state(&self, out: &mut Vec<u8>) {
        let mut w = crate::snapshot::Writer::new(out);
        w.u32(self.ram.len() as u32);
        w.bytes(&self.ram);
        w.bool(self.ram_enabled);
        w.u16(self.rom_bank_low);
        w.u8(self.rom_bank_high);
        w.u8(self.ram_bank);
        w.u8(self.banking_mode);
        w.bool(self.mbc1_multicart);
        w.bool(self.ram_dirty);
        if self.has_rtc {
            w.u8(self.rtc_seconds);
            w.u8(self.rtc_minutes);
            w.u8(self.rtc_hours);
            w.u16(self.rtc_day);
            w.bool(self.rtc_halt);
            w.bool(self.rtc_day_carry);
            w.bytes(&self.rtc_latched);
            w.bool(self.rtc_latch_armed);
            w.u16(self.rtc_subsecond_t);
            w.u16(self.rtc_prescaler);
            w.bool(self.rtc_sync_to_system);
        }
        if self.mbc == MbcType::Mbc6 {
            w.bytes(&self.flash);
            w.bytes(&self.flash_hidden);
            w.bool(self.flash_sector0_protected);
            w.u8(self.mbc6_bank_a);
            w.u8(self.mbc6_bank_b);
            w.bool(self.mbc6_flash_a);
            w.bool(self.mbc6_flash_b);
            w.u8(self.mbc6_ram_bank_a);
            w.u8(self.mbc6_ram_bank_b);
        }
        if self.mbc == MbcType::Mmm01 {
            w.bool(self.mmm01_mapped);
            w.u8(self.mmm01_rom_bank_low);
            w.u8(self.mmm01_rom_bank_mid);
            w.u8(self.mmm01_rom_bank_high);
            w.u8(self.mmm01_rom_bank_mask);
            w.u8(self.mmm01_ram_bank_low);
            w.u8(self.mmm01_ram_bank_high);
            w.u8(self.mmm01_ram_bank_mask);
            w.bool(self.mmm01_mode);
            w.bool(self.mmm01_multiplex);
            w.bool(self.mmm01_mode_disable);
        }
        if self.mbc == MbcType::M161 {
            w.u8(self.m161_bank);
            w.bool(self.m161_latched);
        }
        if self.mbc == MbcType::HuC1 {
            w.bool(self.ir_mode);
            w.bool(self.ir_input);
            w.bool(self.ir_transmitter);
        }
        if self.mbc == MbcType::Ems {
            w.bool(self.ems_configure);
            w.u8(self.ems_latch2000);
            w.u8(self.ems_or_mask);
        }
        if self.mbc == MbcType::WisdomTree {
            w.u8(self.wisdom_bank);
        }
        if self.mbc == MbcType::HuC3 {
            w.u8(self.huc3_mode);
            w.u8(self.huc3_mailbox_cmd);
            w.u8(self.huc3_mailbox_arg);
            w.u8(self.huc3_response);
            w.u8(self.huc3_access_index);
            w.bytes(&self.huc3_rtc_mem);
            w.u64(self.huc3_minutes_total);
            w.u32(self.huc3_prescaler);
            w.u8(self.huc3_last_ext_cmd);
            w.bool(self.huc3_tone_on);
        }
        if self.mbc == MbcType::PocketCam {
            w.bytes(&self.cam_regs);
            w.bool(self.cam_regs_mapped);
            w.bool(self.cam_busy);
            w.u32(self.cam_clocks_left);
        }
        if self.mbc == MbcType::Tama5 {
            w.bool(self.tama5_unlocked);
            w.u8(self.tama5_reg_select);
            w.u8(self.tama5_data_in_lo);
            w.u8(self.tama5_data_in_hi);
            w.u8(self.tama5_data_out_lo);
            w.u8(self.tama5_data_out_hi);
            w.u8(self.tama5_cmd_hi);
            w.u8(self.tama5_cmd_lo);
            w.u8(self.tama5_bank_lo);
            w.u8(self.tama5_bank_hi);
            for page in self.tama5_pages.iter() {
                w.bytes(page);
            }
            w.u8(self.tama5_page_reg);
            w.u8(self.t5_sec);
            w.u8(self.t5_min);
            w.u8(self.t5_hour);
            w.u8(self.t5_weekday);
            w.u8(self.t5_day);
            w.u8(self.t5_month);
            w.u8(self.t5_year);
            w.u32(self.t5_prescaler);
        }
    }

    pub fn restore_state(&mut self, r: &mut crate::snapshot::Reader) -> Option<()> {
        let ram_len = r.u32()? as usize;
        if ram_len != self.ram.len() {
            return None;
        }
        self.ram.copy_from_slice(r.bytes(ram_len)?);
        self.ram_enabled = r.bool()?;
        self.rom_bank_low = r.u16()?;
        self.rom_bank_high = r.u8()?;
        self.ram_bank = r.u8()?;
        self.banking_mode = r.u8()?;
        self.mbc1_multicart = r.bool()?;
        self.ram_dirty = r.bool()?;
        if self.has_rtc {
            self.rtc_seconds = r.u8()?;
            self.rtc_minutes = r.u8()?;
            self.rtc_hours = r.u8()?;
            self.rtc_day = r.u16()?;
            self.rtc_halt = r.bool()?;
            self.rtc_day_carry = r.bool()?;
            self.rtc_latched.copy_from_slice(r.bytes(5)?);
            self.rtc_latch_armed = r.bool()?;
            self.rtc_subsecond_t = r.u16()?;
            self.rtc_prescaler = r.u16()?;
            self.rtc_sync_to_system = r.bool()?;
        }
        if self.mbc == MbcType::Mbc6 {
            self.flash.copy_from_slice(r.bytes(0x100000)?);
            self.flash_hidden.copy_from_slice(r.bytes(256)?);
            self.flash_sector0_protected = r.bool()?;
            self.mbc6_bank_a = r.u8()?;
            self.mbc6_bank_b = r.u8()?;
            self.mbc6_flash_a = r.bool()?;
            self.mbc6_flash_b = r.bool()?;
            self.mbc6_ram_bank_a = r.u8()?;
            self.mbc6_ram_bank_b = r.u8()?;
        }
        if self.mbc == MbcType::Mmm01 {
            self.mmm01_mapped = r.bool()?;
            self.mmm01_rom_bank_low = r.u8()?;
            self.mmm01_rom_bank_mid = r.u8()?;
            self.mmm01_rom_bank_high = r.u8()?;
            self.mmm01_rom_bank_mask = r.u8()?;
            self.mmm01_ram_bank_low = r.u8()?;
            self.mmm01_ram_bank_high = r.u8()?;
            self.mmm01_ram_bank_mask = r.u8()?;
            self.mmm01_mode = r.bool()?;
            self.mmm01_multiplex = r.bool()?;
            self.mmm01_mode_disable = r.bool()?;
        }
        if self.mbc == MbcType::M161 {
            self.m161_bank = r.u8()?;
            self.m161_latched = r.bool()?;
        }
        if self.mbc == MbcType::HuC1 {
            self.ir_mode = r.bool()?;
            self.ir_input = r.bool()?;
            self.ir_transmitter = r.bool()?;
        }
        if self.mbc == MbcType::Ems {
            self.ems_configure = r.bool()?;
            self.ems_latch2000 = r.u8()?;
            self.ems_or_mask = r.u8()?;
        }
        if self.mbc == MbcType::WisdomTree {
            self.wisdom_bank = r.u8()?;
        }
        if self.mbc == MbcType::HuC3 {
            self.huc3_mode = r.u8()?;
            self.huc3_mailbox_cmd = r.u8()?;
            self.huc3_mailbox_arg = r.u8()?;
            self.huc3_response = r.u8()?;
            self.huc3_access_index = r.u8()?;
            self.huc3_rtc_mem.copy_from_slice(r.bytes(256)?);
            self.huc3_minutes_total = r.u64()?;
            self.huc3_prescaler = r.u32()?;
            self.huc3_last_ext_cmd = r.u8()?;
            self.huc3_tone_on = r.bool()?;
        }
        if self.mbc == MbcType::PocketCam {
            self.cam_regs.copy_from_slice(r.bytes(128)?);
            self.cam_regs_mapped = r.bool()?;
            self.cam_busy = r.bool()?;
            self.cam_clocks_left = r.u32()?;
        }
        if self.mbc == MbcType::Tama5 {
            self.tama5_unlocked = r.bool()?;
            self.tama5_reg_select = r.u8()?;
            self.tama5_data_in_lo = r.u8()?;
            self.tama5_data_in_hi = r.u8()?;
            self.tama5_data_out_lo = r.u8()?;
            self.tama5_data_out_hi = r.u8()?;
            self.tama5_cmd_hi = r.u8()?;
            self.tama5_cmd_lo = r.u8()?;
            self.tama5_bank_lo = r.u8()?;
            self.tama5_bank_hi = r.u8()?;
            for page in self.tama5_pages.iter_mut() {
                page.copy_from_slice(r.bytes(13)?);
            }
            self.tama5_page_reg = r.u8()?;
            self.t5_sec = r.u8()?;
            self.t5_min = r.u8()?;
            self.t5_hour = r.u8()?;
            self.t5_weekday = r.u8()?;
            self.t5_day = r.u8()?;
            self.t5_month = r.u8()?;
            self.t5_year = r.u8()?;
            self.t5_prescaler = r.u32()?;
        }
        Some(())
    }

    pub fn title(&self) -> String {
        let bytes = &self.rom[0x0134..=0x0143];
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..end]).into_owned()
    }

    // rom reading based on mbc type and bank registers!
    pub fn read_rom(&self, addr: u16) -> u8 {
        if self.mbc == MbcType::Tama5 {
            let bank = ((self.tama5_bank_hi as usize) << 4) | self.tama5_bank_lo as usize;
            let flat = bank * 0x8000 + addr as usize;
            return self.rom[flat % self.rom.len()];
        }
        if self.mbc == MbcType::WisdomTree {
            let flat = self.wisdom_bank as usize * 0x8000 + addr as usize;
            return self.rom[flat % self.rom.len()];
        }
        if self.mbc == MbcType::Ems {
            let bank = match addr {
                0x0000..=0x3FFF => {
                    if self.banking_mode != 0 {
                        (self.rom_bank_high as usize) << 5
                    } else {
                        0
                    }
                }
                _ => {
                    ((self.rom_bank_high as usize) << 5)
                        | (self.rom_bank_low as usize & 0x1F).max(1)
                }
            };
            let flat = ((bank | self.ems_or_mask as usize) % self.rom_banks) * 0x4000
                + (addr as usize & 0x3FFF);
            return self.rom.get(flat).copied().unwrap_or(0xFF);
        }
        if self.mbc == MbcType::M161 {
            let flat = self.m161_bank as usize * 0x8000 + addr as usize;
            return self.rom[flat % self.rom.len()];
        }
        if self.mbc == MbcType::Mmm01 {
            return self.mmm01_read(addr);
        }
        if self.mbc == MbcType::Mbc6 && addr >= 0x4000 {
            let (bank, flash_sel) = if addr < 0x6000 {
                (self.mbc6_bank_a, self.mbc6_flash_a)
            } else {
                (self.mbc6_bank_b, self.mbc6_flash_b)
            };
            let offset = (addr & 0x1FFF) as usize;
            if flash_sel {
                if !self.flash_enabled {
                    return 0xFF;
                }
                return self.flash_read(bank, offset);
            }
            let flat = bank as usize * 0x2000 + offset;
            return self.rom[flat % self.rom.len()];
        }
        let bank = match addr {
            0x0000..=0x3FFF => match self.mbc {
                MbcType::Mbc1 if self.banking_mode != 0 => {
                    let shift = if self.mbc1_multicart { 4 } else { 5 };
                    ((self.rom_bank_high as usize) << shift) % self.rom_banks
                }
                _ => 0,
            },
            0x4000..=0x7FFF => match self.mbc {
                MbcType::RomOnly => 1,
                MbcType::Mbc1 => {
                    if self.mbc1_multicart {
                        let mut bank = (self.rom_bank_low as usize & 0x0F)
                            | ((self.rom_bank_high as usize) << 4);
                        if (self.rom_bank_low & 0x1F) == 0 {
                            bank += 1;
                        }
                        bank % self.rom_banks
                    } else {
                        let low = (self.rom_bank_low as usize & 0x1F).max(1);
                        let high = (self.rom_bank_high as usize) << 5;
                        (high | low) % self.rom_banks
                    }
                }
                MbcType::Mbc2 => (self.rom_bank_low as usize & 0x0F).max(1) % self.rom_banks,
                MbcType::Mbc3 => {
                    let mask = if self.mbc30 { 0xFF } else { 0x7F };
                    (self.rom_bank_low as usize & mask).max(1) % self.rom_banks
                }
                MbcType::Mbc5 => {
                    let bank = ((self.rom_bank_high as usize & 0x01) << 8)
                        | (self.rom_bank_low as usize & 0xFF);
                    bank % self.rom_banks
                }
                MbcType::Mbc7 => (self.rom_bank_low as usize & 0xFF) % self.rom_banks,
                MbcType::Mbc6 | MbcType::Mmm01 | MbcType::M161 | MbcType::Ems | MbcType::WisdomTree | MbcType::Tama5 => 0,
                MbcType::HuC3 => (self.rom_bank_low as usize & 0x7F) % self.rom_banks,
                MbcType::HuC1 => (self.rom_bank_low as usize & 0x3F).max(1) % self.rom_banks,
                MbcType::PocketCam => (self.rom_bank_low as usize & 0x7F) % self.rom_banks,
            },
            _ => return 0xFF,
        };

        let offset = bank * 0x4000 + (addr as usize & 0x3FFF);
        self.rom.get(offset).copied().unwrap_or(0xFF)
    }

    // mbc register writing!
    pub fn write_rom(&mut self, addr: u16, val: u8) {
        match self.mbc {
            MbcType::RomOnly => {}
            MbcType::Mbc1 => match addr {
                0x0000..=0x1FFF => self.ram_enabled = (val & 0x0F) == 0x0A,
                0x2000..=0x3FFF => self.rom_bank_low = (val & 0x1F) as u16,
                0x4000..=0x5FFF => self.rom_bank_high = val & 0x03,
                0x6000..=0x7FFF => self.banking_mode = val & 0x01,
                _ => {}
            },
            MbcType::Mbc2 => {
                if addr <= 0x3FFF {
                    if addr & 0x0100 == 0 {
                        self.ram_enabled = (val & 0x0F) == 0x0A;
                    } else {
                        self.rom_bank_low = (val & 0x0F) as u16;
                    }
                }
            }
            MbcType::Mbc3 => match addr {
                0x0000..=0x1FFF => self.ram_enabled = (val & 0x0F) == 0x0A,
                0x2000..=0x3FFF => {
                    self.rom_bank_low = (val & if self.mbc30 { 0xFF } else { 0x7F }) as u16
                }
                0x4000..=0x5FFF => self.ram_bank = val & 0x0F,
                0x6000..=0x7FFF => {
                    self.latch_rtc();
                }
                _ => {}
            },
            MbcType::Mbc5 => match addr {
                0x0000..=0x1FFF => self.ram_enabled = (val & 0x0F) == 0x0A,
                0x2000..=0x2FFF => self.rom_bank_low = val as u16,
                0x3000..=0x3FFF => self.rom_bank_high = val & 0x01,
                0x4000..=0x5FFF => {
                    if self.has_rumble {
                        self.ram_bank = val & 0x07;
                        self.rumble_on = val & 0x08 != 0;
                    } else {
                        self.ram_bank = val & 0x0F;
                    }
                }
                _ => {}
            },
            MbcType::Mbc7 => match addr {
                0x0000..=0x1FFF => self.ram_enabled = (val & 0x0F) == 0x0A,
                0x2000..=0x3FFF => self.rom_bank_low = val as u16,
                0x4000..=0x5FFF => self.mbc7_secondary_enable = val == 0x40,
                _ => {}
            },
            MbcType::HuC1 => match addr {
                0x0000..=0x1FFF => self.ir_mode = (val & 0x0F) == 0x0E,
                0x2000..=0x3FFF => self.rom_bank_low = (val & 0x3F) as u16,
                0x4000..=0x5FFF => self.ram_bank = val,
                _ => {}
            },
            MbcType::WisdomTree => {
                self.wisdom_bank = (addr & 0xFF) as u8;
            }
            MbcType::Ems => match addr {
                0x0000..=0x1FFF => {
                    self.ram_enabled = (val & 0x0F) == 0x0A;
                    if addr >= 0x1000 {
                        if val == 0xA5 {
                            self.ems_configure = true;
                        } else if val == 0x98 {
                            self.ems_configure = false;
                        }
                    }
                }
                0x2000..=0x3FFF => {
                    self.rom_bank_low = (val & 0x1F) as u16;
                    self.ems_latch2000 = val;
                }
                0x4000..=0x5FFF => self.rom_bank_high = val & 0x03,
                0x6000..=0x7FFF => {
                    self.banking_mode = val & 0x01;
                    if self.ems_configure && addr >= 0x7000 {
                        self.ems_or_mask = self.ems_latch2000;
                    }
                }
                _ => {}
            },
            MbcType::PocketCam => match addr {
                0x0000..=0x1FFF => self.ram_enabled = (val & 0x0F) == 0x0A,
                0x2000..=0x3FFF => self.rom_bank_low = (val & 0x7F) as u16,
                0x4000..=0x5FFF => {
                    self.ram_bank = val & 0x0F;
                    self.cam_regs_mapped = val & 0x10 != 0;
                }
                _ => {}
            },
            MbcType::Tama5 => {}
            MbcType::HuC3 => match addr {
                0x0000..=0x1FFF => self.huc3_mode = val & 0x0F,
                0x2000..=0x3FFF => self.rom_bank_low = (val & 0x7F) as u16,
                0x4000..=0x5FFF => self.ram_bank = val,
                _ => {}
            },
            MbcType::M161 => {
                if !self.m161_latched {
                    self.m161_bank = val & 0x07;
                    self.m161_latched = true;
                }
            }
            MbcType::Mmm01 => match addr {
                0x0000..=0x1FFF => {
                    self.ram_enabled = (val & 0x0F) == 0x0A;
                    if !self.mmm01_mapped {
                        self.mmm01_ram_bank_mask = (val >> 4) & 0x03;
                        if val & 0x40 != 0 {
                            self.mmm01_mapped = true;
                        }
                    }
                }
                0x2000..=0x3FFF => {
                    let lock = self.mmm01_lockmask();
                    self.mmm01_rom_bank_low =
                        (self.mmm01_rom_bank_low & lock) | (val & !lock & 0x1F);
                    if !self.mmm01_mapped {
                        self.mmm01_rom_bank_mid = (val >> 5) & 0x03;
                    }
                }
                0x4000..=0x5FFF => {
                    let rlock = self.mmm01_ram_bank_mask;
                    self.mmm01_ram_bank_low =
                        (self.mmm01_ram_bank_low & rlock) | (val & !rlock & 0x03);
                    if !self.mmm01_mapped {
                        self.mmm01_ram_bank_high = (val >> 2) & 0x03;
                        self.mmm01_rom_bank_high = (val >> 4) & 0x03;
                        self.mmm01_mode_disable = val & 0x40 != 0;
                    }
                }
                0x6000..=0x7FFF => {
                    if !self.mmm01_mode_disable {
                        self.mmm01_mode = val & 0x01 != 0;
                    }
                    if !self.mmm01_mapped {
                        self.mmm01_rom_bank_mask = (val >> 1) & 0x1F;
                        self.mmm01_multiplex = val & 0x40 != 0;
                    }
                }
                _ => {}
            },
            MbcType::Mbc6 => {
                if addr >= 0x4000 {
                    let (bank, flash_sel) = if addr < 0x6000 {
                        (self.mbc6_bank_a, self.mbc6_flash_a)
                    } else {
                        (self.mbc6_bank_b, self.mbc6_flash_b)
                    };
                    if flash_sel {
                        self.flash_write(bank, (addr & 0x1FFF) as usize, val);
                    }
                } else {
                    match addr {
                        0x0000..=0x03FF => self.ram_enabled = (val & 0x0F) == 0x0A,
                        0x0400..=0x07FF => self.mbc6_ram_bank_a = val,
                        0x0800..=0x0BFF => self.mbc6_ram_bank_b = val,
                        0x0C00..=0x0FFF => {
                            self.flash_enabled = val & 1 != 0;
                            if !self.flash_enabled {
                                self.flash_mode = 0;
                                self.flash_unlock_step = 0;
                                self.flash_stage = 0;
                                self.program_written = false;
                            }
                        }
                        0x1000..=0x1FFF => self.flash_write_enable = val & 1 != 0,
                        0x2000..=0x27FF => self.mbc6_bank_a = val & 0x7F,
                        0x2800..=0x2FFF => self.mbc6_flash_a = val & 0x08 != 0,
                        0x3000..=0x37FF => self.mbc6_bank_b = val & 0x7F,
                        0x3800..=0x3FFF => self.mbc6_flash_b = val & 0x08 != 0,
                        _ => {}
                    }
                }
            }
        }
    }

    pub fn rumble_on(&self) -> bool {
        self.rumble_on
    }

    pub fn set_light_level(&mut self, level: u8) {
        self.light_level = level & 0x03;
    }

    pub fn set_ir_input(&mut self, seen: bool) {
        self.ir_input = seen;
    }

    pub fn ir_transmitter(&self) -> bool {
        self.ir_transmitter
    }

    pub fn set_accelerometer_values(&mut self, x_g: f32, y_g: f32) {
        self.accel_x = x_g.clamp(-4.0, 4.0);
        self.accel_y = y_g.clamp(-4.0, 4.0);
    }

    fn eeprom_word(&self, word_addr: u8) -> u16 {
        let i = word_addr as usize * 2;
        u16::from_le_bytes([self.ram[i], self.ram[i + 1]])
    }

    fn set_eeprom_word(&mut self, word_addr: u8, v: u16) {
        let i = word_addr as usize * 2;
        self.ram[i] = (v & 0xFF) as u8;
        self.ram[i + 1] = (v >> 8) as u8;
        self.ram_dirty = true;
    }

    fn eeprom_write_pins(&mut self, val: u8) {
        self.eeprom_cs = val & 0x80 != 0;
        self.eeprom_di = val & 0x02 != 0;
        if self.eeprom_cs && !self.eeprom_clk && (val & 0x40 != 0) {
            self.eeprom_do = (self.eeprom_read_bits >> 15) & 1 != 0;
            self.eeprom_read_bits = (self.eeprom_read_bits << 1) | 1;
            if self.eeprom_argument_bits_left == 0 {
                self.eeprom_command = (self.eeprom_command << 1) | u16::from(self.eeprom_di);
                if self.eeprom_command & 0x400 != 0 {
                    let opcode = (self.eeprom_command >> 6) & 0xF;
                    let addr = (self.eeprom_command & 0x7F) as u8;
                    match opcode {
                        0x8..=0xB => {
                            self.eeprom_read_bits = self.eeprom_word(addr);
                            self.eeprom_command = 0;
                        }
                        0x3 => {
                            self.eeprom_write_enabled = true;
                            self.eeprom_command = 0;
                        }
                        0x0 => {
                            self.eeprom_write_enabled = false;
                            self.eeprom_command = 0;
                        }
                        0x4..=0x7 => {
                            if self.eeprom_write_enabled {
                                self.set_eeprom_word(addr, 0);
                            }
                            self.eeprom_argument_bits_left = 16;
                        }
                        0xC..=0xF => {
                            if self.eeprom_write_enabled {
                                self.set_eeprom_word(addr, 0xFFFF);
                                self.eeprom_read_bits = 0x3FFF;
                            }
                            self.eeprom_command = 0;
                        }
                        0x2 => {
                            if self.eeprom_write_enabled {
                                for i in 0..128u8 {
                                    self.set_eeprom_word(i, 0xFFFF);
                                }
                                self.eeprom_read_bits = 0xFF;
                            }
                            self.eeprom_command = 0;
                        }
                        0x1 => {
                            if self.eeprom_write_enabled {
                                for i in 0..128u8 {
                                    self.set_eeprom_word(i, 0);
                                }
                            }
                            self.eeprom_argument_bits_left = 16;
                        }
                        _ => {
                            self.eeprom_command = 0;
                        }
                    }
                }
            } else {
                self.eeprom_argument_bits_left -= 1;
                self.eeprom_do = true;
                if self.eeprom_di {
                    let bit = 1u16 << self.eeprom_argument_bits_left;
                    if self.eeprom_command & 0x100 != 0 {
                        let addr = (self.eeprom_command & 0x7F) as u8;
                        let w = self.eeprom_word(addr) | bit;
                        self.set_eeprom_word(addr, w);
                    } else {
                        for i in 0..128u8 {
                            let w = self.eeprom_word(i) | bit;
                            self.set_eeprom_word(i, w);
                        }
                    }
                }
                if self.eeprom_argument_bits_left == 0 {
                    self.eeprom_command = 0;
                    self.eeprom_read_bits = 0x3FFF;
                }
            }
        }
        self.eeprom_clk = val & 0x40 != 0;
    }

    fn flash_read(&self, bank: u8, offset: usize) -> u8 {
        match self.flash_mode {
            1 => match offset {
                0 => 0xC2,
                1 => 0x81,
                _ => self.flash[bank as usize * 0x2000 + offset],
            },
            2 => {
                if offset < 256 {
                    self.flash_hidden[offset]
                } else {
                    0xFF
                }
            }
            3 | 4 | 5 => 0x80 | ((self.flash_sector0_protected as u8) << 1),
            _ => self.flash[bank as usize * 0x2000 + offset],
        }
    }

    fn flash_sector_protected(&self, sector: usize) -> bool {
        sector == 0 && (!self.flash_write_enable || self.flash_sector0_protected)
    }

    fn flash_commit_program(&mut self) {
        if !self.program_written {
            return;
        }
        if self.program_hidden {
            if !self.flash_write_enable {
                self.program_written = false;
                return;
            }
        } else if self.flash_sector_protected(self.program_base / 0x20000) {
            self.program_written = false;
            return;
        }
        if self.program_hidden {
            for i in 0..128 {
                self.flash_hidden[self.program_base + i] &= self.program_buf[i];
            }
        } else {
            for i in 0..128 {
                self.flash[self.program_base + i] &= self.program_buf[i];
            }
        }
        self.ram_dirty = true;
        self.program_written = false;
    }

    fn flash_program_byte(&mut self, flat: usize, val: u8) {
        let base = flat & !0x7F;
        if !self.program_written || base != self.program_base || self.program_hidden != (self.flash_mode == 4) {
            self.flash_commit_program();
            self.program_hidden = self.flash_mode == 4;
            self.program_base = base;
            if self.program_hidden {
                self.program_buf.copy_from_slice(&self.flash_hidden[base..base + 128]);
            } else {
                self.program_buf.copy_from_slice(&self.flash[base..base + 128]);
            }
            self.program_last = usize::MAX;
        }
        self.program_buf[flat & 0x7F] = val;
        if flat == self.program_last {
            self.flash_commit_program();
        }
        self.program_last = flat;
        self.program_written = true;
    }

    fn flash_exit_mode(&mut self) {
        if self.flash_mode == 3 || self.flash_mode == 4 {
            self.flash_commit_program();
        }
        self.flash_mode = 0;
        self.flash_unlock_step = 0;
        self.flash_stage = 0;
    }

    fn flash_write(&mut self, bank: u8, offset: usize, val: u8) {
        if !self.flash_enabled {
            return;
        }
        let flat = if self.flash_mode == 4 {
            offset
        } else {
            bank as usize * 0x2000 + offset
        };
        if self.flash_mode == 3 || self.flash_mode == 4 {
            if val == 0xF0 {
                self.flash_exit_mode();
            } else if self.flash_mode == 3 || offset < 256 {
                self.flash_program_byte(flat, val);
            }
            return;
        }
        if val == 0xF0 && offset != 0x555 {
            self.flash_exit_mode();
            return;
        }
        let is_cmd_addr = offset == 0x555 || offset == 0xAAA;
        if !is_cmd_addr {
            if self.flash_unlock_step != 0 || self.flash_stage != 0 {
                if self.flash_stage == 2 && self.flash_unlock_step == 2 && val == 0x30 {
                    let sector = flat / 0x20000;
                    if !self.flash_sector_protected(sector) {
                        let start = sector * 0x20000;
                        self.flash[start..start + 0x20000].fill(0xFF);
                        self.ram_dirty = true;
                    }
                    self.flash_mode = 5;
                    self.flash_unlock_step = 0;
                    self.flash_stage = 0;
                } else {
                    self.flash_unlock_step = 0;
                    self.flash_stage = 0;
                }
            }
            return;
        }
        let expect_aa = self.flash_unlock_step == 0;
        if expect_aa {
            if offset == 0x555 && val == 0xAA {
                self.flash_unlock_step = 1;
            }
            return;
        }
        if self.flash_unlock_step == 1 {
            if offset == 0xAAA && val == 0x55 {
                self.flash_unlock_step = 2;
            } else if !(offset == 0x555 && val == 0xAA) {
                self.flash_unlock_step = 0;
                if self.flash_stage != 0 {
                    self.flash_stage = 0;
                }
            }
            return;
        }
        if offset != 0x555 {
            self.flash_unlock_step = 0;
            self.flash_stage = 0;
            return;
        }
        match self.flash_stage {
            0 => {
                self.flash_unlock_step = 0;
                match val {
                    0x80 => self.flash_stage = 2,
                    0x60 => self.flash_stage = 3,
                    0x77 => self.flash_stage = 4,
                    0x90 => self.flash_mode = 1,
                    0xA0 => {
                        self.flash_mode = 3;
                        self.program_written = false;
                        self.program_last = usize::MAX;
                    }
                    0xF0 => self.flash_exit_mode(),
                    _ => {}
                }
            }
            2 => {
                self.flash_unlock_step = 0;
                self.flash_stage = 0;
                match val {
                    0x10 => {
                        for sector in 0..8usize {
                            if !self.flash_sector_protected(sector) {
                                let start = sector * 0x20000;
                                self.flash[start..start + 0x20000].fill(0xFF);
                            }
                        }
                        self.ram_dirty = true;
                        self.flash_mode = 5;
                    }
                    0x30 => {
                        let sector = flat / 0x20000;
                        if !self.flash_sector_protected(sector) {
                            let start = sector * 0x20000;
                            self.flash[start..start + 0x20000].fill(0xFF);
                            self.ram_dirty = true;
                        }
                        self.flash_mode = 5;
                    }
                    _ => {}
                }
            }
            3 => {
                self.flash_unlock_step = 0;
                self.flash_stage = 0;
                match val {
                    0x04 => {
                        if self.flash_write_enable {
                            self.flash_hidden.fill(0xFF);
                            self.ram_dirty = true;
                            self.flash_mode = 5;
                        }
                    }
                    0xE0 => {
                        if self.flash_write_enable {
                            self.flash_mode = 4;
                            self.program_written = false;
                            self.program_last = usize::MAX;
                        }
                    }
                    0x40 => {
                        if self.flash_write_enable {
                            self.flash_sector0_protected = false;
                        }
                    }
                    0x20 => {
                        if self.flash_write_enable {
                            self.flash_sector0_protected = true;
                        }
                    }
                    _ => {}
                }
            }
            4 => {
                self.flash_unlock_step = 0;
                self.flash_stage = 0;
                if val == 0x77 {
                    self.flash_mode = 2;
                }
            }
            _ => {
                self.flash_unlock_step = 0;
                self.flash_stage = 0;
            }
        }
    }

    fn mmm01_lockmask(&self) -> u8 {
        self.mmm01_rom_bank_mask & 0x1E
    }

    fn mmm01_game_low_remapped(&self) -> usize {
        let low = self.mmm01_rom_bank_low as usize;
        if low & !(self.mmm01_lockmask() as usize) == 0 {
            low | 1
        } else {
            low
        }
    }

    fn mmm01_bank4000(&self) -> usize {
        let mid = if self.mmm01_multiplex {
            self.mmm01_ram_bank_low as usize
        } else {
            self.mmm01_rom_bank_mid as usize
        };
        ((self.mmm01_rom_bank_high as usize) << 7) | (mid << 5) | self.mmm01_game_low_remapped()
    }

    fn mmm01_bank0(&self) -> usize {
        let base_low = (self.mmm01_rom_bank_low & self.mmm01_lockmask()) as usize;
        if self.mmm01_multiplex {
            let mid = if self.mmm01_mode {
                self.mmm01_ram_bank_low as usize
            } else {
                (self.mmm01_ram_bank_low & self.mmm01_ram_bank_mask) as usize
            };
            ((self.mmm01_rom_bank_high as usize) << 7) | (mid << 5) | base_low
        } else {
            ((self.mmm01_rom_bank_high as usize) << 7)
                | ((self.mmm01_rom_bank_mid as usize) << 5)
                | base_low
        }
    }

    fn mmm01_read(&self, addr: u16) -> u8 {
        if !self.mmm01_mapped {
            let base = self.rom.len() - 0x8000;
            return self.rom[base + addr as usize];
        }
        let bank16 = if addr < 0x4000 {
            self.mmm01_bank0()
        } else {
            self.mmm01_bank4000()
        };
        let flat = (bank16 % self.rom_banks) * 0x4000 + (addr as usize & 0x3FFF);
        self.rom.get(flat).copied().unwrap_or(0xFF)
    }

    fn huc3_rtc_read_nibble(&self, idx: u8) -> u8 {
        match idx {
            0x10..=0x12 => {
                let v = self.huc3_minutes_total % 1440;
                ((v >> ((idx - 0x10) * 4)) & 0xF) as u8
            }
            0x13..=0x15 => {
                let v = self.huc3_minutes_total / 1440;
                ((v >> ((idx - 0x13) * 4)) & 0xF) as u8
            }
            _ => self.huc3_rtc_mem[idx as usize] & 0xF,
        }
    }

    fn huc3_rtc_write_nibble(&mut self, idx: u8, v: u8) {
        let v = v & 0xF;
        match idx {
            0x10..=0x12 => {
                let days = self.huc3_minutes_total / 1440;
                let cur = self.huc3_minutes_total % 1440;
                let shift = (idx - 0x10) as u32 * 4;
                let new = (cur & !(0xFu64 << shift)) | ((v as u64) << shift);
                self.huc3_minutes_total = days * 1440 + (new % 1440);
            }
            0x13..=0x15 => {
                let tod = self.huc3_minutes_total % 1440;
                let cur = self.huc3_minutes_total / 1440;
                let shift = (idx - 0x13) as u32 * 4;
                let new = (cur & !(0xFu64 << shift)) | ((v as u64) << shift);
                self.huc3_minutes_total = new * 1440 + tod;
            }
            _ => {
                self.huc3_rtc_mem[idx as usize] = v;
            }
        }
        self.ram_dirty = true;
    }

    fn huc3_execute(&mut self) {
        match self.huc3_mailbox_cmd {
            1 => {
                self.huc3_response = self.huc3_rtc_read_nibble(self.huc3_access_index);
                self.huc3_access_index = self.huc3_access_index.wrapping_add(1);
            }
            3 => {
                let idx = self.huc3_access_index;
                let arg = self.huc3_mailbox_arg;
                self.huc3_rtc_write_nibble(idx, arg);
                self.huc3_access_index = self.huc3_access_index.wrapping_add(1);
                self.huc3_response = 0;
            }
            4 => {
                self.huc3_access_index =
                    (self.huc3_access_index & 0xF0) | (self.huc3_mailbox_arg & 0x0F);
                self.huc3_response = 0;
            }
            5 => {
                self.huc3_access_index =
                    (self.huc3_access_index & 0x0F) | ((self.huc3_mailbox_arg & 0x0F) << 4);
                self.huc3_response = 0;
            }
            6 => {
                let ext = self.huc3_mailbox_arg;
                match ext {
                    0 => {
                        let tod = self.huc3_minutes_total % 1440;
                        let days = self.huc3_minutes_total / 1440;
                        for i in 0..3 {
                            self.huc3_rtc_mem[i] = ((tod >> (i * 4)) & 0xF) as u8;
                        }
                        for i in 0..4 {
                            self.huc3_rtc_mem[3 + i] = ((days >> (i * 4)) & 0xF) as u8;
                        }
                        self.huc3_response = 0;
                    }
                    1 => {
                        let buf_minutes = self.huc3_rtc_mem[0] as u64
                            | (self.huc3_rtc_mem[1] as u64) << 4
                            | (self.huc3_rtc_mem[2] as u64) << 8;
                        let buf_days = self.huc3_rtc_mem[3] as u64
                            | (self.huc3_rtc_mem[4] as u64) << 4
                            | (self.huc3_rtc_mem[5] as u64) << 8
                            | (self.huc3_rtc_mem[6] as u64) << 12;
                        let new_total = buf_days * 1440 + (buf_minutes % 1440);
                        let delta = new_total as i64 - self.huc3_minutes_total as i64;
                        let ev_minutes = self.huc3_rtc_mem[0x58] as u64
                            | (self.huc3_rtc_mem[0x59] as u64) << 4
                            | (self.huc3_rtc_mem[0x5A] as u64) << 8;
                        let ev_days = self.huc3_rtc_mem[0x5B] as u64
                            | (self.huc3_rtc_mem[0x5C] as u64) << 4
                            | (self.huc3_rtc_mem[0x5D] as u64) << 8
                            | (self.huc3_rtc_mem[0x5E] as u64) << 12;
                        let mut ev_total = (ev_days * 1440 + ev_minutes) as i64 - delta;
                        if ev_total < 0 {
                            ev_total = 0;
                        }
                        let ev_total = ev_total as u64;
                        for i in 0..3 {
                            self.huc3_rtc_mem[0x58 + i] = ((ev_total % 1440 >> (i * 4)) & 0xF) as u8;
                        }
                        for i in 0..4 {
                            self.huc3_rtc_mem[0x5B + i] = (((ev_total / 1440) >> (i * 4)) & 0xF) as u8;
                        }
                        self.huc3_minutes_total = new_total;
                        self.ram_dirty = true;
                        self.huc3_response = 0;
                    }
                    2 => {
                        self.huc3_response = 1;
                    }
                    0xE => {
                        if self.huc3_rtc_mem[0x27] == 1 && self.huc3_last_ext_cmd == 0xE {
                            self.huc3_tone_on = true;
                        } else if self.huc3_rtc_mem[0x27] != 1 {
                            self.huc3_tone_on = false;
                        }
                        self.huc3_response = 0;
                    }
                    _ => {
                        self.huc3_response = 0;
                    }
                }
                self.huc3_last_ext_cmd = ext;
            }
            _ => {
                self.huc3_response = 0;
            }
        }
    }

    fn huc3_read_ram(&self, addr: u16) -> u8 {
        match self.huc3_mode {
            0x0 | 0xA => {
                if self.ram_banks == 0 {
                    return 0xFF;
                }
                let bank = (self.ram_bank as usize & 0x03) % self.ram_banks;
                let offset = bank * 0x2000 + (addr as usize - 0xA000);
                self.ram.get(offset).copied().unwrap_or(0xFF)
            }
            0xC => 0x80 | ((self.huc3_mailbox_cmd & 0x07) << 4) | (self.huc3_response & 0x0F),
            0xD => 1,
            0xE => self.ir_input as u8,
            _ => 0xFF,
        }
    }

    fn huc3_write_ram(&mut self, addr: u16, val: u8) {
        match self.huc3_mode {
            0xA => {
                if self.ram_banks == 0 {
                    return;
                }
                let bank = (self.ram_bank as usize & 0x03) % self.ram_banks;
                let offset = bank * 0x2000 + (addr as usize - 0xA000);
                if let Some(slot) = self.ram.get_mut(offset) {
                    *slot = val;
                    self.ram_dirty = true;
                }
            }
            0xB => {
                self.huc3_mailbox_cmd = (val >> 4) & 0x07;
                self.huc3_mailbox_arg = val & 0x0F;
            }
            0xD => {
                if val & 1 == 0 {
                    self.huc3_execute();
                }
            }
            0xE => {
                self.ir_transmitter = val & 1 != 0;
            }
            _ => {}
        }
    }

    pub fn huc3_tone_on(&self) -> bool {
        self.huc3_tone_on
    }

    pub fn huc3_tone_select(&self) -> u8 {
        self.huc3_rtc_mem[0x26] & 0x03
    }

    fn camera_reg_write(&mut self, addr: u16, val: u8) {
        let idx = (addr & 0x7F) as usize;
        if idx == 0 {
            self.cam_regs[0] = val & 0x06;
            if val & 1 != 0 {
                if !self.cam_busy {
                    self.cam_busy = true;
                    let n_bit = (self.cam_regs[1] >> 7) & 1;
                    let exposure =
                        ((self.cam_regs[2] as u32) << 8) | self.cam_regs[3] as u32;
                    self.cam_clocks_left =
                        (32446 + if n_bit != 0 { 0 } else { 512 } + 16 * exposure) * 4;
                }
            } else {
                self.cam_busy = false;
                self.cam_clocks_left = 0;
            }
        } else {
            self.cam_regs[idx] = val;
        }
    }

    fn camera_scene(x: usize, y: usize) -> i32 {
        let horizon = 72.0 + (x as f32 * 0.049).sin() * 10.0;
        let mut v = if (y as f32) < horizon {
            (205.0 - y as f32 * 1.2).max(90.0) as i32
        } else {
            70
        };
        let dx = x as i32 - 92;
        let dy = y as i32 - 26;
        if dx * dx + dy * dy < 15 * 15 {
            v = 250;
        }
        if dx * dx + dy * dy < 7 * 7 {
            v = 255;
        }
        if y >= 100 && ((x / 8) + (y / 8)) % 2 == 0 {
            v = 35;
        }
        if x < 16 {
            v = 40;
        }
        v.clamp(0, 255)
    }

    fn camera_capture(&mut self) {
        let regs = self.cam_regs;
        let (p_bits, m_bits): (i32, i32) = match (regs[0] >> 1) & 3 {
            0 => (0x00, 0x01),
            1 => (0x01, 0x00),
            _ => (0x01, 0x02),
        };
        let n_bit = (regs[1] >> 7) & 1;
        let vh_bits = (regs[1] >> 5) & 3;
        let exposure = ((regs[2] as i32) << 8) | regs[3] as i32;
        let edge_alpha = [0.50f32, 0.75, 1.00, 1.25, 2.00, 3.00, 4.00, 5.00]
            [((regs[4] >> 4) & 7) as usize];
        let e3_bit = (regs[4] >> 7) & 1;
        let invert = (regs[4] >> 3) & 1 != 0;
        let mut buf = [[0i32; 120]; 128];
        for x in 0..128usize {
            for y in 0..120usize {
                let mut v = match &self.camera_frame {
                    Some(frame) => frame[y * 128 + x] as i32,
                    None => Self::camera_scene(x, y),
                };
                v = v * exposure / 0x300;
                v = 128 + (v - 128) / 8;
                v = v.clamp(0, 255);
                if invert {
                    v = 255 - v;
                }
                buf[x][y] = v - 128;
            }
        }
        let filtering_mode = (n_bit << 3) | (vh_bits << 1) | e3_bit;
        let mut temp = buf;
        match filtering_mode {
            0 => {
                for x in 0..128usize {
                    for y in 0..120usize {
                        let ms = temp[x][(y + 1).min(119)];
                        let px = temp[x][y];
                        let mut value = 0i32;
                        if p_bits & 1 != 0 {
                            value += px;
                        }
                        if p_bits & 2 != 0 {
                            value += ms;
                        }
                        if m_bits & 1 != 0 {
                            value -= px;
                        }
                        if m_bits & 2 != 0 {
                            value -= ms;
                        }
                        buf[x][y] = value.clamp(-128, 127);
                    }
                }
            }
            2 => {
                for x in 0..128usize {
                    for y in 0..120usize {
                        let mw = buf[x.saturating_sub(1)][y];
                        let me = buf[(x + 1).min(127)][y];
                        let px = buf[x][y];
                        temp[x][y] =
                            (px as f32 + ((2 * px - mw - me) as f32 * edge_alpha)) as i32;
                        temp[x][y] = temp[x][y].clamp(0, 255);
                    }
                }
                for x in 0..128usize {
                    for y in 0..120usize {
                        let ms = temp[x][(y + 1).min(119)];
                        let px = temp[x][y];
                        let mut value = 0i32;
                        if p_bits & 1 != 0 {
                            value += px;
                        }
                        if p_bits & 2 != 0 {
                            value += ms;
                        }
                        if m_bits & 1 != 0 {
                            value -= px;
                        }
                        if m_bits & 2 != 0 {
                            value -= ms;
                        }
                        buf[x][y] = value.clamp(-128, 127);
                    }
                }
            }
            0xE => {
                for x in 0..128usize {
                    for y in 0..120usize {
                        let ms = buf[x][(y + 1).min(119)];
                        let mn = buf[x][y.saturating_sub(1)];
                        let mw = buf[x.saturating_sub(1)][y];
                        let me = buf[(x + 1).min(127)][y];
                        let px = buf[x][y];
                        temp[x][y] =
                            (px as f32 + ((4 * px - mw - me - mn - ms) as f32 * edge_alpha))
                                as i32;
                        temp[x][y] = temp[x][y].clamp(-128, 127);
                    }
                }
                buf = temp;
            }
            1 => {
                buf = [[0i32; 120]; 128];
            }
            _ => {}
        }
        for ty in 0..14usize {
            for tx in 0..16usize {
                for row in 0..8usize {
                    let mut lo: u8 = 0;
                    let mut hi: u8 = 0;
                    for bit in 0..8usize {
                        let x = tx * 8 + bit;
                        let y = ty * 8 + row;
                        let value = buf[x][y + 4] + 128;
                        let base = 6 + ((y & 3) * 4 + (x & 3)) * 3;
                        let r0 = regs[base] as i32;
                        let r1 = regs[base + 1] as i32;
                        let r2 = regs[base + 2] as i32;
                        let code: i32 = if value < r0 {
                            0x00
                        } else if value < r1 {
                            0x40
                        } else if value < r2 {
                            0x80
                        } else {
                            0xC0
                        };
                        let outcolor = 3 - ((code >> 6) & 3);
                        if outcolor & 1 != 0 {
                            lo |= 1 << (7 - bit);
                        }
                        if outcolor & 2 != 0 {
                            hi |= 1 << (7 - bit);
                        }
                    }
                    let off = 0x100 + ty * 256 + tx * 16 + row * 2;
                    self.ram[off] = lo;
                    self.ram[off + 1] = hi;
                }
            }
        }
        self.ram_dirty = true;
    }

    fn tama5_is_24h(&self) -> bool {
        self.tama5_pages[1][0xA] & 1 != 0
    }

    fn tama5_rtc_read(&self, page: u8, idx: u8) -> u8 {
        match idx {
            0xD => self.tama5_page_reg & 0xF,
            0xE | 0xF => 0,
            _ => {
                if page == 0 {
                    match idx {
                        0 => self.t5_sec % 10,
                        1 => (self.t5_sec / 10) & 0x7,
                        2 => self.t5_min % 10,
                        3 => (self.t5_min / 10) & 0x7,
                        4 => self.t5_hour % 10,
                        5 => {
                            if self.tama5_is_24h() {
                                (self.t5_hour / 10) & 0x3
                            } else {
                                let h12 = if self.t5_hour % 12 == 0 {
                                    12
                                } else {
                                    self.t5_hour % 12
                                };
                                ((h12 / 10) & 0x1) | (((self.t5_hour >= 12) as u8) << 1)
                            }
                        }
                        6 => self.t5_weekday & 0x7,
                        7 => self.t5_day % 10,
                        8 => (self.t5_day / 10) & 0x3,
                        9 => self.t5_month % 10,
                        0xA => (self.t5_month / 10) & 0x1,
                        0xB => self.t5_year % 10,
                        0xC => (self.t5_year / 10) & 0xF,
                        _ => 0,
                    }
                } else {
                    self.tama5_pages[page as usize][idx as usize] & 0xF
                }
            }
        }
    }

    fn tama5_rtc_write(&mut self, page: u8, idx: u8, v: u8) {
        let v = v & 0xF;
        if idx >= 0xD {
            return;
        }
        if page == 0 {
            match idx {
                0 => self.t5_sec = (self.t5_sec / 10) * 10 + v,
                1 => self.t5_sec = (v & 0x7) * 10 + (self.t5_sec % 10),
                2 => self.t5_min = (self.t5_min / 10) * 10 + v,
                3 => self.t5_min = (v & 0x7) * 10 + (self.t5_min % 10),
                4 => self.t5_hour = (self.t5_hour / 10) * 10 + v,
                5 => {
                    if self.tama5_is_24h() {
                        self.t5_hour = (v & 0x3) * 10 + (self.t5_hour % 10);
                    } else if v & 0x2 != 0 {
                        self.t5_hour = (v & 0x1) * 10 + (self.t5_hour % 10) + 12;
                    } else {
                        self.t5_hour = (v & 0x1) * 10 + (self.t5_hour % 10);
                    }
                }
                6 => self.t5_weekday = v & 0x7,
                7 => self.t5_day = (self.t5_day / 10) * 10 + v,
                8 => self.t5_day = (v & 0x3) * 10 + (self.t5_day % 10),
                9 => self.t5_month = (self.t5_month / 10) * 10 + v,
                0xA => self.t5_month = (v & 0x1) * 10 + (self.t5_month % 10),
                0xB => self.t5_year = (self.t5_year / 10) * 10 + v,
                0xC => self.t5_year = v * 10 + (self.t5_year % 10),
                _ => {}
            }
        } else {
            let mask = [0x0u8, 0x0, 0xF, 0x7, 0xF, 0x3, 0x7, 0xF, 0x3, 0x0, 0x1, 0x3, 0x0][idx as usize];
            self.tama5_pages[page as usize][idx as usize] = v & mask;
        }
        self.ram_dirty = true;
    }

    fn tama5_tick_second(&mut self) {
        self.t5_sec += 1;
        if self.t5_sec < 60 {
            return;
        }
        self.t5_sec = 0;
        self.t5_min += 1;
        if self.t5_min < 60 {
            return;
        }
        self.t5_min = 0;
        self.t5_hour += 1;
        if self.t5_hour < 24 {
            return;
        }
        self.t5_hour = 0;
        self.t5_weekday = (self.t5_weekday + 1) % 7;
        let leap = self.t5_year % 4 == 0;
        let month_len = [
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ][(self.t5_month.max(1).min(12) - 1) as usize];
        self.t5_day += 1;
        if self.t5_day > month_len {
            self.t5_day = 1;
            self.t5_month += 1;
            if self.t5_month > 12 {
                self.t5_month = 1;
                self.t5_year = (self.t5_year + 1) % 100;
            }
        }
    }

    fn tama5_execute(&mut self, cmd: u8) {
        match cmd {
            0x00..=0x1F => {
                let byte = self.tama5_data_in_lo | (self.tama5_data_in_hi << 4);
                self.ram[(cmd & 0x1F) as usize] = byte;
                self.ram_dirty = true;
            }
            0x20..=0x3F => {
                let byte = self.ram[(cmd & 0x1F) as usize];
                self.tama5_data_out_lo = byte & 0xF;
                self.tama5_data_out_hi = byte >> 4;
            }
            0x40 => {
                self.tama5_page_reg &= !0x8;
            }
            0x41 => {
                self.tama5_page_reg |= 0x8;
                self.t5_sec = 0;
            }
            0x44 => {
                let v = (self.tama5_data_in_hi & 0xF) * 10 + (self.tama5_data_in_lo & 0xF);
                self.t5_min = v % 60;
            }
            0x45 => {
                let v = (self.tama5_data_in_hi & 0xF) * 10 + (self.tama5_data_in_lo & 0xF);
                self.t5_hour = v % 24;
            }
            0x46 => {
                self.tama5_data_out_lo = self.t5_min % 10;
                self.tama5_data_out_hi = (self.t5_min / 10) & 0xF;
            }
            0x47 => {
                self.tama5_data_out_lo = self.t5_hour % 10;
                self.tama5_data_out_hi = (self.t5_hour / 10) & 0xF;
            }
            0x50 => {
                self.tama5_page_reg &= !0x4;
            }
            0x51 => {
                self.tama5_page_reg |= 0x4;
            }
            0x80..=0x87 => {
                let page = (cmd >> 1) & 0x3;
                let rw = cmd & 1;
                let reg = self.tama5_data_in_lo & 0xF;
                self.tama5_page_reg = (self.tama5_page_reg & 0xC) | page;
                if rw != 0 {
                    self.tama5_data_out_lo = self.tama5_rtc_read(page, reg);
                    self.tama5_data_out_hi = 0;
                } else {
                    let v = self.tama5_data_in_hi & 0xF;
                    self.tama5_rtc_write(page, reg, v);
                }
            }
            _ => {}
        }
    }

    // mbc ram enable and disable, and read ram!
    pub fn read_ram(&self, addr: u16) -> u8 {
        self.last_read_open_bus.set(false);
        if self.mbc == MbcType::Tama5 {
            if addr != 0xA000 || !self.tama5_unlocked {
                return 0xFF;
            }
            return match self.tama5_reg_select {
                0xA => 0xF1,
                0xC => 0xF0 | (self.tama5_data_out_lo & 0xF),
                0xD => 0xF0 | (self.tama5_data_out_hi & 0xF),
                0x0 => 0xF0 | (self.tama5_bank_lo & 0xF),
                0x1 => 0xF0 | (self.tama5_bank_hi & 0xF),
                0x4 => 0xF0 | (self.tama5_data_in_lo & 0xF),
                0x5 => 0xF0 | (self.tama5_data_in_hi & 0xF),
                0x6 => 0xF0 | (self.tama5_cmd_hi & 0xF),
                0x7 => 0xF0 | (self.tama5_cmd_lo & 0xF),
                _ => 0xF0,
            };
        }
        if self.mbc == MbcType::PocketCam {
            if self.cam_regs_mapped {
                let idx = (addr & 0x7F) as usize;
                return if idx == 0 {
                    (self.cam_regs[0] & 0x06) | (self.cam_busy as u8)
                } else {
                    0x00
                };
            }
            if self.cam_busy {
                return 0x00;
            }
            if self.ram.is_empty() {
                return 0xFF;
            }
            let bank = (self.ram_bank as usize & 0x0F) % self.ram_banks.max(1);
            let offset = bank * 0x2000 + (addr as usize & 0x1FFF);
            return self.ram.get(offset).copied().unwrap_or(0xFF);
        }
        if self.mbc == MbcType::HuC3 {
            return self.huc3_read_ram(addr);
        }
        if self.mbc == MbcType::HuC1 && self.ir_mode {
            return 0xC0 | (self.ir_input as u8);
        }
        if !self.ram_enabled && self.mbc != MbcType::HuC1 {
            self.last_read_open_bus.set(true);
            return 0xFF;
        }
        if self.mbc == MbcType::Mbc6 {
            let bank = if addr < 0xB000 {
                self.mbc6_ram_bank_a
            } else {
                self.mbc6_ram_bank_b
            };
            let banks4k = (self.ram.len() / 0x1000).max(1);
            let offset = (bank as usize & 0x07) % banks4k * 0x1000 + (addr as usize & 0x0FFF);
            return self.ram.get(offset).copied().unwrap_or(0xFF);
        }
        if self.mbc == MbcType::Mbc7 {
            if !self.mbc7_secondary_enable || addr >= 0xB000 {
                return 0xFF;
            }
            return match (addr >> 4) & 0x0F {
                2 => (self.mbc7_x_latch & 0xFF) as u8,
                3 => (self.mbc7_x_latch >> 8) as u8,
                4 => (self.mbc7_y_latch & 0xFF) as u8,
                5 => (self.mbc7_y_latch >> 8) as u8,
                6 => 0x00,
                8 => {
                    (self.eeprom_do as u8)
                        | ((self.eeprom_di as u8) << 1)
                        | ((self.eeprom_clk as u8) << 6)
                        | ((self.eeprom_cs as u8) << 7)
                }
                _ => 0xFF,
            };
        }
        if let Some(index) = self.rtc_register_selected() {
            return self.rtc_latched[index];
        }
        if self.mbc3_rtc_mapped_invalid() || self.mbc3_ram_bank_invalid() {
            self.last_read_open_bus.set(true);
            return 0xFF;
        }
        if self.ram.is_empty() {
            self.last_read_open_bus.set(true);
            return 0xFF;
        }

        match self.mbc {
            MbcType::Mbc2 => {
                let idx = (addr as usize) & 0x01FF;
                0xF0 | (self.ram[idx] & 0x0F)
            }
            _ => {
                let bank = self.effective_ram_bank();
                let mut offset = bank * 0x2000 + (addr as usize - 0xA000);
                if self.ram.len().is_power_of_two() && !self.ram.is_empty() {
                    offset &= self.ram.len() - 1;
                }
                self.ram.get(offset).copied().unwrap_or(0xFF)
            }
        }
    }

    // ram write gate and mbc7 eeprom stuff!
    pub fn write_ram(&mut self, addr: u16, val: u8) {
        if self.mbc == MbcType::Tama5 {
            if addr == 0xA001 {
                self.tama5_reg_select = val & 0x0F;
                if self.tama5_reg_select == 0xA {
                    self.tama5_unlocked = true;
                }
                return;
            }
            if addr != 0xA000 || !self.tama5_unlocked {
                return;
            }
            match self.tama5_reg_select {
                0x0 => self.tama5_bank_lo = val & 0x0F,
                0x1 => self.tama5_bank_hi = val & 0x01,
                0x4 => self.tama5_data_in_lo = val & 0x0F,
                0x5 => self.tama5_data_in_hi = val & 0x0F,
                0x6 => self.tama5_cmd_hi = val & 0x0F,
                0x7 => {
                    self.tama5_cmd_lo = val & 0x0F;
                    let cmd = (self.tama5_cmd_hi << 4) | (val & 0x0F);
                    self.tama5_execute(cmd);
                }
                _ => {}
            }
            return;
        }
        if self.mbc == MbcType::PocketCam {
            if self.cam_regs_mapped {
                self.camera_reg_write(addr, val);
                return;
            }
            if self.cam_busy {
                return;
            }
        }
        if self.mbc == MbcType::HuC3 {
            self.huc3_write_ram(addr, val);
            return;
        }
        if self.mbc == MbcType::HuC1 && self.ir_mode {
            self.ir_transmitter = val & 1 != 0;
            return;
        }
        if !self.ram_enabled && self.mbc != MbcType::HuC1 {
            return;
        }
        if self.mbc == MbcType::Mbc6 {
            let bank = if addr < 0xB000 {
                self.mbc6_ram_bank_a
            } else {
                self.mbc6_ram_bank_b
            };
            let banks4k = (self.ram.len() / 0x1000).max(1);
            let offset = (bank as usize & 0x07) % banks4k * 0x1000 + (addr as usize & 0x0FFF);
            if let Some(slot) = self.ram.get_mut(offset) {
                *slot = val;
                self.ram_dirty = true;
            }
            return;
        }
        if self.mbc == MbcType::Mbc7 {
            if !self.mbc7_secondary_enable || addr >= 0xB000 {
                return;
            }
            match (addr >> 4) & 0x0F {
                0 => {
                    if val == 0x55 {
                        self.mbc7_latch_ready = true;
                        self.mbc7_x_latch = 0x8000;
                        self.mbc7_y_latch = 0x8000;
                    }
                }
                1 => {
                    if val == 0xAA && self.mbc7_latch_ready {
                        self.mbc7_latch_ready = false;
                        self.mbc7_x_latch =
                            (0x81D0 - (112.0f32 * self.accel_x).round() as i32).clamp(0, 0xFFFF)
                                as u16;
                        self.mbc7_y_latch =
                            (0x81D0 - (112.0f32 * self.accel_y).round() as i32).clamp(0, 0xFFFF)
                                as u16;
                    }
                }
                8 => self.eeprom_write_pins(val),
                _ => {}
            }
            return;
        }
        if let Some(index) = self.rtc_register_selected() {
            self.write_rtc_register(index, val);
            self.ram_dirty = true;
            return;
        }
        if self.mbc3_rtc_mapped_invalid() || self.mbc3_ram_bank_invalid() {
            return;
        }
        if self.ram.is_empty() {
            return;
        }

        match self.mbc {
            MbcType::Mbc2 => {
                let idx = (addr as usize) & 0x01FF;
                self.ram[idx] = val & 0x0F;
                self.ram_dirty = true;
            }
            _ => {
                let bank = self.effective_ram_bank();
                let mut offset = bank * 0x2000 + (addr as usize - 0xA000);
                if self.ram.len().is_power_of_two() && !self.ram.is_empty() {
                    offset &= self.ram.len() - 1;
                }
                if let Some(slot) = self.ram.get_mut(offset) {
                    *slot = val;
                    self.ram_dirty = true;
                }
            }
        }
    }

    pub fn load_ram_flat(&mut self, data: &[u8]) {
        for b in self.ram.iter_mut() {
            *b = 0;
        }
        let n = data.len().min(self.ram.len());
        self.ram[..n].copy_from_slice(&data[..n]);
        self.ram_dirty = true;
    }

    pub fn bess_mbc_pairs(&self) -> Vec<(u16, u8)> {
        let ram_en = if self.ram_enabled { 0x0A } else { 0x00 };
        match self.mbc {
            MbcType::Mbc1 => vec![
                (0x0000, ram_en),
                (0x2000, self.rom_bank_low as u8),
                (0x4000, self.rom_bank_high),
                (0x6000, self.banking_mode & 1),
            ],
            MbcType::Mbc2 => vec![(0x0000, ram_en), (0x0100, self.rom_bank_low as u8)],
            MbcType::Mbc3 => vec![
                (0x0000, ram_en),
                (0x2000, self.rom_bank_low as u8),
                (0x4000, self.ram_bank),
            ],
            MbcType::Mbc5 => vec![
                (0x0000, ram_en),
                (0x2000, self.rom_bank_low as u8),
                (0x3000, self.rom_bank_high),
                (0x4000, self.ram_bank),
            ],
            MbcType::PocketCam => vec![
                (0x0000, ram_en),
                (0x2000, self.rom_bank_low as u8),
                (0x4000, self.ram_bank | if self.cam_regs_mapped { 0x10 } else { 0 }),
            ],
            MbcType::Mbc7 => vec![
                (0x0000, ram_en),
                (0x2000, self.rom_bank_low as u8),
                (0x4000, if self.mbc7_secondary_enable { 0x40 } else { 0 }),
            ],
            MbcType::Mmm01 => {
                let p0 = (
                    0x2000,
                    (self.mmm01_rom_bank_low & (self.mmm01_rom_bank_mask << 1))
                        | (self.mmm01_rom_bank_mid << 5),
                );
                let p1 = (
                    0x6000,
                    (self.mmm01_mode as u8)
                        | (self.mmm01_rom_bank_mask << 2)
                        | ((self.mmm01_multiplex as u8) << 6),
                );
                let p2 = (
                    0x4000,
                    self.mmm01_ram_bank_low
                        | (self.mmm01_ram_bank_high << 2)
                        | (self.mmm01_rom_bank_high << 4)
                        | ((self.mmm01_mode_disable as u8) << 6),
                );
                let p3 = (
                    0x0000,
                    ram_en
                        | (self.mmm01_ram_bank_mask << 4)
                        | (((!self.mmm01_mapped) as u8) << 6),
                );
                let p4 = (
                    0x2000,
                    self.mmm01_rom_bank_low & !(self.mmm01_rom_bank_mask << 1),
                );
                vec![p0, p1, p2, p3, p4, p1, p2, p3]
            }
            MbcType::HuC1 => vec![
                (0x0000, if self.ir_mode { 0x0E } else { 0x00 }),
                (0x2000, self.rom_bank_low as u8),
                (0x4000, self.rom_bank_high),
            ],
            MbcType::HuC3 => vec![
                (0x0000, self.huc3_mode),
                (0x2000, self.rom_bank_low as u8),
                (0x4000, self.ram_bank),
            ],
            _ => Vec::new(),
        }
    }

    pub fn bess_rtc_state(&self) -> Option<([u8; 5], [u8; 5])> {
        if self.mbc != MbcType::Mbc3 || !self.has_rtc {
            return None;
        }
        let enc = |sec: u8, min: u8, hr: u8, day: u16, halt: bool, carry: bool| {
            [
                sec,
                min,
                hr,
                (day & 0xFF) as u8,
                ((day >> 8) & 1) as u8 | if halt { 0x40 } else { 0 } | if carry { 0x80 } else { 0 },
            ]
        };
        let real = enc(
            self.rtc_seconds,
            self.rtc_minutes,
            self.rtc_hours,
            self.rtc_day,
            self.rtc_halt,
            self.rtc_day_carry,
        );
        let (ls, lm, lh, ld, lhalt, lcarry) = decode_rtc_registers(&self.rtc_latched);
        let latched = enc(ls, lm, lh, ld, lhalt, lcarry);
        Some((real, latched))
    }

    pub fn set_bess_rtc_state(&mut self, real: [u8; 5], latched: [u8; 5]) {
        if self.mbc != MbcType::Mbc3 {
            return;
        }
        self.rtc_seconds = real[0];
        self.rtc_minutes = real[1];
        self.rtc_hours = real[2];
        self.rtc_day = real[3] as u16 | (((real[4] & 0x01) as u16) << 8);
        self.rtc_halt = real[4] & 0x40 != 0;
        self.rtc_day_carry = real[4] & 0x80 != 0;
        self.rtc_latched = encode_rtc_registers(
            latched[0],
            latched[1],
            latched[2],
            latched[3] as u16 | (((latched[4] & 0x01) as u16) << 8),
            latched[4] & 0x40 != 0,
            latched[4] & 0x80 != 0,
        );
        self.rtc_latch_armed = false;
    }

    pub fn bess_mbc7_state(&self) -> Option<(u8, u8, u16, u16, u16, u16)> {
        if self.mbc != MbcType::Mbc7 {
            return None;
        }
        let flags = (self.mbc7_latch_ready as u8)
            | ((self.eeprom_do as u8) << 1)
            | ((self.eeprom_di as u8) << 2)
            | ((self.eeprom_clk as u8) << 3)
            | ((self.eeprom_cs as u8) << 4)
            | ((self.eeprom_write_enabled as u8) << 5);
        Some((
            flags,
            self.eeprom_argument_bits_left,
            self.eeprom_command,
            self.eeprom_read_bits,
            self.mbc7_x_latch,
            self.mbc7_y_latch,
        ))
    }

    pub fn set_bess_mbc7_state(
        &mut self,
        flags: u8,
        arg_bits: u8,
        cmd: u16,
        read_bits: u16,
        x: u16,
        y: u16,
    ) {
        if self.mbc != MbcType::Mbc7 {
            return;
        }
        self.mbc7_latch_ready = flags & 0x01 != 0;
        self.eeprom_do = flags & 0x02 != 0;
        self.eeprom_di = flags & 0x04 != 0;
        self.eeprom_clk = flags & 0x08 != 0;
        self.eeprom_cs = flags & 0x10 != 0;
        self.eeprom_write_enabled = flags & 0x20 != 0;
        self.eeprom_argument_bits_left = arg_bits;
        self.eeprom_command = cmd;
        self.eeprom_read_bits = read_bits;
        self.mbc7_x_latch = x;
        self.mbc7_y_latch = y;
    }

    pub fn debug_read_ram(&self, bank: usize, addr: u16) -> u8 {
        if !(0xA000..=0xBFFF).contains(&addr) || self.ram.is_empty() {
            return 0xFF;
        }
        let bank = bank % (self.ram.len() / 0x2000).max(1);
        let offset = bank * 0x2000 + (addr as usize - 0xA000);
        self.ram.get(offset).copied().unwrap_or(0xFF)
    }

    pub fn debug_ram_bank(&self) -> usize {
        self.effective_ram_bank()
    }

    pub fn write_ram_banked(&mut self, bank: u8, addr: u16, val: u8) {
        if !(0xA000..=0xBFFF).contains(&addr) || self.ram.is_empty() {
            return;
        }
        let bank = (bank as usize) % (self.ram.len() / 0x2000).max(1);
        let offset = bank * 0x2000 + (addr as usize - 0xA000);
        if let Some(slot) = self.ram.get_mut(offset) {
            *slot = val;
            self.ram_dirty = true;
        }
    }

    #[inline]
    pub fn rtc_tick_needed(&self) -> bool {
        self.has_rtc
            || matches!(
                self.mbc,
                MbcType::Tama5 | MbcType::PocketCam | MbcType::HuC3
            )
    }

    pub fn tick_rtc_t_cycles(&mut self, cycles: u8) {
        if self.mbc == MbcType::Tama5 {
            if self.tama5_page_reg & 0x08 != 0 {
                self.t5_prescaler += cycles as u32;
                while self.t5_prescaler >= 4194304 {
                    self.t5_prescaler -= 4194304;
                    self.tama5_tick_second();
                }
            }
            return;
        }
        if self.mbc == MbcType::PocketCam {
            if self.cam_busy {
                self.cam_clocks_left = self.cam_clocks_left.saturating_sub(cycles as u32);
                if self.cam_clocks_left == 0 {
                    self.cam_busy = false;
                    self.camera_capture();
                }
            }
            return;
        }
        if self.mbc == MbcType::HuC3 {
            self.huc3_prescaler += cycles as u32;
            while self.huc3_prescaler >= 4194304 * 60 {
                self.huc3_prescaler -= 4194304 * 60;
                self.huc3_minutes_total += 1;
            }
            return;
        }
        if !self.has_rtc || self.rtc_halt {
            return;
        }
        self.rtc_prescaler += cycles as u16;
        while self.rtc_prescaler >= 128 {
            self.rtc_prescaler -= 128;
            self.rtc_subsecond_t += 1;
            if self.rtc_subsecond_t == 32_768 {
                self.rtc_subsecond_t = 0;
                self.advance_rtc_seconds(1);
            }
        }
    }

    fn tick_one_second(&mut self) {
        if self.rtc_seconds == 59 {
            self.rtc_seconds = 0;
            if self.rtc_minutes == 59 {
                self.rtc_minutes = 0;
                if self.rtc_hours == 23 {
                    self.rtc_hours = 0;
                    self.rtc_day += 1;
                    if self.rtc_day == 512 {
                        self.rtc_day = 0;
                        self.rtc_day_carry = true;
                    }
                } else {
                    self.rtc_hours = (self.rtc_hours + 1) & 0x1F;
                }
            } else {
                self.rtc_minutes = (self.rtc_minutes + 1) & 0x3F;
            }
        } else {
            self.rtc_seconds = (self.rtc_seconds + 1) & 0x3F;
        }
    }

    fn advance_rtc_seconds(&mut self, seconds: u64) {
        if self.rtc_seconds < 60 && self.rtc_minutes < 60 && self.rtc_hours < 24 {
            let second_of_day = self.rtc_hours as u64 * 3600
                + self.rtc_minutes as u64 * 60
                + self.rtc_seconds as u64
                + seconds;
            self.rtc_seconds = (second_of_day % 60) as u8;
            self.rtc_minutes = ((second_of_day / 60) % 60) as u8;
            self.rtc_hours = ((second_of_day / 3600) % 24) as u8;
            let days = self.rtc_day as u64 + second_of_day / 86_400;
            if days > 511 {
                self.rtc_day_carry = true;
            }
            self.rtc_day = (days % 512) as u16;
        } else {
            for _ in 0..seconds {
                self.tick_one_second();
            }
        }
    }

    fn latch_rtc(&mut self) {
        if !self.has_rtc {
            return;
        }
        self.rtc_latched = encode_rtc_registers(
            self.rtc_seconds,
            self.rtc_minutes,
            self.rtc_hours,
            self.rtc_day,
            self.rtc_halt,
            self.rtc_day_carry,
        );
        self.ram_dirty = true;
    }

    fn write_rtc_register(&mut self, index: usize, val: u8) {
        match index {
            0 => {
                self.rtc_seconds = val & 0x3F;
                self.rtc_subsecond_t = 0;
                self.rtc_prescaler = 0;
            }
            1 => self.rtc_minutes = val & 0x3F,
            2 => self.rtc_hours = val & 0x1F,
            3 => self.rtc_day = (self.rtc_day & 0x100) | val as u16,
            4 => {
                self.rtc_day = (self.rtc_day & 0x00FF) | ((val as u16 & 0x01) << 8);
                self.rtc_halt = val & 0x40 != 0;
                self.rtc_day_carry = val & 0x80 != 0;
            }
            _ => {}
        }
    }

    fn rtc_register_selected(&self) -> Option<usize> {
        if self.has_rtc && self.mbc == MbcType::Mbc3 && self.ram_bank & 0x08 != 0 {
            let bank = self.ram_bank & 0x07;
            if bank <= 4 {
                return Some(bank as usize);
            }
        }
        None
    }

    fn mbc3_rtc_mapped_invalid(&self) -> bool {
        self.has_rtc
            && self.mbc == MbcType::Mbc3
            && self.ram_bank & 0x08 != 0
            && (self.ram_bank & 0x07) > 4
    }

    fn mbc3_ram_bank_invalid(&self) -> bool {
        self.has_rtc
            && self.mbc == MbcType::Mbc3
            && !self.mbc30
            && self.ram_bank & 0x08 == 0
            && (self.ram_bank & 0x07) > 3
    }

    fn effective_ram_bank(&self) -> usize {
        if self.ram_banks == 0 {
            return 0;
        }
        match self.mbc {
            MbcType::Mbc1 => {
                if self.banking_mode == 0 || self.mbc1_multicart {
                    0
                } else {
                    (self.rom_bank_high as usize) % self.ram_banks
                }
            }
            MbcType::Mbc3 => (self.ram_bank as usize & 0x07) % self.ram_banks,
            MbcType::Mmm01 => {
                let bank = if self.mmm01_multiplex {
                    ((self.mmm01_ram_bank_high as usize) << 2) | self.mmm01_rom_bank_mid as usize
                } else if self.mmm01_mode {
                    ((self.mmm01_ram_bank_high as usize) << 2) | self.mmm01_ram_bank_low as usize
                } else {
                    ((self.mmm01_ram_bank_high as usize) << 2)
                        | (self.mmm01_ram_bank_low & self.mmm01_ram_bank_mask) as usize
                };
                bank % self.ram_banks
            }
            MbcType::Mbc5 => (self.ram_bank as usize & 0x0F) % self.ram_banks,
            MbcType::HuC1 => (self.ram_bank as usize) % self.ram_banks,
            MbcType::PocketCam => (self.ram_bank as usize & 0x0F) % self.ram_banks,
            MbcType::Ems => {
                if self.banking_mode == 0 {
                    0
                } else {
                    (self.rom_bank_high as usize) % self.ram_banks
                }
            }
            _ => 0,
        }
    }
}

fn rtc_epoch_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn rtc_seed_from_epoch(secs: u64) -> (u8, u8, u8, u16) {
    let seconds = (secs % 60) as u8;
    let minutes = ((secs / 60) % 60) as u8;
    let hours = ((secs / 3600) % 24) as u8;
    let day = ((secs / 86_400) % 512) as u16;
    (seconds, minutes, hours, day)
}

fn encode_rtc_registers(
    seconds: u8,
    minutes: u8,
    hours: u8,
    day: u16,
    halt: bool,
    day_carry: bool,
) -> [u8; 5] {
    [
        seconds & 0x3F,
        minutes & 0x3F,
        hours & 0x1F,
        (day & 0xFF) as u8,
        ((day >> 8) & 0x01) as u8 | u8::from(halt) << 6 | u8::from(day_carry) << 7,
    ]
}

fn decode_rtc_registers(regs: &[u8]) -> (u8, u8, u8, u16, bool, bool) {
    let day = regs[3] as u16 | (((regs[4] & 0x01) as u16) << 8);
    (
        regs[0] & 0x3F,
        regs[1] & 0x3F,
        regs[2] & 0x1F,
        day,
        regs[4] & 0x40 != 0,
        regs[4] & 0x80 != 0,
    )
}


pub const TITLE_CHECKS: [u8; 79] = [
    0x00, 0x88, 0x16, 0x36, 0xD1, 0xDB, 0xF2, 0x3C, 0x8C, 0x92, 0x3D, 0x5C, 0x58, 0xC9, 0x3E, 0x70,
    0x1D, 0x59, 0x69, 0x19, 0x35, 0xA8, 0x14, 0xAA, 0x75, 0x95, 0x99, 0x34, 0x6F, 0x15, 0xFF, 0x97,
    0x4B, 0x90, 0x17, 0x10, 0x39, 0xF7, 0xF6, 0xA2, 0x49, 0x4E, 0x43, 0x68, 0xE0, 0x8B, 0xF0, 0xCE,
    0x0C, 0x29, 0xE8, 0xB7, 0x86, 0x9A, 0x52, 0x01, 0x9D, 0x71, 0x9C, 0xBD, 0x5D, 0x6D, 0x67, 0x3F,
    0x6B, 0xB3, 0x46, 0x28, 0xA5, 0xC6, 0xD3, 0x27, 0x61, 0x18, 0x66, 0x6A, 0xBF, 0x0D, 0xF4,
];
pub const AMBIGUOUS_START: usize = 65;
pub const AMBIGUOUS_RESOLUTION: [[u8; 256]; 14] = [
    [
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
        65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65, 65,
    ],
    [
        86, 0, 83, 89, 82, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 78, 0, 87, 70, 0, 0, 0, 0,
        75, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 73, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 66, 0, 0, 0, 0, 88, 0, 0, 0, 0, 0,
        0, 0, 67, 0, 0, 0, 0, 0, 77, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 71,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 68, 0, 0, 81,
        0, 0, 0, 0, 0, 0, 69, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 72, 0, 0,
        0, 0, 0, 0, 0, 74, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 79, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        91, 0, 0, 0, 0, 0, 79, 75, 71, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 93, 0, 0, 0, 0, 0, 0, 0,
        89, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 69, 0, 0, 0, 0, 67, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 85, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 81, 0, 0, 0, 0, 0, 83, 77,
        87, 73, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 80, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 74, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 89, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 68, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 86, 0, 0, 0,
        0, 0, 71, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 77, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 83, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 92, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        73, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 69, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 93, 85,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        81, 0, 0, 77, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 89, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 75, 0, 0, 0, 0, 0, 0,
        0, 0, 70, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 90, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 85, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 83, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 71, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 77, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 89, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 93, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 79, 0, 0, 0, 72, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 86, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 81, 0, 73, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        92, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 74, 0, 0, 0, 0, 0, 0, 83, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 85, 0, 75, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        76, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 87, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 89, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 77, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        91, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 78, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
];
pub const AMBIGUOUS_MISS_COUNT: [[u16; 256]; 14] = [
    [
        17, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35,
        35, 35, 35, 21, 35, 35, 35, 35, 14, 35, 26, 35, 35, 35, 11, 29,
        35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35,
        35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 30,
        33, 35, 0, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35,
        35, 35, 2, 35, 35, 1, 35, 35, 35, 35, 35, 35, 35, 35, 35, 22,
        35, 35, 35, 35, 4, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35,
        35, 35, 35, 35, 35, 35, 35, 35, 35, 34, 35, 35, 8, 35, 35, 35,
        35, 35, 35, 35, 35, 35, 35, 35, 9, 35, 35, 35, 35, 35, 35, 35,
        10, 35, 35, 35, 18, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35,
        7, 35, 35, 35, 35, 35, 35, 35, 35, 3, 35, 5, 35, 35, 35, 6,
        35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35,
        35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 16, 35, 35, 35, 35,
        35, 35, 35, 35, 35, 35, 35, 35, 13, 35, 35, 35, 35, 35, 35, 35,
        12, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 23, 35, 35,
        35, 35, 25, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 35, 15,
    ],
    [
        20, 28, 17, 23, 16, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 12, 28, 21, 4, 28, 28, 28, 28,
        9, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 7, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
        28, 28, 28, 28, 28, 0, 28, 28, 28, 28, 22, 28, 28, 28, 28, 28,
        28, 28, 1, 28, 28, 28, 28, 28, 11, 28, 28, 28, 28, 28, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 5,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 2, 28, 28, 15,
        28, 28, 28, 28, 28, 28, 3, 28, 28, 28, 28, 28, 28, 28, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 6, 28, 28,
        28, 28, 28, 28, 28, 8, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 13, 28, 28, 28, 28, 28, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
        14, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    ],
    [
        12, 14, 14, 14, 14, 14, 6, 4, 2, 14, 14, 14, 14, 14, 14, 14,
        14, 14, 14, 14, 14, 14, 14, 14, 13, 14, 14, 14, 14, 14, 14, 14,
        11, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
        14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
        14, 1, 14, 14, 14, 14, 0, 14, 14, 14, 14, 14, 14, 14, 14, 14,
        14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
        14, 14, 14, 14, 14, 14, 14, 14, 9, 14, 14, 14, 14, 14, 14, 14,
        14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
        14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
        14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
        14, 14, 14, 14, 14, 14, 14, 14, 7, 14, 14, 14, 14, 14, 8, 5,
        10, 3, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
        14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
        14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
        14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
        14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
    ],
    [
        9, 9, 9, 9, 9, 9, 4, 9, 9, 9, 9, 9, 9, 9, 9, 9,
        9, 9, 2, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9,
        9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 7, 9, 9, 9, 9,
        9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9,
        9, 0, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 6, 9, 9, 9,
        9, 9, 1, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9,
        9, 9, 9, 9, 9, 9, 9, 9, 3, 9, 9, 9, 9, 9, 9, 9,
        9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9,
        9, 9, 9, 9, 9, 9, 5, 9, 9, 9, 9, 9, 9, 9, 9, 9,
        9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9,
        9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 8, 9,
        9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9,
        9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9,
        9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9,
        9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9,
        9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9,
    ],
    [
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        1, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        7, 0, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 6, 4,
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        3, 7, 7, 2, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 5, 7,
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
        7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7,
    ],
    [
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 1, 5, 5, 5, 5, 5, 5,
        5, 5, 0, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 4, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 3, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 2, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5,
    ],
    [
        4, 4, 4, 4, 4, 4, 4, 2, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 0, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 1, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
    ],
    [
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 1, 4, 4, 4, 0, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 2, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
    ],
    [
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 1, 3, 0, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
    ],
    [
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        2, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 0, 3, 3, 3, 3, 3, 3, 1, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
        3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3,
    ],
    [
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 0, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    ],
    [
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        0, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    ],
    [
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 0, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    ],
    [
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 0, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    ],
];
pub const PALETTE_INDEX_FLAGS: [u8; 94] = [
    0x7C, 0x08, 0x12, 0xA3, 0xA2, 0x07, 0x87, 0x4B, 0x20, 0x12, 0x65, 0xA8, 0x16, 0xA9, 0x86, 0xB1,
    0x68, 0xA0, 0x87, 0x66, 0x12, 0xA1, 0x30, 0x3C, 0x12, 0x85, 0x12, 0x64, 0x1B, 0x07, 0x06, 0x6F,
    0x6E, 0x6E, 0xAE, 0xAF, 0x6F, 0xB2, 0xAF, 0xB2, 0xA8, 0xAB, 0x6F, 0xAF, 0x86, 0xAE, 0xA2, 0xA2,
    0x12, 0xAF, 0x13, 0x12, 0xA1, 0x6E, 0xAF, 0xAF, 0xAD, 0x06, 0x4C, 0x6E, 0xAF, 0xAF, 0x12, 0x7C,
    0xAC, 0xA8, 0x6A, 0x6E, 0x13, 0xA0, 0x2D, 0xA8, 0x2B, 0xAC, 0x64, 0xAC, 0x6D, 0x87, 0xBC, 0x60,
    0xB4, 0x13, 0x72, 0x7C, 0xB5, 0xAE, 0xAE, 0x7C, 0x7C, 0x65, 0xA2, 0x6C, 0x64, 0x85,
];
pub const PALETTE_OFFSETS: [u8; 96] = [
    0x80, 0xB0, 0x40, 0x88, 0x20, 0x68, 0xDE, 0x00, 0x70, 0xDE, 0x20, 0x78, 0x20, 0x20, 0x38, 0x20,
    0xB0, 0x90, 0x20, 0xB0, 0xA0, 0xE0, 0xB0, 0xC0, 0x98, 0xB6, 0x48, 0x80, 0xE0, 0x50, 0x1E, 0x1E,
    0x58, 0x20, 0xB8, 0xE0, 0x88, 0xB0, 0x10, 0x20, 0x00, 0x10, 0x20, 0xE0, 0x18, 0xE0, 0x18, 0x00,
    0x18, 0xE0, 0x20, 0xA8, 0xE0, 0x20, 0x18, 0xE0, 0x00, 0x20, 0x18, 0xD8, 0xC8, 0x18, 0xE0, 0x00,
    0xE0, 0x40, 0x28, 0x28, 0x28, 0x18, 0xE0, 0x60, 0x20, 0x18, 0xE0, 0x00, 0x00, 0x08, 0xE0, 0x18,
    0x30, 0xD0, 0xD0, 0xD0, 0x20, 0xE0, 0xE8, 0xFF, 0x7F, 0xBF, 0x32, 0xD0, 0x00, 0x00, 0x00, 0x9F,
];
pub const PALETTE_BYTES: [u8; 240] = [
    0xFF, 0x7F, 0xBF, 0x32, 0xD0, 0x00, 0x00, 0x00, 0x9F, 0x63, 0x79, 0x42, 0xB0, 0x15, 0xCB, 0x04,
    0xFF, 0x7F, 0x31, 0x6E, 0x4A, 0x45, 0x00, 0x00, 0xFF, 0x7F, 0xEF, 0x1B, 0x00, 0x02, 0x00, 0x00,
    0xFF, 0x7F, 0x1F, 0x42, 0xF2, 0x1C, 0x00, 0x00, 0xFF, 0x7F, 0x94, 0x52, 0x4A, 0x29, 0x00, 0x00,
    0xFF, 0x7F, 0xFF, 0x03, 0x2F, 0x01, 0x00, 0x00, 0xFF, 0x7F, 0xEF, 0x03, 0xD6, 0x01, 0x00, 0x00,
    0xFF, 0x7F, 0xB5, 0x42, 0xC8, 0x3D, 0x00, 0x00, 0x74, 0x7E, 0xFF, 0x03, 0x80, 0x01, 0x00, 0x00,
    0xFF, 0x67, 0xAC, 0x77, 0x13, 0x1A, 0x6B, 0x2D, 0xD6, 0x7E, 0xFF, 0x4B, 0x75, 0x21, 0x00, 0x00,
    0xFF, 0x53, 0x5F, 0x4A, 0x52, 0x7E, 0x00, 0x00, 0xFF, 0x4F, 0xD2, 0x7E, 0x4C, 0x3A, 0xE0, 0x1C,
    0xED, 0x03, 0xFF, 0x7F, 0x5F, 0x25, 0x00, 0x00, 0x6A, 0x03, 0x1F, 0x02, 0xFF, 0x03, 0xFF, 0x7F,
    0xFF, 0x7F, 0xDF, 0x01, 0x12, 0x01, 0x00, 0x00, 0x1F, 0x23, 0x5F, 0x03, 0xF2, 0x00, 0x09, 0x00,
    0xFF, 0x7F, 0xEA, 0x03, 0x1F, 0x01, 0x00, 0x00, 0x9F, 0x29, 0x1A, 0x00, 0x0C, 0x00, 0x00, 0x00,
    0xFF, 0x7F, 0x7F, 0x02, 0x1F, 0x00, 0x00, 0x00, 0xFF, 0x7F, 0xE0, 0x03, 0x06, 0x02, 0x20, 0x01,
    0xFF, 0x7F, 0xEB, 0x7E, 0x1F, 0x00, 0x00, 0x7C, 0xFF, 0x7F, 0xFF, 0x3F, 0x00, 0x7E, 0x1F, 0x00,
    0xFF, 0x7F, 0xFF, 0x03, 0x1F, 0x00, 0x00, 0x00, 0xFF, 0x03, 0x1F, 0x00, 0x0C, 0x00, 0x00, 0x00,
    0xFF, 0x7F, 0x3F, 0x03, 0x93, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x42, 0x7F, 0x03, 0xFF, 0x7F,
    0xFF, 0x7F, 0x8C, 0x7E, 0x00, 0x7C, 0x00, 0x00, 0xFF, 0x7F, 0xEF, 0x1B, 0x80, 0x61, 0x00, 0x00,
];
pub const JOYPAD_COMBO_ENTRIES: [u8; 12] = [
    0x12, 0xB0, 0x79, 0xB8, 0xAD, 0x16, 0x17, 0x07, 0xBA, 0x05, 0x7C, 0x13,
];
pub const JOYPAD_COMBOS: [u8; 12] = [
    0x40, 0x41, 0x42, 0x20, 0x21, 0x22, 0x80, 0x81, 0x82, 0x10, 0x11, 0x12,
];
pub const LOGO_TILEMAP_CHECKS: [u8; 2] = [0x58, 0x43];
