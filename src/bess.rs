// support for the BESS save state format!!
use crate::bus::MemoryBus;
use crate::cpu::Cpu;

struct SgbBuffers {
    tiles: Vec<u8>,
    map: Vec<u8>,
    pal: Vec<u8>,
    eff: Vec<u8>,
    ram: Vec<u8>,
    attrmap: Vec<u8>,
    attrfiles: Vec<u8>,
    multiplayer: u8,
}

// the bess parsed fields!
struct ParsedBess {
    model: [u8; 4],
    pc: u16,
    af: u16,
    bc: u16,
    de: u16,
    hl: u16,
    sp: u16,
    ime: u8,
    ie: u8,
    exec: u8,
    io: [u8; 128],
    ram: Vec<u8>,
    vram: Vec<u8>,
    mbc_ram: Vec<u8>,
    oam: Vec<u8>,
    hram: Vec<u8>,
    bg_pal: Vec<u8>,
    obj_pal: Vec<u8>,
    mbc_pairs: Vec<(u16, u8)>,
    rtc: Option<([u8; 5], [u8; 5])>,
    mbc7: Option<(u8, u8, u16, u16, u16, u16)>,
    sgb: Option<SgbBuffers>,
}

fn get_u16(data: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([data[off], data[off + 1]])
}

fn get_u32(data: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}

fn put_u16(buf: &mut [u8], off: usize, v: u16) {
    buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_u32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn get_buf(data: &[u8], size: u32, offset: u32) -> Option<Vec<u8>> {
    let (off, size) = (offset as usize, size as usize);
    if size == 0 {
        return Some(Vec::new());
    }
    let end = off.checked_add(size)?;
    if end > data.len() {
        return None;
    }
    Some(data[off..end].to_vec())
}

fn push_block(out: &mut Vec<u8>, id: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
}

fn parse_bess(data: &[u8]) -> Option<ParsedBess> {
    if data.len() < 8 {
        return None;
    }
    let footer_start = data.len() - 8;
    if &data[footer_start + 4..] != b"BESS" {
        return None;
    }
    let start = get_u32(data, footer_start) as usize;
    if start > footer_start {
        return None;
    }
    let mut core_payload = vec![0u8; 0xD0];
    let mut found_core = false;
    let mut found_end = false;
    let mut mbc_pairs: Vec<(u16, u8)> = Vec::new();
    let mut rtc: Option<([u8; 5], [u8; 5])> = None;
    let mut mbc7: Option<(u8, u8, u16, u16, u16, u16)> = None;
    let mut sgb_payload = vec![0u8; 0x39];
    let mut found_sgb = false;
    let mut pos = start;
    while pos < footer_start {
        if pos + 8 > footer_start {
            return None;
        }
        let id = &data[pos..pos + 4];
        let size = get_u32(data, pos + 4) as usize;
        let ps = pos + 8;
        let pe = ps.checked_add(size)?;
        if pe > footer_start {
            return None;
        }
        match id {
            b"CORE" => {
                if found_core {
                    return None;
                }
                found_core = true;
                let n = size.min(0xD0);
                core_payload[..n].copy_from_slice(&data[ps..ps + n]);
            }
            b"NAME" => {}
            b"INFO" => {
                if size != 0x12 {
                    return None;
                }
            }
            b"XOAM" => {
                if !found_core || size != 96 {
                    return None;
                }
            }
            b"MBC " => {
                if !found_core || size % 3 != 0 || size > 0x1000 {
                    return None;
                }
                for chunk in data[ps..pe].chunks_exact(3) {
                    let addr = u16::from_le_bytes([chunk[0], chunk[1]]);
                    if !(addr < 0x8000 || (0xA000..=0xBFFF).contains(&addr)) {
                        return None;
                    }
                    mbc_pairs.push((addr, chunk[2]));
                }
            }
            b"RTC " => {
                if !found_core || size != 0x30 {
                    return None;
                }
                let p = &data[ps..pe];
                let real = [p[0], p[4], p[8], p[12], p[16]];
                let latched = [p[20], p[24], p[28], p[32], p[36]];
                rtc = Some((real, latched));
            }
            b"HUC3" => {
                if !found_core || size != 0x11 {
                    return None;
                }
            }
            b"TPP1" => {
                if !found_core || size != 0x11 {
                    return None;
                }
            }
            b"MBC7" => {
                if !found_core || size != 0x0A {
                    return None;
                }
                let p = &data[ps..pe];
                mbc7 = Some((
                    p[0],
                    p[1],
                    get_u16(p, 2),
                    get_u16(p, 4),
                    get_u16(p, 6),
                    get_u16(p, 8),
                ));
            }
            b"SGB " => {
                if !found_core {
                    return None;
                }
                let n = size.min(0x39);
                sgb_payload[..n].copy_from_slice(&data[ps..ps + n]);
                found_sgb = true;
            }
            b"END " => {
                if size != 0 {
                    return None;
                }
                found_end = true;
                break;
            }
            _ => {}
        }
        pos = pe;
    }
    if !found_end || !found_core {
        return None;
    }
    if get_u16(&core_payload, 0) != 1 {
        return None;
    }
    let mut model = [0u8; 4];
    model.copy_from_slice(&core_payload[4..8]);
    let mut io = [0u8; 128];
    io.copy_from_slice(&core_payload[0x18..0x98]);
    let buf = |data: &[u8], desc_off: usize| -> Option<Vec<u8>> {
        get_buf(
            data,
            get_u32(&core_payload, desc_off),
            get_u32(&core_payload, desc_off + 4),
        )
    };
    let sgb = if found_sgb {
        let desc = |idx: usize| -> Option<Vec<u8>> {
            get_buf(
                data,
                get_u32(&sgb_payload, idx * 8),
                get_u32(&sgb_payload, idx * 8 + 4),
            )
        };
        Some(SgbBuffers {
            tiles: desc(0)?,
            map: desc(1)?,
            pal: desc(2)?,
            eff: desc(3)?,
            ram: desc(4)?,
            attrmap: desc(5)?,
            attrfiles: desc(6)?,
            multiplayer: sgb_payload[0x38],
        })
    } else {
        None
    };
    Some(ParsedBess {
        model,
        pc: get_u16(&core_payload, 0x08),
        af: get_u16(&core_payload, 0x0A),
        bc: get_u16(&core_payload, 0x0C),
        de: get_u16(&core_payload, 0x0E),
        hl: get_u16(&core_payload, 0x10),
        sp: get_u16(&core_payload, 0x12),
        ime: core_payload[0x14],
        ie: core_payload[0x15],
        exec: core_payload[0x16],
        io,
        ram: buf(data, 0x98)?,
        vram: buf(data, 0xA0)?,
        mbc_ram: buf(data, 0xA8)?,
        oam: buf(data, 0xB0)?,
        hram: buf(data, 0xB8)?,
        bg_pal: buf(data, 0xC0)?,
        obj_pal: buf(data, 0xC8)?,
        mbc_pairs,
        rtc,
        mbc7,
        sgb,
    })
}

// creating a bess save state!
pub fn build_bess(cpu: &Cpu, bus: &MemoryBus, model: &[u8; 4]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let family = model[0];
    let is_cgb_family = family == b'C';
    let append_buf = |out: &mut Vec<u8>, data: &[u8]| -> (u32, u32) {
        let off = out.len() as u32;
        out.extend_from_slice(data);
        (data.len() as u32, off)
    };
    let (mbc_ram_size, mbc_ram_off) = append_buf(&mut out, bus.cartridge_ram());
    let wram_len = if is_cgb_family {
        bus.debug_wram().len().min(0x4000)
    } else {
        bus.debug_wram().len().min(0x2000)
    };
    let (ram_size, ram_off) = append_buf(&mut out, &bus.debug_wram()[..wram_len]);
    let vram_len = if is_cgb_family {
        bus.debug_vram().len().min(0x4000)
    } else {
        bus.debug_vram().len().min(0x2000)
    };
    let (vram_size, vram_off) = append_buf(&mut out, &bus.debug_vram()[..vram_len]);
    let (oam_size, oam_off) = append_buf(&mut out, bus.debug_oam());
    let hram_len = bus.debug_hram().len().min(0x7F);
    let (hram_size, hram_off) = append_buf(&mut out, &bus.debug_hram()[..hram_len]);
    let (bg_size, bg_off, obj_size, obj_off) = if is_cgb_family {
        let (bg, obj) = bus.debug_cgb_palette_bytes();
        let a = append_buf(&mut out, &bg);
        let b = append_buf(&mut out, &obj);
        (a.0, a.1, b.0, b.1)
    } else {
        let at = out.len() as u32;
        (0, at, 0, at)
    };
    let sgb_buffers = if family == b'S' {
        bus.debug_sgb_export()
    } else {
        None
    };
    let mut sgb_descs: Vec<(u32, u32)> = Vec::new();
    if let Some((tiles, map, pal, eff, ram, attrmap, attrfiles)) = &sgb_buffers {
        for bufdata in [tiles, map, pal, eff, ram, attrmap, attrfiles] {
            sgb_descs.push(append_buf(&mut out, bufdata));
        }
    }
    let bess_start = out.len() as u32;
    push_block(
        &mut out,
        b"NAME",
        format!("AccuGB v{}", env!("CARGO_PKG_VERSION")).as_bytes(),
    );
    let rom = bus.debug_rom();
    let mut info = vec![0u8; 0x12];
    if rom.len() > 0x134 {
        let n = rom.len().min(0x144) - 0x134;
        info[..n].copy_from_slice(&rom[0x134..0x134 + n]);
    }
    if rom.len() >= 0x150 {
        info[0x10] = rom[0x14E];
        info[0x11] = rom[0x14F];
    }
    push_block(&mut out, b"INFO", &info);
    let mut core = vec![0u8; 0xD0];
    put_u16(&mut core, 0, 1);
    put_u16(&mut core, 2, 1);
    core[4..8].copy_from_slice(model);
    put_u16(&mut core, 0x08, cpu.pc);
    put_u16(&mut core, 0x0A, ((cpu.a as u16) << 8) | cpu.f as u16);
    put_u16(&mut core, 0x0C, ((cpu.b as u16) << 8) | cpu.c as u16);
    put_u16(&mut core, 0x0E, ((cpu.d as u16) << 8) | cpu.e as u16);
    put_u16(&mut core, 0x10, ((cpu.h as u16) << 8) | cpu.l as u16);
    put_u16(&mut core, 0x12, cpu.sp);
    core[0x14] = cpu.ime as u8;
    core[0x15] = bus.debug_ie();
    core[0x16] = if cpu.halted {
        1
    } else if cpu.stopped {
        2
    } else {
        0
    };
    for i in 0..128u16 {
        core[0x18 + i as usize] = bus.debug_read(
            0xFF00 + i,
            0,
            bus.debug_vram_bank(),
            bus.debug_wram_bank(),
            bus.debug_ram_bank(),
        );
    }
    core[0x18 + 0x50] = if bus.boot_rom_enabled() { 0 } else { 1 };
    put_u32(&mut core, 0x98, ram_size);
    put_u32(&mut core, 0x9C, ram_off);
    put_u32(&mut core, 0xA0, vram_size);
    put_u32(&mut core, 0xA4, vram_off);
    put_u32(&mut core, 0xA8, mbc_ram_size);
    put_u32(&mut core, 0xAC, mbc_ram_off);
    put_u32(&mut core, 0xB0, oam_size);
    put_u32(&mut core, 0xB4, oam_off);
    put_u32(&mut core, 0xB8, hram_size);
    put_u32(&mut core, 0xBC, hram_off);
    put_u32(&mut core, 0xC0, bg_size);
    put_u32(&mut core, 0xC4, bg_off);
    put_u32(&mut core, 0xC8, obj_size);
    put_u32(&mut core, 0xCC, obj_off);
    push_block(&mut out, b"CORE", &core);
    let pairs = bus.debug_mbc_pairs();
    if !pairs.is_empty() {
        let mut payload = Vec::with_capacity(pairs.len() * 3);
        for (addr, val) in &pairs {
            payload.extend_from_slice(&addr.to_le_bytes());
            payload.push(*val);
        }
        push_block(&mut out, b"MBC ", &payload);
    }
    if let Some((real, latched)) = bus.debug_rtc_state() {
        let mut payload = Vec::with_capacity(0x30);
        for v in real.iter().chain(latched.iter()) {
            payload.push(*v);
            payload.extend_from_slice(&[0, 0, 0]);
        }
        payload.extend_from_slice(&0u64.to_le_bytes());
        push_block(&mut out, b"RTC ", &payload);
    }
    if let Some((flags, arg_bits, cmd, read_bits, x, y)) = bus.debug_mbc7_state() {
        let mut payload = vec![flags, arg_bits];
        payload.extend_from_slice(&cmd.to_le_bytes());
        payload.extend_from_slice(&read_bits.to_le_bytes());
        payload.extend_from_slice(&x.to_le_bytes());
        payload.extend_from_slice(&y.to_le_bytes());
        push_block(&mut out, b"MBC7", &payload);
    }
    if sgb_buffers.is_some() {
        let mut payload = vec![0u8; 0x39];
        for (i, (size, off)) in sgb_descs.iter().enumerate() {
            put_u32(&mut payload, i * 8, *size);
            put_u32(&mut payload, i * 8 + 4, *off);
        }
        let (count, current) = bus.debug_sgb_players();
        payload[0x38] = (count << 4) | (current & 0xF);
        push_block(&mut out, b"SGB ", &payload);
    }
    push_block(&mut out, b"END ", &[]);
    out.extend_from_slice(&bess_start.to_le_bytes());
    out.extend_from_slice(b"BESS");
    out
}

// restoring a bess save state!
pub fn apply_bess(cpu: &mut Cpu, bus: &mut MemoryBus, data: &[u8]) -> bool {
    let Some(p) = parse_bess(data) else {
        return false;
    };
    let family_ok = match p.model[0] {
        b'G' => !bus.is_cgb() && !bus.is_compat() && !bus.is_sgb(),
        b'C' => bus.is_cgb() || bus.is_compat(),
        b'S' => bus.is_sgb(),
        _ => false,
    };
    if !family_ok {
        return false;
    }
    bus.debug_load_ram(&p.mbc_ram);
    bus.debug_load_wram(&p.ram);
    bus.debug_load_vram(&p.vram);
    bus.debug_load_oam(&p.oam);
    bus.debug_load_hram(&p.hram);
    if p.model[0] == b'C' {
        bus.debug_load_palettes(&p.bg_pal, &p.obj_pal);
    }
    for &(addr, val) in &p.mbc_pairs {
        bus.cheat_write(addr, val);
    }
    let io = &p.io;
    bus.cheat_write(0xFF70, io[0x70]);
    bus.cheat_write(0xFF4C, io[0x4C]);
    bus.cheat_write(0xFF50, io[0x50]);
    bus.cheat_write(0xFF4D, io[0x4D]);
    bus.cheat_write(0xFF00, io[0x00]);
    bus.cheat_write(0xFF01, io[0x01]);
    bus.cheat_write(0xFF02, io[0x02]);
    bus.debug_set_div((io[0x04] as u16) << 8);
    bus.cheat_write(0xFF05, io[0x05]);
    bus.cheat_write(0xFF06, io[0x06]);
    bus.cheat_write(0xFF07, io[0x07]);
    bus.cheat_write(0xFF26, io[0x26]);
    for addr in 0xFF10..0xFF26u16 {
        let mut v = io[(addr - 0xFF00) as usize];
        if matches!(addr, 0xFF14 | 0xFF19 | 0xFF1E | 0xFF23) {
            v &= 0x7F;
        }
        bus.cheat_write(addr, v);
    }
    for addr in 0xFF30..=0xFF3Fu16 {
        bus.cheat_write(addr, io[(addr - 0xFF00) as usize]);
    }
    for addr in [
        0xFF40u16, 0xFF41, 0xFF42, 0xFF43, 0xFF45, 0xFF47, 0xFF48, 0xFF49, 0xFF4A, 0xFF4B,
        0xFF4F, 0xFF51, 0xFF52, 0xFF53, 0xFF54, 0xFF56, 0xFF68, 0xFF69, 0xFF0F,
    ] {
        bus.cheat_write(addr, io[(addr - 0xFF00) as usize]);
    }
    bus.debug_set_ie(p.ie);
    cpu.pc = p.pc;
    cpu.sp = p.sp;
    cpu.a = (p.af >> 8) as u8;
    cpu.f = p.af as u8;
    cpu.b = (p.bc >> 8) as u8;
    cpu.c = p.bc as u8;
    cpu.d = (p.de >> 8) as u8;
    cpu.e = p.de as u8;
    cpu.h = (p.hl >> 8) as u8;
    cpu.l = p.hl as u8;
    cpu.ime = p.ime != 0;
    cpu.halted = p.exec == 1;
    cpu.stopped = p.exec == 2;
    if let Some((real, latched)) = p.rtc {
        bus.debug_set_rtc(real, latched);
    }
    if let Some((flags, arg_bits, cmd, read_bits, x, y)) = p.mbc7 {
        bus.debug_set_mbc7(flags, arg_bits, cmd, read_bits, x, y);
    }
    if let Some(sgb) = &p.sgb {
        bus.debug_sgb_import(
            &sgb.tiles,
            &sgb.map,
            &sgb.pal,
            &sgb.eff,
            &sgb.ram,
            &sgb.attrmap,
            &sgb.attrfiles,
        );
        let count = sgb.multiplayer >> 4;
        if (1..=4).contains(&count) {
            bus.debug_set_sgb_players(count, sgb.multiplayer & 0xF);
        }
    }
    true
}
