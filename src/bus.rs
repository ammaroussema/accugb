// the bus that connects the cpu, ppu, apu and cartridge together!!
use crate::apu::Apu;
use crate::cartridge::Cartridge;
use crate::cpu::Cpu;
use crate::joypad::{Joypad, JoypadButton};
use crate::ppu::{Ppu, PpuMode, SCREEN_HEIGHT, SCREEN_WIDTH};
use crate::serial::Serial;
use crate::timer::Timer;
use std::collections::VecDeque;
#[cfg(not(target_arch = "wasm32"))]
use std::io::{Read, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::net::TcpStream;
use std::sync::atomic::AtomicBool;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

const BOOT_ROM_SIZE: usize = 0x100;
const VRAM_SIZE: usize = 0x4000;
const WRAM_SIZE: usize = 0x8000;
const OAM_SIZE: usize = 0xA0;
const HRAM_SIZE: usize = 0x7F;
const OAM_DMA_BYTES: u16 = 0xA0;

#[derive(Debug, Clone, Copy)]
// oam dma transfer state and progress!
struct OamDma {
    source_page: u8,
    src: u16,
    dest: u16,
    restarting: bool,
}

impl Default for OamDma {
    fn default() -> Self {
        Self {
            source_page: 0,
            src: 0,
            dest: 0xA1,
            restarting: false,
        }
    }
}

impl OamDma {
    fn is_active(&self) -> bool {
        self.dest != 0xA1
    }

    fn blocks_oam_access(&self) -> bool {
        self.is_active() && (self.dest != 0 || self.restarting)
    }

    fn start(&mut self, page: u8) {
        self.restarting = self.dest != 0xA1 && self.dest != 0xA0;
        self.dest = 0xFF;
        self.src = (page as u16) << 8;
        self.source_page = page;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bus {
    Main,
    Ram,
    Vram,
}

#[derive(Debug)]
pub struct LinkEndpoint {
    tx: Sender<u8>,
    rx: Mutex<VecDeque<u8>>,
    pub stop: AtomicBool,
}

impl LinkEndpoint {
    pub fn channel() -> (Arc<Self>, Receiver<u8>) {
        let (tx, rx) = std::sync::mpsc::channel();
        (
            Arc::new(Self {
                tx,
                rx: Mutex::new(VecDeque::new()),
                stop: AtomicBool::new(false),
            }),
            rx,
        )
    }

    pub fn send_byte(&self, byte: u8) {
        let _ = self.tx.send(byte);
    }

    pub fn pop_rx(&self) -> Option<u8> {
        self.rx.lock().ok()?.pop_front()
    }

    pub fn clear_rx(&self) {
        if let Ok(mut q) = self.rx.lock() {
            q.clear();
        }
    }

    pub fn push_rx(&self, bytes: impl Iterator<Item = u8>) {
        if let Ok(mut q) = self.rx.lock() {
            q.extend(bytes);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_link_socket(
    mut stream: TcpStream,
    endpoint: Arc<LinkEndpoint>,
    rx: Receiver<u8>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let _ = stream.set_nonblocking(true);
        let mut writer = match stream.try_clone() {
            Ok(s) => s,
            Err(_) => return,
        };
        let _ = writer.set_nonblocking(true);
        let mut buf = [0u8; 4096];
        while !endpoint.stop.load(Ordering::Relaxed) {
            let mut pending: Vec<u8> = Vec::new();
            while let Ok(b) = rx.try_recv() {
                pending.push(b);
            }
            if !pending.is_empty() && writer.write_all(&pending).is_err() {
                break;
            }
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    endpoint.push_rx(buf[..n].iter().copied());
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => break,
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    })
}

#[derive(Default)]
struct InputPoller(Option<Box<dyn FnMut() -> [bool; 8] + Send>>);

impl std::fmt::Debug for InputPoller {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("InputPoller")
            .field(&self.0.is_some())
            .finish()
    }
}

#[derive(Debug)]
// the memory bus!
pub struct MemoryBus {
    cartridge: Cartridge,
    boot_rom: Option<Vec<u8>>,
    boot_rom_enabled: bool,
    boot_rom_disable_pending: bool,
    boot_rom_grace_done: bool,

    vram: Box<[u8; VRAM_SIZE]>,
    wram: Box<[u8; WRAM_SIZE]>,
    oam: [u8; OAM_SIZE],
    hram: [u8; HRAM_SIZE],

    if_reg: u8,
    ie_reg: u8,

    vram_accessible: bool,
    oam_accessible: bool,

    dma: OamDma,
    apu: Apu,
    joypad: Joypad,
    ppu: Ppu,
    timer: Timer,
    serial: Serial,
    frame_ready: bool,
    m_cycles: u64,
    t_cycles: u64,
    cpu_t_cycles: u64,
    ppu_8mhz_odd: bool,
    pending_t_cycles: u8,
    data_bus: u8,
    data_bus_decay_countdown: u8,
    dma_paused: bool,
    input_poller: InputPoller,
    input_latched: Option<[bool; 8]>,
    pending_vblank_input: Option<[bool; 8]>,
    prev_in_vblank: bool,
    joypad_read_this_frame: std::cell::Cell<bool>,
    joypad_pending_change: std::cell::Cell<bool>,
    input_prev_latched: std::cell::Cell<[bool; 8]>,
    link: Option<Arc<LinkEndpoint>>,
    workboy: Option<crate::workboy::WorkBoy>,
    printer: crate::printer::Printer,
    cgb: bool,
    compat: bool,
    console_cgb: bool,
    cgb0: bool,
    cgb_revision: u8,
    agb: bool,
    sgb: Option<Box<crate::sgb::Sgb>>,
    boot_div_counter: u16,
    boot_ly: u8,
    boot_dot: u16,
    sys_reg: u8,
    undoc_regs: [u8; 6],
    double_speed: bool,
    key1_armed: bool,
    speed_switch_active: bool,
    speed_switch_countdown: u8,
    speed_switch_freeze: u8,
    double_speed_alignment: u8,
    stop_div_hold: u8,
    stopped: bool,
    apu_div_phase: bool,
    wram_bank: u8,
    gg_patches: Vec<(u16, u8, Option<u8>)>,
    watchpoints: Vec<(u16, u16)>,
    cond_watchpoints: Vec<(u16, u8, u8, u8)>,
    watch_hit: std::cell::Cell<Option<u16>>,
    rp: u8,
    hdma_src: u16,
    hdma_dst: u16,
    hdma_remaining: u8,
    hdma_hblank_mode: bool,
    hdma_active: bool,
    hdma_block_active: bool,
    hdma_block_byte: u8,
}

impl Clone for MemoryBus {
    fn clone(&self) -> Self {
        Self {
            cartridge: self.cartridge.clone(),
            boot_rom: self.boot_rom.clone(),
            boot_rom_enabled: self.boot_rom_enabled,
            boot_rom_disable_pending: self.boot_rom_disable_pending,
            boot_rom_grace_done: self.boot_rom_grace_done,
            vram: self.vram.clone(),
            wram: self.wram.clone(),
            oam: self.oam,
            hram: self.hram,
            if_reg: self.if_reg,
            ie_reg: self.ie_reg,
            vram_accessible: self.vram_accessible,
            oam_accessible: self.oam_accessible,
            dma: self.dma,
            apu: self.apu.clone(),
            joypad: self.joypad.clone(),
            ppu: self.ppu.clone(),
            timer: self.timer.clone(),
            serial: self.serial.clone(),
            frame_ready: self.frame_ready,
            m_cycles: self.m_cycles,
            t_cycles: self.t_cycles,
            cpu_t_cycles: self.cpu_t_cycles,
            ppu_8mhz_odd: self.ppu_8mhz_odd,
            pending_t_cycles: self.pending_t_cycles,
            data_bus: self.data_bus,
            data_bus_decay_countdown: self.data_bus_decay_countdown,
            dma_paused: self.dma_paused,
            input_poller: InputPoller(None),
            input_latched: self.input_latched,
            pending_vblank_input: self.pending_vblank_input,
            prev_in_vblank: self.prev_in_vblank,
            joypad_read_this_frame: std::cell::Cell::new(self.joypad_read_this_frame.get()),
            joypad_pending_change: std::cell::Cell::new(self.joypad_pending_change.get()),
            input_prev_latched: std::cell::Cell::new(self.input_prev_latched.get()),
            link: self.link.clone(),
            workboy: self.workboy.clone(),
            printer: self.printer.clone(),
            cgb: self.cgb,
            compat: self.compat,
            console_cgb: self.console_cgb,
            cgb0: self.cgb0,
            cgb_revision: self.cgb_revision,
            agb: self.agb,
            sgb: self.sgb.clone(),
            boot_div_counter: self.boot_div_counter,
            boot_ly: self.boot_ly,
            boot_dot: self.boot_dot,
            sys_reg: self.sys_reg,
            undoc_regs: self.undoc_regs,
            double_speed: self.double_speed,
            key1_armed: self.key1_armed,
            speed_switch_active: self.speed_switch_active,
            speed_switch_countdown: self.speed_switch_countdown,
            speed_switch_freeze: self.speed_switch_freeze,
            double_speed_alignment: self.double_speed_alignment,
            stop_div_hold: self.stop_div_hold,
            stopped: self.stopped,
            apu_div_phase: self.apu_div_phase,
            wram_bank: self.wram_bank,
            gg_patches: self.gg_patches.clone(),
            watchpoints: self.watchpoints.clone(),
            cond_watchpoints: self.cond_watchpoints.clone(),
            watch_hit: std::cell::Cell::new(self.watch_hit.get()),
            rp: self.rp,
            hdma_src: self.hdma_src,
            hdma_dst: self.hdma_dst,
            hdma_remaining: self.hdma_remaining,
            hdma_hblank_mode: self.hdma_hblank_mode,
            hdma_active: self.hdma_active,
            hdma_block_active: self.hdma_block_active,
            hdma_block_byte: self.hdma_block_byte,
        }
    }
}

impl MemoryBus {
    pub fn new(cartridge: Cartridge, boot_rom: Option<Vec<u8>>) -> Self {
        Self::new_with_model(cartridge, boot_rom, false)
    }

    pub fn new_with_model(
        cartridge: Cartridge,
        boot_rom: Option<Vec<u8>>,
        console_cgb: bool,
    ) -> Self {
        Self::new_with_model_and_boot_joypad(cartridge, boot_rom, console_cgb, None, false, false, false, false, false, true)
    }

    // the boot rom console type and other flags are used to determine initial states!
    pub fn new_with_model_and_boot_joypad(
        cartridge: Cartridge,
        boot_rom: Option<Vec<u8>>,
        console_cgb: bool,
        boot_held: Option<u8>,
        cgb0: bool,
        dmg0: bool,
        agb: bool,
        sgb: bool,
        sgb2: bool,
        enable_intro: bool,
    ) -> Self {
        let boot_rom_enabled = boot_rom.is_some();
        let cgb = if boot_rom_enabled {
            console_cgb
        } else {
            console_cgb && cartridge.cgb_flag() & 0x80 != 0
        };
        let compat = !boot_rom_enabled && console_cgb && !cgb;
        let sys_reg = if cgb {
            cartridge.cgb_flag()
        } else if compat {
            0x04
        } else {
            0xFF
        };
        let boot_override = if compat {
            boot_held.and_then(Cartridge::compat_override_for_held)
        } else {
            None
        };
        let compat_palettes = if compat {
            match boot_override {
                Some(combo) => cartridge.compat_palettes_with_override(combo),
                None => cartridge.compat_palettes(),
            }
        } else {
            [[0u8; 8]; 3]
        };
        let compat_logo = compat && cartridge.compat_logo_tilemap();
        let handoff = if console_cgb && !boot_rom_enabled {
            Some(cartridge.cgb_handoff(compat, cgb0, agb))
        } else {
            None
        };
        let sgb_handoff = if sgb && !boot_rom_enabled {
            Some(cartridge.sgb_handoff())
        } else {
            None
        };
        let mut sgb_state = if sgb {
            let mut state = crate::sgb::Sgb::new(cartridge.rom(), sgb2);
            if !boot_rom_enabled {
                state.set_boot_finished();
            }
            if !enable_intro {
                state.skip_intro_animation();
            }
            Some(Box::new(state))
        } else {
            None
        };
        let mut bus = Self {
            cartridge,
            boot_rom,
            boot_rom_enabled,
            boot_rom_disable_pending: false,
            boot_rom_grace_done: false,
            vram: Box::new([0; VRAM_SIZE]),
            wram: Box::new([0; WRAM_SIZE]),
            oam: [0; OAM_SIZE],
            hram: [0; HRAM_SIZE],
            if_reg: if boot_rom_enabled { 0xE0 } else { 0xE1 },
            ie_reg: 0x00,
            vram_accessible: true,
            oam_accessible: true,
            dma: OamDma::default(),
            apu: if boot_rom_enabled {
                let mut apu = Apu::new();
                apu.set_cgb_console(console_cgb);
                apu.write(0xFF11, 0x80);
                apu.write(0xFF12, 0xF3);
                apu
            } else if console_cgb {
                Apu::new_cgb_console_post_boot(cgb0)
            } else if sgb {
                Apu::new_sgb_post_boot()
            } else {
                Apu::new_dmg_post_boot()
            },
            joypad: if boot_rom_enabled || sgb {
                Joypad::new()
            } else {
                Joypad::new_dmg_post_boot()
            },
            ppu: if boot_rom_enabled {
                Ppu::new_boot(console_cgb)
            } else if cgb {
                Ppu::new_cgb()
            } else if compat {
                Ppu::new_cgb_compat_post_boot(compat_palettes)
            } else {
                Ppu::new()
            },
            timer: if boot_rom_enabled {
                Timer::new()
            } else if let Some((div_counter, _, _)) = handoff {
                Timer::new_cgb_post_boot(div_counter)
            } else if let Some((div_counter, _, _)) = sgb_handoff {
                Timer::new_sgb_post_boot(div_counter)
            } else if dmg0 {
                Timer::new_dmg0_post_boot()
            } else {
                Timer::new_dmg_post_boot()
            },
            serial: Serial::new(),
            frame_ready: false,
            m_cycles: 0,
            t_cycles: 0,
            cpu_t_cycles: 0,
            ppu_8mhz_odd: false,
            pending_t_cycles: 0,
            data_bus: 0,
            data_bus_decay_countdown: 0,
            dma_paused: false,
            input_poller: InputPoller::default(),
            input_latched: None,
            pending_vblank_input: None,
            prev_in_vblank: true,
            joypad_read_this_frame: std::cell::Cell::new(false),
            joypad_pending_change: std::cell::Cell::new(false),
            input_prev_latched: std::cell::Cell::new([false; 8]),
            link: None,
            workboy: None,
            printer: crate::printer::Printer::new(),
            cgb,
            compat,
            console_cgb,
            cgb0,
            cgb_revision: if cgb0 { 3 } else { 5 },
            agb,
            sgb: sgb_state.take(),
            sys_reg,
            undoc_regs: [0; 6],
            double_speed: false,
            key1_armed: false,
            speed_switch_active: false,
            speed_switch_countdown: 0,
            speed_switch_freeze: 0,
            double_speed_alignment: 0,
            stop_div_hold: 0,
            stopped: false,
            apu_div_phase: false,
            wram_bank: 0,
            gg_patches: Vec::new(),
            watchpoints: Vec::new(),
            cond_watchpoints: Vec::new(),
            watch_hit: std::cell::Cell::new(None),
            rp: 0,
            hdma_src: 0,
            hdma_dst: 0x8000,
            hdma_remaining: 0,
            hdma_hblank_mode: false,
            hdma_active: false,
            hdma_block_active: false,
            hdma_block_byte: 0,
            boot_div_counter: 0,
            boot_ly: 0,
            boot_dot: 0,
        };
        bus.apu.set_agb_console(agb);
        bus.ppu.set_cgb0(cgb0);
        if cgb && !boot_rom_enabled {
            bus.serial.write(0xFF02, 0x01);
        }
        if compat && !boot_rom_enabled {
            bus.joypad.write(0x30);
        }
        if let Some((_, ly, dot)) = handoff {
            bus.ppu.set_phase(ly, dot);
        } else if let Some((_, ly, dot)) = sgb_handoff {
            bus.ppu.set_phase(ly, dot);
        } else if dmg0 && !boot_rom_enabled {
            bus.ppu.set_phase(145, 150);
        }
        if !boot_rom_enabled && !cgb {
            bus.write_boot_logo_vram(!console_cgb);
        }
        if compat_logo && !boot_rom_enabled && !console_cgb {
            bus.write_compat_logo_tilemap();
        }
        if boot_rom_enabled {
            bus.timer.set_div_counter(0xFFFE);
            if console_cgb {
                if agb {
                    bus.wram.copy_from_slice(&crate::gba_init_ram::GBA_INIT_RAM);
                } else {
                    for i in 0..0x800 {
                        let (a, b) = if (i & 0xF) < 8 { (0xFF, 0x00) } else { (0x00, 0xFF) };
                        for bank in 0..8 {
                            bus.wram[i + bank * 0x1000] = a;
                            bus.wram[i + 0x800 + bank * 0x1000] = b;
                        }
                    }
                }
            } else {
                for j in 0..2 {
                    for i in 0..0x100 {
                        for p in 0..16 {
                            bus.wram[j * 0x1000 + p * 0x100 + i] =
                                if p % 2 == 0 { 0x00 } else { 0xFF };
                        }
                    }
                }
            }
        }
        bus.boot_div_counter = bus.timer.div_counter();
        bus.boot_ly = bus.ppu.ly();
        bus.boot_dot = bus.ppu.dot();
        if !boot_rom_enabled {
            bus.apply_dmg_handoff_phase();
        }
        bus
    }

    fn write_boot_logo_vram(&mut self, write_tilemap: bool) {
        self.vram[0x0010..0x0190].copy_from_slice(&crate::intro::DMG_LOGO_TILES);
        for (i, &b) in crate::intro::DMG_RTILE_LO.iter().enumerate() {
            self.vram[0x0190 + i * 2] = b;
        }
        if write_tilemap {
            self.write_compat_logo_tilemap();
        }
    }

    fn write_compat_logo_tilemap(&mut self) {
        let base = 0x9904usize - 0x8000;
        self.vram[base + 12] = 25;
        for i in 0..24usize {
            let row = if i < 12 { 1 } else { 0 };
            let col = 11 - (i % 12);
            self.vram[base + row * 32 + col] = (24 - i) as u8;
        }
    }

    pub fn is_cgb(&self) -> bool {
        self.cgb
    }

    pub fn is_compat(&self) -> bool {
        self.compat
    }

    pub fn is_sgb(&self) -> bool {
        self.sgb.is_some()
    }

    pub fn sgb_render_frame(&mut self, out: &mut [u16]) {
        if let Some(sgb) = &mut self.sgb {
            sgb.render(out);
        } else {
            out.fill(0);
        }
    }

    pub fn is_double_speed(&self) -> bool {
        self.double_speed
    }

    pub fn set_double_speed(&mut self, double: bool) {
        if self.cgb {
            self.double_speed = double;
        }
    }

    pub fn gbs_read(&self, addr: u16) -> u8 {
        self.read_raw(addr)
    }

    pub fn gbs_write(&mut self, addr: u16, val: u8) {
        self.write_raw(addr, val);
    }

    pub fn key1_armed(&self) -> bool {
        self.key1_armed
    }

    pub fn cycles_per_m(&self) -> u8 {
        if self.double_speed {
            2
        } else {
            4
        }
    }

    pub fn begin_speed_switch(&mut self, interrupt_pending: bool) {
        if self.double_speed {
            self.double_speed = false;
            if self.ppu.is_lcd_enabled() && (self.double_speed_alignment & 7) != 0 {
                self.speed_switch_freeze = 2;
            }
        } else {
            self.speed_switch_countdown = 6;
            self.speed_switch_freeze = 1;
        }
        if !interrupt_pending {
            self.speed_switch_freeze = 4;
        }
        self.key1_armed = false;
        self.speed_switch_active = true;
    }

    pub fn end_speed_switch(&mut self) {
        self.speed_switch_active = false;
    }

    pub fn leave_stop(&mut self) {
        self.stopped = false;
        self.ppu.set_stopped(false);
    }

    pub fn ppu_ly(&self) -> u8 {
        self.ppu.ly()
    }

    pub fn ppu_display_state(&self) -> u8 {
        self.ppu.display_state()
    }

    pub fn hdma_cpu_paused(&self) -> bool {
        false
    }

    pub fn framebuffer_rgb(&self) -> &[u16; SCREEN_WIDTH * SCREEN_HEIGHT] {
        self.ppu.framebuffer_rgb()
    }

    pub fn m_cycles(&self) -> u64 {
        self.m_cycles
    }

    pub fn t_cycles(&self) -> u64 {
        self.t_cycles
    }

    pub fn is_boot_rom_enabled(&self) -> bool {
        self.boot_rom_enabled
    }

    pub fn is_dma_active(&self) -> bool {
        self.dma.is_active()
    }

    fn apply_dmg_handoff_phase(&mut self) {
        if !self.console_cgb
            && self.sgb.is_none()
            && self.boot_ly == 0
            && self.boot_dot == 4
        {
            self.tick_ppu_dots(3);
            self.frame_ready = false;
        }
    }

    // this emulator's custom save state format!
    pub fn snapshot_bytes(&self, cpu: &Cpu) -> Vec<u8> {
        let mut out = Vec::with_capacity(256 * 1024);
        out.extend_from_slice(b"AGS1");
        out.extend_from_slice(&(self.cartridge.rom().len() as u32).to_le_bytes());
        out.extend_from_slice(&self.cartridge.rom_hash().to_le_bytes());
        cpu.snapshot(&mut out);
        self.cartridge.snapshot_state(&mut out);
        self.timer.snapshot(&mut out);
        self.serial.snapshot(&mut out);
        self.joypad.snapshot(&mut out);
        self.apu.snapshot(&mut out);
        self.ppu.snapshot(&mut out);
        let mut w = crate::snapshot::Writer::new(&mut out);
        w.bytes(&self.vram[..]);
        w.bytes(&self.wram[..]);
        w.bytes(&self.oam);
        w.bytes(&self.hram);
        w.u8(self.if_reg);
        w.u8(self.ie_reg);
        w.bool(self.vram_accessible);
        w.bool(self.oam_accessible);
        w.u8(self.dma.source_page);
        w.u16(self.dma.src);
        w.u16(self.dma.dest);
        w.bool(self.dma.restarting);
        w.bool(self.frame_ready);
        w.u64(self.m_cycles);
        w.u64(self.t_cycles);
        w.u64(self.cpu_t_cycles);
        w.bool(self.ppu_8mhz_odd);
        w.u8(self.pending_t_cycles);
        w.u8(self.data_bus);
        w.u8(self.data_bus_decay_countdown);
        w.bool(self.dma_paused);
        w.bool(self.double_speed);
        w.bool(self.key1_armed);
        w.bool(self.speed_switch_active);
        w.u8(self.speed_switch_countdown);
        w.u8(self.speed_switch_freeze);
        w.u8(self.double_speed_alignment);
        w.u8(self.stop_div_hold);
        w.bool(self.stopped);
        w.bool(self.apu_div_phase);
        w.u8(self.wram_bank);
        w.u8(self.rp);
        w.u8(self.sys_reg);
        w.bytes(&self.undoc_regs);
        w.u16(self.hdma_src);
        w.u16(self.hdma_dst);
        w.u8(self.hdma_remaining);
        w.bool(self.hdma_hblank_mode);
        w.bool(self.hdma_active);
        w.bool(self.hdma_block_active);
        w.u8(self.hdma_block_byte);
        w.u16(self.boot_div_counter);
        w.u8(self.boot_ly);
        w.u16(self.boot_dot);
        match &self.sgb {
            Some(sgb) => {
                w.bool(true);
                sgb.snapshot(w.out);
            }
            None => w.bool(false),
        }
        self.printer.snapshot(w.out);
        match &self.workboy {
            Some(wb) => {
                w.bool(true);
                wb.snapshot(w.out);
            }
            None => w.bool(false),
        }
        out
    }

    pub fn restore_snapshot_bytes(&mut self, cpu: &mut Cpu, bytes: &[u8]) -> bool {
        let mut r = crate::snapshot::Reader::new(bytes);
        let Some(magic) = r.bytes(4) else {
            return false;
        };
        if magic != b"AGS1" {
            return false;
        }
        let Some(rom_len) = r.u32() else {
            return false;
        };
        if rom_len as usize != self.cartridge.rom().len() {
            return false;
        }
        let Some(hash) = r.u64() else {
            return false;
        };
        if hash != self.cartridge.rom_hash() {
            return false;
        }
        let result = (|| -> Option<()> {
            cpu.restore_snapshot(&mut r)?;
            self.cartridge.restore_state(&mut r)?;
            self.timer.restore_snapshot(&mut r)?;
            self.serial.restore_snapshot(&mut r)?;
            self.joypad.restore_snapshot(&mut r)?;
            self.apu.restore_snapshot(&mut r)?;
            self.ppu.restore_snapshot(&mut r)?;
            self.vram.copy_from_slice(r.bytes(VRAM_SIZE)?);
            self.wram.copy_from_slice(r.bytes(WRAM_SIZE)?);
            self.oam.copy_from_slice(r.bytes(OAM_SIZE)?);
            self.hram.copy_from_slice(r.bytes(HRAM_SIZE)?);
            self.if_reg = r.u8()?;
            self.ie_reg = r.u8()?;
            self.vram_accessible = r.bool()?;
            self.oam_accessible = r.bool()?;
            self.dma.source_page = r.u8()?;
            self.dma.src = r.u16()?;
            self.dma.dest = r.u16()?;
            self.dma.restarting = r.bool()?;
            self.frame_ready = r.bool()?;
            self.m_cycles = r.u64()?;
            self.t_cycles = r.u64()?;
            self.cpu_t_cycles = r.u64()?;
            self.ppu_8mhz_odd = r.bool()?;
            self.pending_t_cycles = r.u8()?;
            self.data_bus = r.u8()?;
            self.data_bus_decay_countdown = r.u8()?;
            self.dma_paused = r.bool()?;
            self.double_speed = r.bool()?;
            self.key1_armed = r.bool()?;
            self.speed_switch_active = r.bool()?;
            self.speed_switch_countdown = r.u8()?;
            self.speed_switch_freeze = r.u8()?;
            self.double_speed_alignment = r.u8()?;
            self.stop_div_hold = r.u8()?;
            self.stopped = r.bool()?;
            self.apu_div_phase = r.bool()?;
            self.wram_bank = r.u8()?;
            self.rp = r.u8()?;
            self.sys_reg = r.u8()?;
            self.undoc_regs.copy_from_slice(r.bytes(6)?);
            self.hdma_src = r.u16()?;
            self.hdma_dst = r.u16()?;
            self.hdma_remaining = r.u8()?;
            self.hdma_hblank_mode = r.bool()?;
            self.hdma_active = r.bool()?;
            self.hdma_block_active = r.bool()?;
            self.hdma_block_byte = r.u8()?;
            self.boot_div_counter = r.u16()?;
            self.boot_ly = r.u8()?;
            self.boot_dot = r.u16()?;
            match self.sgb.as_mut() {
                Some(sgb) => {
                    if !r.bool()? {
                        return None;
                    }
                    sgb.restore_snapshot(&mut r)?;
                }
                None => {
                    if r.bool()? {
                        return None;
                    }
                }
            }
            self.printer.restore_snapshot(&mut r)?;
            match self.workboy.as_mut() {
                Some(wb) => {
                    if !r.bool()? {
                        return None;
                    }
                    wb.restore_snapshot(&mut r)?;
                }
                None => {
                    if r.bool()? {
                        return None;
                    }
                }
            }
            Some(())
        })();
        result.is_some() && r.is_finished()
    }

    pub fn set_ppu_access(&mut self, vram_accessible: bool, oam_accessible: bool) {
        self.vram_accessible = vram_accessible;
        self.oam_accessible = oam_accessible;
    }

    // m cycle ticking for the bus!
    pub fn tick_m_cycle(&mut self) {
        self.m_cycles += 1;
        self.pending_t_cycles += 4;
    }

    pub fn tick_m_cycle_stopped(&mut self) {
        self.m_cycles += 1;
        let cycles = self.pending_t_cycles + 4;
        self.pending_t_cycles = 0;
        let rtc_needed = self.cartridge.rtc_tick_needed();
        for _ in 0..cycles {
            self.cpu_t_cycles += 1;
            let ticks_8mhz = if self.double_speed { 1 } else { 2 };
            for _ in 0..ticks_8mhz {
                self.ppu_8mhz_odd = !self.ppu_8mhz_odd;
                if !self.ppu_8mhz_odd {
                    self.t_cycles += 1;
                    if rtc_needed {
                        self.cartridge.tick_rtc_t_cycles(1);
                    }
                    if self.console_cgb {
                        self.tick_ppu_dots(1);
                    }
                }
            }
        }
        if self.console_cgb {
            for _ in 0..(cycles / 4) {
                self.apu.tick_m_cycle(self.cycles_per_m());
            }
            self.apu.run_deferred_square_ticks();
        }
        self.poll_input();
    }

    pub fn tick_m_cycle_halted(&mut self) {
        self.apu.set_interference_halted(true);
        self.dma_paused = true;
        self.tick_m_cycle();
        self.flush_pending_cycles();
        self.dma_paused = false;
        self.apu.set_interference_halted(false);
        self.poll_input();
    }

    pub fn advance_halted_t_cycles(&mut self, cycles: u8) {
        self.apu.set_interference_halted(true);
        self.dma_paused = true;
        let total = self.pending_t_cycles + cycles;
        self.pending_t_cycles = 0;
        self.advance_t_cycles(total);
        self.dma_paused = false;
        self.apu.set_interference_halted(false);
        self.poll_input();
    }

    pub fn note_halted_m_cycle(&mut self) {
        self.m_cycles += 1;
    }

    pub fn flush_pending_cycles(&mut self) {
        if self.pending_t_cycles > 0 {
            let cycles = self.pending_t_cycles;
            self.pending_t_cycles = 0;
            self.advance_t_cycles(cycles);
        }
    }

    pub fn tick_m_cycle_oam_bug(&mut self, addr: u16) {
        self.m_cycles += 1;
        self.flush_pending_cycles();
        if !self.dma.blocks_oam_access() {
            self.trigger_oam_bug(addr);
        }
        self.pending_t_cycles = 4;
        self.poll_input();
    }

    pub fn dispatch_finish_pending(&mut self) {
        self.pending_t_cycles = self.pending_t_cycles.saturating_sub(2);
        self.flush_pending_cycles();
        self.pending_t_cycles = 2;
    }

    pub fn cycle_write_if(&mut self, value: u8) -> u8 {
        self.flush_pending_cycles();
        let old = self.peek(0xFF0F) & 0x1F;
        self.write_raw(0xFF0F, value);
        self.pending_t_cycles = 4;
        old
    }


    fn advance_t_cycles(&mut self, cycles: u8) {
        let has_link = self.link.is_some();
        let rtc_needed = self.cartridge.rtc_tick_needed();
        for _ in 0..cycles {
            if self.data_bus_decay_countdown > 0 {
                let decay_step = if self.double_speed { 1 } else { 2 };
                if self.data_bus_decay_countdown <= decay_step {
                    self.data_bus_decay_countdown = 0;
                    self.data_bus = 0xFF;
                } else {
                    self.data_bus_decay_countdown -= decay_step;
                }
            }
            if self.speed_switch_countdown > 0 {
                self.speed_switch_countdown -= 1;
                if self.speed_switch_countdown == 0 {
                    self.double_speed = !self.double_speed;
                }
            }
            if self.cpu_t_cycles & 3 == 0 {
                if !self.dma_paused {
                    self.step_oam_dma();
                }
                self.timer.begin_m_cycle();
            }
            let timer_tick = if self.stop_div_hold > 0 {
                self.stop_div_hold -= 1;
                crate::timer::TimerTick {
                    tima_irq: false,
                    apu_div_tick: false,
                    apu_div_secondary_tick: false,
                    serial_clock: false,
                    serial_fast_clock: false,
                }
            } else {
                self.timer.tick_t_cycles_with_speed(1, self.double_speed)
            };
            if timer_tick.tima_irq {
                self.if_reg |= 1 << 2;
            }
            if timer_tick.apu_div_tick {
                self.apu.note_div_event_pending();
            }
            if timer_tick.apu_div_secondary_tick {
                self.apu.note_secondary_event_pending();
            }
            let serial_hit = if self.cgb && self.serial.is_fast() {
                timer_tick.serial_fast_clock
            } else {
                timer_tick.serial_clock
            };
            if serial_hit && self.serial.is_active() && self.serial.is_internal_clock() {
                if self.workboy.is_some() {
                    let incoming = self.workboy.as_mut().unwrap().serial_end();
                    let done = self.serial.tick_bit_with(incoming);
                    if !done {
                        let next_bit = self.serial.outgoing_bit() != 0;
                        self.workboy.as_mut().unwrap().serial_start(next_bit);
                    }
                    if done {
                        self.if_reg |= 1 << 3;
                    }
                } else if self.serial.tick_bit_with(true) {
                    if let Some(link) = &self.link {
                        link.send_byte(self.serial.outgoing());
                        if let Some(b) = link.pop_rx() {
                            self.serial.set_sb(b);
                        }
                    } else {
                        let sent = self.serial.outgoing();
                        let resp = self.printer.exchange(sent, self.m_cycles);
                        self.serial.set_sb(resp);
                    }
                    self.if_reg |= 1 << 3;
                }
            }
            if self.workboy.is_some()
                && !self.serial.is_internal_clock()
                && self.serial.is_active()
            {
                let out = self.serial.outgoing();
                let inb = self.workboy.as_mut().unwrap().transfer_byte(out);
                self.serial.complete_with(inb);
                self.if_reg |= 1 << 3;
            } else if has_link
                && !self.serial.is_internal_clock()
                && self.serial.is_active()
            {
                if let Some(b) = self.link_pop_byte() {
                    self.serial.complete_with(b);
                    self.if_reg |= 1 << 3;
                }
            }
            self.cpu_t_cycles += 1;
            
            
            
            let frozen = self.speed_switch_freeze > 0;
            if frozen {
                self.speed_switch_freeze -= 1;
                continue;
            }
            if !frozen {
                let ticks_8mhz = if self.double_speed { 1 } else { 2 };
                if self.ppu.is_lcd_enabled() {
                    self.double_speed_alignment = self.double_speed_alignment.wrapping_add(ticks_8mhz);
                }
                for _ in 0..ticks_8mhz {
                    self.ppu_8mhz_odd = !self.ppu_8mhz_odd;
                    if !self.ppu_8mhz_odd {
                        self.t_cycles += 1;
                        if rtc_needed {
                            self.cartridge.tick_rtc_t_cycles(1);
                        }
                        self.tick_ppu_dots(1);
                    }
                }
            }
            if self.cpu_t_cycles & 3 == 0 {
                self.apu.set_interference_lcd(
                    self.ppu.is_lcd_enabled(),
                    self.ppu.mode() as u8,
                    self.rp & 0x01 != 0,
                );
                
                
                self.apu.process_pending_div_events();
                self.apu.tick_m_cycle(self.cycles_per_m());
                self.apu.run_deferred_square_ticks();
            }
        }
    }

    fn dma_dest_for_ppu(&self) -> Option<u16> {
        if self.dma.dest >= 1 && self.dma.dest <= OAM_DMA_BYTES {
            Some(self.dma.dest - 1)
        } else {
            None
        }
    }

    fn tick_ppu_dots(&mut self, dots: u8) {
        let prev_state = self.ppu.display_state();
        let dma_dest = self.dma_dest_for_ppu();
        let ppu_res = self.ppu.tick_dots_with_ctx(
            dots,
            &self.vram,
            &self.oam,
            dma_dest,
            self.double_speed,
            self.dma.is_active(),
        );
        if self.hdma_hblank_mode
            && !self.stopped
            && prev_state != 36
            && self.ppu.display_state() == 36
        {
            self.hdma_block_active = true;
        }
        self.vram_accessible = ppu_res.vram_accessible;
        self.oam_accessible = ppu_res.oam_accessible;
        if ppu_res.vblank_irq {
            self.if_reg |= 1 << 0;
        }
        let in_vblank = !self.ppu.is_lcd_enabled() || self.ppu.mode() == PpuMode::VBlank;
        if in_vblank && !self.prev_in_vblank {
            if let Some(states) = self.pending_vblank_input.take() {
                self.set_frame_input(states);
                self.poll_input();
            }
        }
        self.prev_in_vblank = in_vblank;
        if ppu_res.stat_irq {
            self.if_reg |= 1 << 1;
        }
        if ppu_res.frame_ready {
            self.frame_ready = true;
            if self.sgb.is_some() {
                if let Some(sgb) = &mut self.sgb {
                    sgb.on_frame(self.ppu.framebuffer());
                }
            }
        }
    }

    pub fn framebuffer(&self) -> &[u8; SCREEN_WIDTH * SCREEN_HEIGHT] {
        self.ppu.framebuffer()
    }

    pub fn take_frame_ready(&mut self) -> bool {
        let ready = self.frame_ready;
        self.frame_ready = false;
        ready
    }

    pub fn serial_output(&self) -> &[u8] {
        self.serial.output()
    }

    pub fn power_cycle_preserving_ram(&mut self) {
        let saved = self.cartridge.save_data();
        let rom = self.cartridge.rom().to_vec();
        let cgb_flag = self.cartridge.cgb_flag();
        let fresh = Cartridge::from_rom(rom);
        self.cartridge = fresh;
        let _ = cgb_flag;
        self.cartridge.load_save_data(&saved);
        self.boot_rom_enabled = self.boot_rom.is_some();
        self.boot_rom_disable_pending = false;
        self.boot_rom_grace_done = false;
    }

    pub fn link_push_rx(&mut self, bytes: &[u8]) {
        if let Some(ep) = &self.link {
            ep.push_rx(bytes.iter().copied());
        }
    }

    pub fn replay_reset(&mut self) {
        let rom = self.cartridge.rom().to_vec();
        let saved = self.cartridge.save_data();
        self.cartridge = Cartridge::from_rom(rom);
        self.cartridge.load_save_data(&saved);
    }

    pub fn drain_peripheral_events(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        let serial = self.serial.take_output();
        if !serial.is_empty() {
            out.push(1u8);
            out.extend_from_slice(&(serial.len() as u32).to_le_bytes());
            out.extend_from_slice(&serial);
        }
        if let Some(wb) = &self.workboy {
            let key = wb.key_byte();
            out.push(4u8);
            out.extend_from_slice(&1u32.to_le_bytes());
            out.push(key);
        }
        let jobs = self.take_print_jobs();
        if !jobs.is_empty() {
            out.push(2u8);
            out.extend_from_slice(&(jobs.len() as u32).to_le_bytes());
            for job in &jobs {
                out.extend_from_slice(&(job.pixels.len() as u32).to_le_bytes());
                out.extend_from_slice(&job.pixels);
            }
        }
        if let Some(frame) = self.cartridge.camera_frame_data() {
            out.push(3u8);
            out.extend_from_slice(&(frame.len() as u32).to_le_bytes());
            out.extend_from_slice(&frame);
        }
        out
    }

    pub fn take_audio_samples(&mut self) -> Vec<f32> {
        let mut samples = self.apu.take_samples();
        if let Some(sgb) = &mut self.sgb {
            if sgb.intro_active() {
                let sample_rate = self.apu.sample_rate();
                sgb.render_jingle(&mut samples, sample_rate);
            }
        }
        samples
    }

    pub fn set_apu_sample_rate(&mut self, sample_rate_hz: u64) {
        self.apu.set_sample_rate(sample_rate_hz);
    }

    pub fn cheat_write(&mut self, addr: u16, val: u8) {
        self.write_raw(addr, val);
    }

    pub fn cheat_write_sram(&mut self, bank: u8, addr: u16, val: u8) {
        if (0xA000..=0xBFFF).contains(&addr) {
            self.cartridge.write_ram_banked(bank, addr, val);
        } else {
            self.write_raw(addr, val);
        }
    }

    pub fn cheat_write_wram(&mut self, bank: u8, addr: u16, val: u8) {
        let saved = self.wram_bank;
        self.wram_bank = bank & 0x07;
        self.write_raw(addr, val);
        self.wram_bank = saved;
    }

    pub fn set_watchpoints(&mut self, watchpoints: Vec<(u16, u16)>) {
        self.watchpoints = watchpoints;
    }

    pub fn set_cond_watchpoints(&mut self, cond_watchpoints: Vec<(u16, u8, u8, u8)>) {
        self.cond_watchpoints = cond_watchpoints;
    }

    pub fn take_watch_hit(&self) -> Option<u16> {
        self.watch_hit.take()
    }

    fn note_watch(&self, addr: u16) {
        if !self.watchpoints.is_empty()
            && self
                .watchpoints
                .iter()
                .any(|&(start, end)| addr >= start && addr <= end)
        {
            self.watch_hit.set(Some(addr));
        }
    }

    fn note_cond_watch(&self, addr: u16, val: u8, is_write: bool) {
        if self.cond_watchpoints.is_empty() {
            return;
        }
        for &(target, op, cmp_val, mode) in &self.cond_watchpoints {
            if addr != target {
                continue;
            }
            let mode_ok = match mode {
                0 => !is_write,
                1 => is_write,
                _ => true,
            };
            if !mode_ok {
                continue;
            }
            let hit = match op {
                0 => val == cmp_val,
                1 => val != cmp_val,
                2 => val < cmp_val,
                3 => val <= cmp_val,
                4 => val > cmp_val,
                5 => val >= cmp_val,
                _ => false,
            };
            if hit {
                self.watch_hit.set(Some(addr));
                return;
            }
        }
    }

    pub fn debug_write_vram(&mut self, bank: u8, addr: u16, val: u8) {
        if (0x8000..=0x9FFF).contains(&addr) {
            let offset = (bank as usize & 1) * 0x2000 + (addr - 0x8000) as usize;
            self.vram[offset] = val;
        }
    }

    pub fn set_rom_patches(&mut self, patches: Vec<(u16, u8, Option<u8>)>) {
        self.gg_patches = patches;
    }

    fn read_rom_patched(&self, addr: u16) -> u8 {
        let raw = self.cartridge.read_rom(addr);
        if addr <= 0x7FFF {
            for &(patch_addr, value, check) in &self.gg_patches {
                if patch_addr == addr && check.map_or(true, |expected| expected == raw) {
                    return value;
                }
            }
        }
        raw
    }

    pub fn debug_read(
        &self,
        addr: u16,
        rom_bank: usize,
        vram_bank: u8,
        wram_bank: u8,
        sram_bank: usize,
    ) -> u8 {
        match addr {
            0x0000..=0x7FFF => {
                if self.boot_rom_enabled {
                    if let Some(boot) = &self.boot_rom {
                        if addr < 0x100 {
                            if let Some(&byte) = boot.get(addr as usize) {
                                return byte;
                            }
                        } else if (0x0200..=0x08FF).contains(&addr) {
                            if let Some(&byte) = boot.get(addr as usize - BOOT_ROM_SIZE) {
                                return byte;
                            }
                        }
                    }
                }
                if addr < 0x4000 {
                    self.cartridge.read_rom(addr)
                } else {
                    let flat = rom_bank * 0x4000 + (addr - 0x4000) as usize;
                    self.cartridge.rom().get(flat).copied().unwrap_or(0xFF)
                }
            }
            0x8000..=0x9FFF => {
                self.vram[(vram_bank as usize & 1) * 0x2000 + (addr - 0x8000) as usize]
            }
            0xA000..=0xBFFF => self.cartridge.debug_read_ram(sram_bank, addr),
            0xC000..=0xDFFF => {
                if addr < 0xD000 {
                    self.wram[(addr - 0xC000) as usize]
                } else {
                    let bank = if wram_bank == 0 { 1 } else { wram_bank } as usize;
                    self.wram[0x1000 + (bank - 1) * 0x1000 + (addr - 0xD000) as usize]
                }
            }
            0xE000..=0xFDFF => {
                let mirrored = addr - 0x2000;
                if mirrored < 0xD000 {
                    self.wram[(mirrored - 0xC000) as usize]
                } else {
                    let bank = if wram_bank == 0 { 1 } else { wram_bank } as usize;
                    self.wram[0x1000 + (bank - 1) * 0x1000 + (mirrored - 0xD000) as usize]
                }
            }
            0xFE00..=0xFE9F => self.oam[(addr - 0xFE00) as usize],
            0xFEA0..=0xFEFF => 0x00,
            0xFF00..=0xFF7F => self.read_io(addr),
            0xFF80..=0xFFFE => self.hram[(addr - 0xFF80) as usize],
            0xFFFF => self.ie_reg,
        }
    }

    pub fn debug_ppu_dot(&self) -> u16 {
        self.ppu.dot()
    }

    pub fn debug_ppu_ly(&self) -> u8 {
        self.ppu.ly()
    }

    pub fn debug_ppu_mode(&self) -> crate::ppu::PpuMode {
        self.ppu.mode()
    }

    pub fn debug_vram(&self) -> &[u8; 0x4000] {
        &self.vram
    }

    pub fn debug_oam(&self) -> &[u8; 0xA0] {
        &self.oam
    }

    pub fn debug_cgb_palettes(&self) -> ([u16; 16], [u16; 16]) {
        (
            self.ppu.cgb_palette_colors(false),
            self.ppu.cgb_palette_colors(true),
        )
    }

    pub fn boot_rom_enabled(&self) -> bool {
        self.boot_rom_enabled
    }

    pub fn debug_ie(&self) -> u8 {
        self.ie_reg
    }

    pub fn debug_set_ie(&mut self, v: u8) {
        self.ie_reg = v;
    }

    pub fn debug_set_div(&mut self, counter: u16) {
        self.timer.set_div_counter(counter);
    }

    pub fn debug_wram(&self) -> &[u8] {
        &self.wram[..]
    }

    pub fn debug_hram(&self) -> &[u8] {
        &self.hram
    }

    pub fn debug_load_wram(&mut self, data: &[u8]) {
        self.wram.fill(0);
        let n = data.len().min(self.wram.len());
        self.wram[..n].copy_from_slice(&data[..n]);
    }

    pub fn debug_load_vram(&mut self, data: &[u8]) {
        self.vram.fill(0);
        let n = data.len().min(self.vram.len());
        self.vram[..n].copy_from_slice(&data[..n]);
    }

    pub fn debug_load_oam(&mut self, data: &[u8]) {
        let n = data.len().min(self.oam.len());
        self.oam[..n].copy_from_slice(&data[..n]);
    }

    pub fn debug_load_hram(&mut self, data: &[u8]) {
        let n = data.len().min(self.hram.len());
        self.hram[..n].copy_from_slice(&data[..n]);
    }

    pub fn debug_load_ram(&mut self, data: &[u8]) {
        self.cartridge.load_ram_flat(data);
    }

    pub fn debug_div_counter(&self) -> u16 {
        self.timer.div_counter()
    }

    pub fn debug_set_ppu_phase(&mut self, ly: u8, dot: u16) {
        self.ppu.set_phase(ly, dot);
    }

    pub fn debug_ppu_state(&self) -> (u8, u8, u16, u8) {
        (
            self.ppu.mode() as u8,
            self.ppu.ly(),
            self.ppu.dot(),
            self.ppu.lx(),
        )
    }

    pub fn debug_framebuffer(&self) -> &[u8; crate::ppu::SCREEN_WIDTH * crate::ppu::SCREEN_HEIGHT] {
        self.ppu.framebuffer()
    }

    pub fn debug_framebuffer_rgb(
        &self,
    ) -> &[u16; crate::ppu::SCREEN_WIDTH * crate::ppu::SCREEN_HEIGHT] {
        self.ppu.framebuffer_rgb()
    }

    pub fn debug_cgb_palette_bytes(&self) -> ([u8; 64], [u8; 64]) {
        (
            self.ppu.cgb_palette_bytes(false),
            self.ppu.cgb_palette_bytes(true),
        )
    }

    pub fn debug_load_palettes(&mut self, bg: &[u8], obj: &[u8]) {
        self.ppu.load_cgb_palettes(bg, obj);
    }

    pub fn debug_rom(&self) -> &[u8] {
        self.cartridge.rom()
    }

    pub fn debug_mbc_pairs(&self) -> Vec<(u16, u8)> {
        self.cartridge.bess_mbc_pairs()
    }

    pub fn debug_rtc_state(&self) -> Option<([u8; 5], [u8; 5])> {
        self.cartridge.bess_rtc_state()
    }

    pub fn debug_set_rtc(&mut self, real: [u8; 5], latched: [u8; 5]) {
        self.cartridge.set_bess_rtc_state(real, latched);
    }

    pub fn debug_mbc7_state(&self) -> Option<(u8, u8, u16, u16, u16, u16)> {
        self.cartridge.bess_mbc7_state()
    }

    pub fn debug_set_mbc7(
        &mut self,
        flags: u8,
        arg_bits: u8,
        cmd: u16,
        read_bits: u16,
        x: u16,
        y: u16,
    ) {
        self.cartridge
            .set_bess_mbc7_state(flags, arg_bits, cmd, read_bits, x, y);
    }

    pub fn debug_sgb_export(
        &self,
    ) -> Option<(Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>)> {
        self.sgb.as_ref().map(|s| s.bess_export_buffers())
    }

    pub fn debug_sgb_import(
        &mut self,
        tiles: &[u8],
        map: &[u8],
        pal: &[u8],
        eff: &[u8],
        ram: &[u8],
        attrmap: &[u8],
        attrfiles: &[u8],
    ) {
        if let Some(s) = &mut self.sgb {
            s.bess_import_buffers(tiles, map, pal, eff, ram, attrmap, attrfiles);
        }
    }

    pub fn debug_sgb_players(&self) -> (u8, u8) {
        (self.joypad.sgb_players_count(), self.joypad.sgb_current())
    }

    pub fn debug_set_sgb_players(&mut self, count: u8, current: u8) {
        self.joypad.set_sgb_mlt(count, current);
    }

    pub fn debug_wram_bank(&self) -> u8 {
        self.wram_bank
    }

    pub fn debug_vram_bank(&self) -> u8 {
        self.ppu.vram_bank()
    }

    pub fn debug_ram_bank(&self) -> usize {
        self.cartridge.debug_ram_bank()
    }

    pub fn cartridge_title(&self) -> String {
        self.cartridge.title()
    }

    pub fn set_clock_hz(&mut self, clock_hz: u64) {
        self.apu.set_clock_hz(clock_hz);
    }

    pub fn clock_hz(&self) -> u64 {
        self.apu.clock_hz()
    }

    pub fn set_apu_highpass_mode(&mut self, mode: crate::apu::HighPassMode) {
        self.apu.set_highpass_mode(mode);
    }

    pub fn set_apu_interference_volume(&mut self, volume: f32) {
        self.apu.set_interference_volume(volume);
    }

    pub fn cartridge_ram(&self) -> &[u8] {
        self.cartridge.ram()
    }

    pub fn cartridge_save_data(&self) -> Vec<u8> {
        self.cartridge.save_data()
    }

    pub fn set_rtc_sync_to_system(&mut self, sync: bool) {
        self.cartridge.set_rtc_sync_to_system(sync);
    }

    pub fn load_cartridge_save_data(&mut self, data: &[u8]) {
        self.cartridge.load_save_data(data);
    }

    pub fn cartridge_ram_dirty(&self) -> bool {
        self.cartridge.ram_dirty()
    }

    pub fn rumble_on(&self) -> bool {
        self.cartridge.rumble_on()
    }

    pub fn set_light_level(&mut self, level: u8) {
        self.cartridge.set_light_level(level);
    }

    pub fn set_accelerometer_values(&mut self, x_g: f32, y_g: f32) {
        self.cartridge.set_accelerometer_values(x_g, y_g);
    }

    pub fn set_ir_input(&mut self, seen: bool) {
        self.cartridge.set_ir_input(seen);
    }

    pub fn ir_transmitter(&self) -> bool {
        self.cartridge.ir_transmitter()
    }

    pub fn clear_cartridge_ram_dirty(&mut self) {
        self.cartridge.clear_ram_dirty();
    }

    pub fn set_link(&mut self, link: Option<Arc<LinkEndpoint>>) {
        self.link = link;
    }

    pub fn on_instruction_fetch(&mut self) {
        if self.boot_rom_disable_pending {
            if self.boot_rom_grace_done {
                self.boot_rom_enabled = false;
                self.boot_rom_disable_pending = false;
                self.boot_rom_grace_done = false;
                if self.console_cgb && (self.cartridge.cgb_flag() & 0x80) == 0 {
                    self.cgb = false;
                    self.compat = true;
                    self.ppu.set_cgb_mode(false, true);
                }
                if let Some(sgb) = &mut self.sgb {
                    sgb.set_boot_finished();
                }
            } else {
                self.boot_rom_grace_done = true;
            }
        }
    }

    pub fn set_workboy_enabled(&mut self, enabled: bool) {
        if enabled {
            if self.workboy.is_none() {
                self.workboy = Some(crate::workboy::WorkBoy::new());
            }
        } else {
            self.workboy = None;
        }
    }

    pub fn workboy_enabled(&self) -> bool {
        self.workboy.is_some()
    }

    pub fn workboy_set_key(&mut self, key: u8) {
        if let Some(wb) = &mut self.workboy {
            wb.set_key(key);
        }
    }

    pub fn is_pocket_camera(&self) -> bool {
        self.cartridge.is_pocket_camera()
    }

    pub fn set_camera_frame(&mut self, frame: Vec<u8>) {
        self.cartridge.set_camera_frame(frame);
    }

    pub fn set_cgb_revision(&mut self, revision: u8) {
        self.cgb_revision = revision;
        self.cgb0 = revision <= 3;
        self.apu.set_cgb_revision(revision);
        self.ppu.set_cgb_revision(revision);
    }

    pub fn set_debug_layers(&mut self, disable_bg: bool, disable_obj: bool) {
        self.ppu.set_debug_disable_bg(disable_bg);
        self.ppu.set_debug_disable_obj(disable_obj);
    }

    pub fn debug_layers(&self) -> (bool, bool) {
        self.ppu.debug_layers()
    }

    pub fn cgb_revision(&self) -> u8 {
        self.cgb_revision
    }

    pub fn take_print_jobs(&mut self) -> Vec<crate::printer::PrintJob> {
        self.printer.take_jobs()
    }

    fn link_pop_byte(&self) -> Option<u8> {
        self.link.as_ref().and_then(|link| link.pop_rx())
    }

    pub fn set_input_poller(&mut self, poller: Box<dyn FnMut() -> [bool; 8] + Send>) {
        self.input_poller.0 = Some(poller);
    }

    fn poll_input(&mut self) {
        let states = if let Some(lat) = self.input_latched {
            lat
        } else {
            let Some(poller) = self.input_poller.0.as_deref_mut() else {
                return;
            };
            poller()
        };
        let changed = self.joypad.set_buttons(states);
        if changed {
            self.if_reg |= 1 << 4;
        }
        let latched_now = self.input_latched.unwrap_or(states);
        if self.input_prev_latched.get() != latched_now {
            self.joypad_pending_change.set(true);
        }
    }

    pub fn frame_state_hash(&self, cpu: &Cpu) -> u64 {
        crate::movie::frame_state_hash(
            cpu.pc,
            cpu.af(),
            cpu.bc(),
            cpu.de(),
            cpu.hl(),
            cpu.sp,
            self.debug_div_counter(),
            self.ppu.ly(),
            self.ppu.dot(),
            &self.wram[..],
            &self.vram[..],
            self.cartridge.ram(),
        )
    }

    pub fn take_frame_lag(&self) -> bool {
        let lag = self.joypad_pending_change.get() && !self.joypad_read_this_frame.get();
        self.joypad_pending_change.set(false);
        self.joypad_read_this_frame.set(false);
        if let Some(lat) = self.input_latched {
            self.input_prev_latched.set(lat);
        }
        lag
    }

    pub fn begin_frame_input(&mut self) {
        let sampled = self.sample_input();
        self.input_latched = Some(sampled);
    }

    pub fn sample_live_input(&mut self) -> [bool; 8] {
        self.sample_input()
    }

    pub fn set_frame_input(&mut self, states: [bool; 8]) {
        self.input_latched = Some(states);
    }

    pub fn set_pending_vblank_input(&mut self, states: [bool; 8]) {
        self.pending_vblank_input = Some(states);
    }

    pub fn flush_pending_vblank_input_if_needed(&mut self, cpu_halted: bool) {
        if (self.stopped || (cpu_halted && (self.ie_reg & 0x10) != 0))
            && self.pending_vblank_input.is_some()
        {
            if let Some(states) = self.pending_vblank_input.take() {
                self.set_frame_input(states);
                self.poll_input();
            }
        }
    }

    pub fn clear_frame_input(&mut self) {
        self.input_latched = None;
    }

    pub fn frame_input_byte(&self) -> u8 {
        match self.input_latched {
            Some(lat) => {
                let mut b = 0u8;
                for (i, &down) in lat.iter().enumerate() {
                    if down {
                        b |= 1 << i;
                    }
                }
                b
            }
            None => 0,
        }
    }

    fn sample_input(&mut self) -> [bool; 8] {
        match self.input_poller.0.as_deref_mut() {
            Some(p) => p(),
            None => [false; 8],
        }
    }

    pub fn set_allow_opposites(&mut self, allow: bool) {
        self.joypad.set_allow_opposites(allow);
    }

    pub fn set_player_buttons(&mut self, player: usize, states: [bool; 8]) {
        if self.joypad.set_player_buttons(player, states) {
            self.if_reg |= 1 << 4;
        }
    }

    pub fn set_joypad_button(&mut self, button: JoypadButton, pressed: bool) {
        if self.joypad.set_button(button, pressed) {
            self.if_reg |= 1 << 4;
        }
    }

    pub fn joypad_selected_line_low(&self) -> bool {
        self.joypad.selected_line_low()
    }

    pub fn interrupt_pending(&self) -> bool {
        self.ie_reg & self.if_reg & 0x1F != 0
    }

    pub fn enter_stop(&mut self, ime: bool) {
        if self.timer.reset_div() {
            self.apu.div_event(true);
        }
        if !ime {
            self.stop_div_hold = 4;
        }
        if !self.console_cgb {
            self.ppu.blank_display();
        }
        self.stopped = true;
        self.ppu.set_stopped(self.ppu.mode() != crate::ppu::PpuMode::PixelTransfer);
    }

    // cycle reading and its side effects!
    pub fn read_cycle(&mut self, addr: u16) -> u8 {
        self.m_cycles += 1;
        self.flush_pending_cycles();
        if (0xFE00..=0xFEFF).contains(&addr) && !self.dma.blocks_oam_access() {
            self.trigger_oam_bug_read(addr);
        }
        if addr == 0xFF00 || addr == 0xFF0F {
            self.poll_input();
        }
        self.cartridge.last_read_open_bus.set(false);
        if (0xFF10..=0xFF3F).contains(&addr) || addr == 0xFF76 || addr == 0xFF77 {
            self.apu.sync_sweep_batch();
        }
        let val = self.read_raw(addr);
        if self.bus_for_addr(addr) == Bus::Main
            && addr < 0xFF00
            && !self.cartridge.last_read_open_bus.get()
        {
            self.data_bus = val;
            self.data_bus_decay_countdown = 12;
        }
        if (0xFE00..=0xFE9F).contains(&addr) && !self.is_oam_blocked() {
            self.ppu.note_cpu_oam_read(addr, &self.oam);
        }
        self.pending_t_cycles = 4;
        self.poll_input();
        val
    }

    // cycle writing and its side effects!
    pub fn write_cycle(&mut self, addr: u16, val: u8) {
        #[derive(Clone, Copy)]
        enum Conflict {
            ReadOld,
            ReadNew,
            WriteCpu,
            StatCgb,
            StatCgbDouble,
            StatDmg,
            PaletteDmg,
            PaletteCgb,
            DmgLcdc,
            SgbLcdc,
            WxDmg,
            LcdcCgb,
            LcdcCgbDouble,
            ScxDmgAndCgbDouble,
            ScyDmg,
        }

        self.m_cycles += 1;
        let pending = self.pending_t_cycles;
        self.pending_t_cycles = 0;

        let conflict = if (addr & 0xFF80) == 0xFF00 {
            if self.console_cgb {
                if self.double_speed {
                    match addr & 0x7F {
                        0x40 => Conflict::LcdcCgbDouble,
                        0x0F => Conflict::WriteCpu,
                        0x41 => Conflict::StatCgbDouble,
                        0x43 => Conflict::ScxDmgAndCgbDouble,
                        _ => Conflict::ReadOld,
                    }
                } else {
                    match addr & 0x7F {
                        0x40 => Conflict::LcdcCgb,
                        0x0F | 0x45 | 0x4B => Conflict::WriteCpu,
                        0x41 => Conflict::StatCgb,
                        0x47..=0x49 => Conflict::PaletteCgb,
                        _ => Conflict::ReadOld,
                    }
                }
            } else if self.sgb.is_some() {
                match addr & 0x7F {
                    0x0F => Conflict::WriteCpu,
                    0x40 => Conflict::SgbLcdc,
                    0x42 | 0x47..=0x49 => Conflict::ReadNew,
                    0x41 => Conflict::StatDmg,
                    0x4B => Conflict::WxDmg,
                    0x43 => Conflict::ScxDmgAndCgbDouble,
                    _ => Conflict::ReadOld,
                }
            } else {
                match addr & 0x7F {
                    0x0F => Conflict::WriteCpu,
                    0x40 => Conflict::DmgLcdc,
                    0x42 => Conflict::ScyDmg,
                    0x41 => Conflict::StatDmg,
                    0x47..=0x49 => Conflict::PaletteDmg,
                    0x4B => Conflict::WxDmg,
                    0x43 => Conflict::ScxDmgAndCgbDouble,
                    _ => Conflict::ReadOld,
                }
            }
        } else {
            Conflict::ReadOld
        };

        match conflict {
            Conflict::ReadOld => {
                self.advance_t_cycles(pending);
                if addr == 0xFF00 {
                    self.poll_input();
                }
                self.write_raw(addr, val);
                self.pending_t_cycles = 4;
            }
            Conflict::ReadNew => {
                self.advance_t_cycles(pending.saturating_sub(1));
                self.write_raw(addr, val);
                self.pending_t_cycles = 5;
            }
            Conflict::ScyDmg => {
                self.advance_t_cycles(pending.saturating_sub(2));
                self.write_raw(addr, val);
                self.pending_t_cycles = 6;
            }
            Conflict::WriteCpu => {
                self.advance_t_cycles(pending + 1);
                self.write_raw(addr, val);
                self.pending_t_cycles = 3;
            }
            Conflict::StatDmg => {
                self.advance_t_cycles(pending);
                if self.ppu.display_state() == 7 && (self.ppu.read(0xFF41) & 0x28) == 0x08 {
                    self.write_raw(addr, !0x20);
                } else {
                    self.write_raw(addr, 0xFF);
                }
                self.advance_t_cycles(1);
                self.write_raw(addr, val);
                self.pending_t_cycles = 3;
            }
            Conflict::StatCgb => {
                let old_stat = self.ppu.read(0xFF41);
                self.advance_t_cycles(pending);
                self.write_raw(addr, (old_stat & 0x40) | (val & !0x40));
                self.advance_t_cycles(1);
                self.write_raw(addr, val);
                self.pending_t_cycles = 3;
            }
            Conflict::StatCgbDouble => {
                let old_stat = self.ppu.read(0xFF41);
                self.advance_t_cycles(pending);
                self.write_raw(addr, (val & !0x08) | (old_stat & 0x08));
                self.advance_t_cycles(1);
                self.write_raw(addr, val);
                self.pending_t_cycles = 3;
            }
            Conflict::PaletteDmg => {
                self.advance_t_cycles(pending.saturating_sub(2));
                let old_val = self.ppu.read(addr);
                self.write_raw(addr, val | old_val);
                self.advance_t_cycles(1);
                self.write_raw(addr, val);
                self.pending_t_cycles = 5;
            }
            Conflict::PaletteCgb => {
                if !self.cgb0 {
                    self.advance_t_cycles(pending.saturating_sub(2));
                    self.write_raw(addr, val);
                    self.pending_t_cycles = 6;
                } else {
                    self.advance_t_cycles(pending.saturating_sub(1));
                    self.write_raw(addr, val);
                    self.pending_t_cycles = 5;
                }
            }
            Conflict::DmgLcdc => {
                let mut old_val = self.ppu.read(0xFF40);
                self.advance_t_cycles(pending.saturating_sub(2));
                if (val & 0x02 == 0)
                    && ((self.ppu.mode() == PpuMode::PixelTransfer && self.ppu.lx() == 0)
                        || self.ppu.is_during_object_fetch())
                {
                    old_val &= !0x02;
                }
                self.write_raw(0xFF40, old_val | (val & 0x01));
                self.advance_t_cycles(1);
                self.write_raw(0xFF40, val);
                if (old_val & 0x20 != 0)
                    && (val & 0x20 == 0)
                    && self.ppu.window_is_being_fetched()
                {
                    self.ppu.set_disable_window_pixel_insertion_glitch(true);
                }
                self.pending_t_cycles = 5;
            }
            Conflict::SgbLcdc => {
                let old_val = self.ppu.read(0xFF40);
                self.advance_t_cycles(pending.saturating_sub(2));
                self.write_raw(0xFF40, val);
                self.write_raw(0xFF40, old_val);
                self.advance_t_cycles(1);
                self.write_raw(0xFF40, val);
                self.pending_t_cycles = 5;
            }
            Conflict::WxDmg => {
                self.advance_t_cycles(pending);
                self.write_raw(0xFF4B, val);
                self.ppu.set_wx_just_changed(true);
                self.advance_t_cycles(1);
                self.ppu.set_wx_just_changed(false);
                self.pending_t_cycles = 3;
            }
            Conflict::LcdcCgb => {
                let old_val = self.ppu.read(0xFF40);
                if (!val & old_val) & 0x10 != 0 {
                    self.advance_t_cycles(pending);
                    self.write_raw(0xFF40, val);
                    self.ppu.set_tile_sel_glitch(true);
                    self.advance_t_cycles(1);
                    self.ppu.set_tile_sel_glitch(false);
                    self.pending_t_cycles = 3;
                } else {
                    self.advance_t_cycles(pending);
                    self.write_raw(0xFF40, val);
                    self.pending_t_cycles = 4;
                }
            }
            Conflict::LcdcCgbDouble => {
                let old_val = self.ppu.read(0xFF40);
                self.advance_t_cycles(pending.saturating_sub(2));
                self.write_raw(0xFF40, (val & !0x81) | (old_val & 0x81));
                self.ppu.set_tile_sel_glitch(((val ^ old_val) & 0x10) != 0);
                self.advance_t_cycles(2);
                self.ppu.set_tile_sel_glitch(false);
                self.write_raw(0xFF40, val);
                self.pending_t_cycles = 4;
            }
            Conflict::ScxDmgAndCgbDouble => {
                self.advance_t_cycles(pending.saturating_sub(2));
                self.write_raw(addr, val);
                self.pending_t_cycles = 6;
            }
        }
        self.poll_input();
    }

    pub fn peek(&self, addr: u16) -> u8 {
        self.read_raw(addr)
    }

    pub fn ra_peek(&self, addr: u32) -> u8 {
        if addr > 0xFFFF {
            return 0;
        }
        let addr = addr as u16;
        match addr {
            0x0000..=0x00FF => {
                if self.boot_rom_enabled {
                    if let Some(boot) = &self.boot_rom {
                        if let Some(&byte) = boot.get(addr as usize) {
                            return byte;
                        }
                    }
                }
                self.cartridge.read_rom(addr)
            }
            0x0100..=0x01FF => self.cartridge.read_rom(addr),
            0x0200..=0x08FF => {
                if self.boot_rom_enabled {
                    if let Some(boot) = &self.boot_rom {
                        if let Some(&byte) = boot.get(addr as usize - BOOT_ROM_SIZE) {
                            return byte;
                        }
                    }
                }
                self.cartridge.read_rom(addr)
            }
            0x0900..=0x7FFF => self.cartridge.read_rom(addr),
            0x8000..=0x9FFF => self.vram[self.vram_offset(addr)],
            0xA000..=0xBFFF => {
                let saved = self.cartridge.last_read_open_bus.get();
                let value = self.cartridge.read_ram(addr);
                self.cartridge.last_read_open_bus.set(saved);
                value
            }
            0xC000..=0xDFFF => self.wram[self.wram_offset(addr)],
            0xE000..=0xFDFF => self.wram[self.wram_offset(addr)],
            0xFE00..=0xFE9F => self.oam[(addr - 0xFE00) as usize],
            0xFEA0..=0xFEFF => 0x00,
            0xFF00..=0xFF7F => {
                let saved = self.joypad_read_this_frame.get();
                let value = self.read_io(addr);
                self.joypad_read_this_frame.set(saved);
                value
            }
            0xFF80..=0xFFFE => self.hram[(addr - 0xFF80) as usize],
            0xFFFF => self.ie_reg,
        }
    }

    pub fn clear_if_bit(&mut self, bit: u8) {
        self.if_reg &= !(1 << bit);
    }

    pub fn clear_ie(&mut self) {
        self.ie_reg = 0;
    }

    pub fn is_oam_blocked(&self) -> bool {
        !self.oam_accessible || self.dma.blocks_oam_access()
    }

    fn read_oam_u16(&self, byte_offset: usize) -> u16 {
        u16::from_le_bytes([self.oam[byte_offset], self.oam[byte_offset + 1]])
    }

    fn write_oam_u16(&mut self, byte_offset: usize, val: u16) {
        let bytes = val.to_le_bytes();
        self.oam[byte_offset] = bytes[0];
        self.oam[byte_offset + 1] = bytes[1];
    }

    pub fn trigger_oam_bug(&mut self, addr: u16) {
        if self.console_cgb || !(0xFE00..=0xFEFF).contains(&addr) {
            return;
        }
        let Some(row) = self.ppu.oam_bug_row() else {
            return;
        };
        if !(8..0xA0).contains(&row) {
            return;
        }
        let a = self.read_oam_u16(row);
        let b = self.read_oam_u16(row - 8);
        let c = self.read_oam_u16(row - 4);
        self.write_oam_u16(row, ((a ^ c) & (b ^ c)) ^ c);
        for i in 2..8 {
            self.oam[row + i] = self.oam[row - 8 + i];
        }
    }

    pub fn trigger_oam_bug_read(&mut self, addr: u16) {
        if self.console_cgb || !(0xFE00..=0xFEFF).contains(&addr) {
            return;
        }
        let Some(row) = self.ppu.oam_bug_row() else {
            return;
        };
        if !(8..0xA0).contains(&row) {
            return;
        }
        if (row & 0x18) == 0x10 {
            if row < 0x98 {
                let a = self.read_oam_u16(row - 16);
                let b = self.read_oam_u16(row - 8);
                let c = self.read_oam_u16(row);
                let d = self.read_oam_u16(row - 4);
                self.write_oam_u16(row - 8, (b & (a | c | d)) | (a & c & d));
                for i in 0..8 {
                    self.oam[row - 0x10 + i] = self.oam[row - 0x08 + i];
                }
            }
        } else if (row & 0x18) == 0x00 {
            if row < 0x98 {
                if row == 0x40 {
                    let b = self.read_oam_u16(row);
                    let c = self.read_oam_u16(row - 4);
                    let d = self.read_oam_u16(row - 6);
                    let e = self.read_oam_u16(row - 8);
                    let f = self.read_oam_u16(row - 14);
                    let g = self.read_oam_u16(row - 16);
                    let h = self.read_oam_u16(row - 32);
                    self.write_oam_u16(
                        row - 8,
                        (e & (h | g | (!d & f) | c | b)) | (c & g & h),
                    );
                } else {
                    let a = self.read_oam_u16(row);
                    let b = self.read_oam_u16(row - 4);
                    let c = self.read_oam_u16(row - 8);
                    let d = self.read_oam_u16(row - 16);
                    let e = self.read_oam_u16(row - 32);
                    let val = if row == 0x20 {
                        (c & (a | b | d | e)) | (a & b & d & e)
                    } else if row == 0x60 {
                        (c & (a | b | d | e)) | (b & d & e)
                    } else {
                        c | (a & b & d & e)
                    };
                    self.write_oam_u16(row - 8, val);
                }
                for i in 0..8 {
                    let v = self.oam[row - 0x08 + i];
                    self.oam[row - 0x10 + i] = v;
                    self.oam[row - 0x20 + i] = v;
                }
            }
        } else {
            let a = self.read_oam_u16(row);
            let b = self.read_oam_u16(row - 8);
            let c = self.read_oam_u16(row - 4);
            let val = b | (a & c);
            self.write_oam_u16(row - 8, val);
            self.write_oam_u16(row, val);
        }
        for i in 0..8 {
            self.oam[row + i] = self.oam[row - 8 + i];
        }
        if row == 0x80 {
            for i in 0..8 {
                self.oam[i] = self.oam[row + i];
            }
        }
    }

    fn vram_offset(&self, addr: u16) -> usize {
        self.ppu.vram_bank() as usize * 0x2000 + (addr - 0x8000) as usize
    }

    fn wram_offset(&self, addr: u16) -> usize {
        let addr = if addr >= 0xE000 { addr - 0x2000 } else { addr };
        if addr < 0xD000 {
            (addr - 0xC000) as usize
        } else {
            let bank = if self.wram_bank == 0 {
                1
            } else {
                self.wram_bank as usize
            };
            0x1000 + (bank - 1) * 0x1000 + (addr - 0xD000) as usize
        }
    }

    fn read_raw(&self, addr: u16) -> u8 {
        self.note_watch(addr);
        let orig_addr = addr;
        let addr = if self.is_addr_in_dma_use(addr) {
            if self.console_cgb
                && self.bus_for_addr(addr) == Bus::Main
                && self.dma.src >= 0xE000
            {
                self.note_cond_watch(orig_addr, 0xFF, false);
                return 0xFF;
            }
            if self.console_cgb
                && self.bus_for_addr(self.dma.src) != Bus::Ram
                && addr >= 0xC000
            {
                (self.dma.src.wrapping_sub(1) & 0x1000) | (addr & 0xFFF) | 0xC000
            } else if self.console_cgb && self.dma.src >= 0xE000 && addr >= 0xC000 {
                (self.dma.src.wrapping_sub(1) & 0x1000) | (addr & 0xFFF) | 0xC000
            } else {
                self.dma.src.wrapping_sub(1)
            }
        } else {
            addr
        };
        let val = match addr {
            0x0000..=0x00FF => {
                if self.boot_rom_enabled {
                    if let Some(boot) = &self.boot_rom {
                        if let Some(&byte) = boot.get(addr as usize) {
                            self.note_cond_watch(orig_addr, byte, false);
                            return byte;
                        }
                    }
                }
                self.read_rom_patched(addr)
            }
            0x0200..=0x08FF => {
                if self.boot_rom_enabled {
                    if let Some(boot) = &self.boot_rom {
                        if let Some(&byte) = boot.get(addr as usize - BOOT_ROM_SIZE) {
                            self.note_cond_watch(orig_addr, byte, false);
                            return byte;
                        }
                    }
                }
                self.read_rom_patched(addr)
            }
            0x0100..=0x7FFF => self.read_rom_patched(addr),
            0x8000..=0x9FFF => {
                if self.vram_accessible {
                    self.vram[self.vram_offset(addr)]
                } else {
                    0xFF
                }
            }
            0xA000..=0xBFFF => {
                let v = self.cartridge.read_ram(addr);
                if self.cartridge.last_read_open_bus.get() {
                    self.data_bus
                } else {
                    v
                }
            }
            0xC000..=0xDFFF => self.wram[self.wram_offset(addr)],
            0xE000..=0xFDFF => self.wram[self.wram_offset(addr)],
            0xFE00..=0xFE9F => {
                if self.is_oam_blocked() {
                    0xFF
                } else {
                    self.oam[(addr - 0xFE00) as usize]
                }
            }
            0xFEA0..=0xFEFF => {
                if self.is_oam_blocked() {
                    0xFF
                } else {
                    0x00
                }
            }
            0xFF00..=0xFF7F => self.read_io(addr),
            0xFF80..=0xFFFE => self.hram[(addr - 0xFF80) as usize],
            0xFFFF => self.ie_reg,
        };
        self.note_cond_watch(orig_addr, val, false);
        val
    }

    fn write_raw(&mut self, addr: u16, val: u8) {
        self.note_watch(addr);
        self.note_cond_watch(addr, val, true);
        if self.bus_for_addr(addr) == Bus::Main && addr < 0xFF00 {
            self.data_bus = val;
            self.data_bus_decay_countdown = 12;
        }
        let addr = if self.is_addr_in_dma_use(addr) {
            if self.console_cgb
                && self.bus_for_addr(addr) == Bus::Main
                && self.dma.src >= 0xE000
            {
                return;
            }
            if self.console_cgb
                && (self.dma.src < 0xC000 || self.dma.src >= 0xE000)
                && addr >= 0xC000
            {
                (self.dma.src.wrapping_sub(1) & 0x1000) | (addr & 0xFFF) | 0xC000
            } else {
                let effective = self.dma.src.wrapping_sub(1);
                if self.console_cgb && effective < 0xA000 {
                    self.oam[(self.dma.dest - 1) as usize] = 0;
                    return;
                }
                effective
            }
        } else {
            addr
        };
        match addr {
            0x0000..=0x7FFF => self.cartridge.write_rom(addr, val),
            0x8000..=0x9FFF => {
                if self.ppu.vram_write_accessible() {
                    let offset = self.vram_offset(addr);
                    self.vram[offset] = val;
                }
            }
            0xA000..=0xBFFF => self.cartridge.write_ram(addr, val),
            0xC000..=0xDFFF => {
                let offset = self.wram_offset(addr);
                self.wram[offset] = val;
            }
            0xE000..=0xFDFF => {
                let offset = self.wram_offset(addr);
                self.wram[offset] = val;
            }
            0xFE00..=0xFE9F => {
                if self.ppu.oam_write_accessible() && !self.dma.blocks_oam_access() {
                    self.oam[(addr - 0xFE00) as usize] = val;
                } else {
                    self.trigger_oam_bug(addr);
                }
            }
            0xFEA0..=0xFEFF => {
                self.trigger_oam_bug(addr);
            }
            0xFF00..=0xFF7F => self.write_io(addr, val),
            0xFF80..=0xFFFE => self.hram[(addr - 0xFF80) as usize] = val,
            0xFFFF => self.ie_reg = val,
        }
    }

    fn read_io(&self, addr: u16) -> u8 {
        match addr {
            0xFF00 => {
                self.joypad_read_this_frame.set(true);
                self.joypad.read()
            }
            0xFF01..=0xFF02 => self.serial.read(addr),
            0xFF04..=0xFF07 => self.timer.read(addr),
            0xFF0F => self.if_reg | 0xE0,
            0xFF10..=0xFF3F => self.apu.read(addr),
            0xFF40..=0xFF45 | 0xFF47..=0xFF4B => self.ppu.read(addr),
            0xFF46 => self.dma.source_page,
            0xFF4D if self.cgb => {
                0x7E | u8::from(self.double_speed) << 7 | u8::from(self.key1_armed)
            }
            0xFF4F if self.console_cgb => self.ppu.read(addr),
            0xFF55 if self.cgb => self.hdma_read_len(),
            0xFF68..=0xFF6B if self.console_cgb => self.ppu.read(addr),
            0xFF6C if self.cgb => 0xFE | self.ppu.opri(),
            0xFF4C if self.console_cgb => self.sys_reg,
            0xFF56 if self.console_cgb && self.cgb => {
                0x3E | (self.rp & 0xC0) | (self.rp & 0x01)
            }
            0xFF72..=0xFF73 if self.console_cgb => {
                self.undoc_regs[(addr - 0xFF72) as usize]
            }
            0xFF76..=0xFF77 if self.console_cgb => self.apu.read(addr),
            0xFF74 if self.cgb => self.undoc_regs[2],
            0xFF75 if self.console_cgb => 0x8F | (self.undoc_regs[3] & 0x70),
            0xFF70 if self.cgb => 0xF8 | self.wram_bank,
            0xFF50 => {
                if self.boot_rom_enabled {
                    0xFE
                } else {
                    0xFF
                }
            }
            _ => 0xFF,
        }
    }

    fn write_io(&mut self, addr: u16, val: u8) {
        match addr {
            0xFF00 => {
                self.joypad_read_this_frame.set(true);
                let old_select = self.joypad.select_bits();
                if self.joypad.write(val) {
                    self.if_reg |= 1 << 4;
                }
                if self.sgb.is_some() {
                    let completed = {
                        let sgb = self.sgb.as_mut().unwrap();
                        sgb.feed(val, (old_select >> 4) & 3)
                    };
                    if let Some(cmd) = completed {
                        if cmd[0] >> 3 == 0x11 && cmd[0] & 0xF1 != 0xF1 {
                            let count = (cmd[1] & 3) + 1;
                            let mut current = self.joypad.sgb_current();
                            if count == 3 {
                                current = current.wrapping_add(1);
                            }
                            current &= count - 1;
                            self.joypad.set_sgb_mlt(count, current);
                        } else if let Some(sgb) = &mut self.sgb {
                            sgb.execute(&cmd);
                        }
                    }
                }
            }
            0xFF01..=0xFF02 => {
                self.serial.write(addr, val);
                if addr == 0xFF02
                    && val & 0x80 != 0
                    && self.serial.is_internal_clock()
                    && self.workboy.is_some()
                {
                    let first_bit = self.serial.outgoing_bit() != 0;
                    self.workboy.as_mut().unwrap().serial_start(first_bit);
                }
                if addr == 0xFF02 && val & 0x80 != 0 && !self.serial.is_internal_clock() {
                    if let Some(link) = &self.link {
                        link.clear_rx();
                        link.send_byte(self.serial.sb_value());
                    }
                }
            }
            0xFF04..=0xFF07 => {
                if self.timer.write(addr, val) {
                    self.apu.div_event(true);
                }
            }
            0xFF0F => self.if_reg = val & 0x1F,
            0xFF10..=0xFF3F => {
                if addr == 0xFF26 {
                    let div = self.timer.div_counter();
                    let dbl = self.double_speed;
                    self.apu.note_div_apu_bit(div, dbl);
                }
                self.apu.write(addr, val)
            }
            0xFF40..=0xFF45 | 0xFF47..=0xFF4B => {
                let was_lcd_on = self.ppu.is_lcd_enabled();
                let prev_mode = self.ppu.mode();
                if self.ppu.write(addr, val) {
                    self.if_reg |= 1 << 1;
                }
                if addr == 0xFF40 && was_lcd_on && !self.ppu.is_lcd_enabled() {
                    if self.hdma_hblank_mode && prev_mode != PpuMode::HBlank {
                        self.hdma_block_active = true;
                    }
                    if !self.prev_in_vblank {
                        if let Some(states) = self.pending_vblank_input.take() {
                            self.set_frame_input(states);
                            self.poll_input();
                        }
                    }
                    self.prev_in_vblank = true;
                } else if addr == 0xFF40 && !was_lcd_on && self.ppu.is_lcd_enabled() {
                    self.prev_in_vblank = false;
                }
                self.vram_accessible = self.ppu.vram_accessible();
                self.oam_accessible = self.ppu.oam_accessible();
            }
            0xFF46 => self.dma.start(val),
            0xFF4D if self.cgb => self.key1_armed = val & 0x01 != 0,
            0xFF4F if self.console_cgb => {
                self.ppu.write(addr, val);
            }
            0xFF51 if self.cgb => {
                self.hdma_src = (self.hdma_src & 0x00F0) | ((val as u16) << 8);
                if self.hdma_src >= 0xE000 {
                    self.hdma_src |= 0xF000;
                }
            }
            0xFF52 if self.cgb => {
                self.hdma_src = (self.hdma_src & 0xFF00) | ((val as u16) & 0xF0);
            }
            0xFF53 if self.cgb => {
                self.hdma_dst = (self.hdma_dst & 0x00F0) | ((val as u16) << 8);
            }
            0xFF54 if self.cgb => {
                self.hdma_dst = (self.hdma_dst & 0xFF00) | ((val as u16) & 0xF0);
            }
            0xFF55 if self.cgb => self.write_hdma_len(val),
            0xFF68..=0xFF6B if self.console_cgb => {
                self.ppu.write(addr, val);
            }
            0xFF6C if self.console_cgb => {
                if self.boot_rom_enabled || (self.sys_reg & 0x08) != 0 {
                    self.ppu.set_opri(val);
                }
            }
            0xFF56 if self.cgb => self.rp = val & 0xC1,
            0xFF72..=0xFF73 if self.console_cgb => {
                let index = (addr - 0xFF72) as usize;
                self.undoc_regs[index] = val;
            }
            0xFF76..=0xFF77 if self.console_cgb => {}
            0xFF74 if self.cgb => self.undoc_regs[2] = val,
            0xFF75 if self.console_cgb => {
                self.undoc_regs[3] = (self.undoc_regs[3] & !0x70) | (val & 0x70);
            }
            0xFF70 if self.cgb => {
                self.wram_bank = val & 0x07;
            }
            0xFF4C if self.console_cgb && self.boot_rom_enabled => {
                self.sys_reg = val;
                let is_compat = (val & 0x0C) != 0;
                self.compat = is_compat;
                self.cgb = !is_compat;
                self.ppu.set_cgb_mode(!is_compat, is_compat);
            }
            0xFF50 => {
                if val != 0 && self.boot_rom_enabled {
                    self.boot_rom_disable_pending = true;
                    self.boot_rom_grace_done = false;
                }
            }
            _ => {}
        }
    }

    fn hdma_read_len(&self) -> u8 {
        let active = self.hdma_block_active || self.hdma_hblank_mode;
        (if active { 0 } else { 0x80 }) | (self.hdma_remaining.wrapping_sub(1) & 0x7F)
    }

    fn write_hdma_len(&mut self, val: u8) {
        self.hdma_remaining = (val & 0x7F) + 1;
        if (val & 0x80) == 0 && self.hdma_hblank_mode {
            self.hdma_hblank_mode = false;
            return;
        }
        self.hdma_block_active = (val & 0x80) == 0;
        self.hdma_hblank_mode = (val & 0x80) != 0;
        if self.hdma_hblank_mode
            && self.ppu.mode() == PpuMode::HBlank
            && self.ppu.display_state() != 7
        {
            self.hdma_block_active = true;
        }
        self.hdma_active = self.hdma_block_active || self.hdma_hblank_mode;
    }

    pub fn run_hdma_if_needed(&mut self) {
        if !self.hdma_block_active {
            return;
        }
        let cycles: u8 = if self.double_speed { 4 } else { 2 };
        let vram_base: usize = if self.ppu.vram_bank() != 0 { 0x2000 } else { 0 };
        let mut total_t: u32 = cycles as u32;
        self.advance_t_cycles(cycles);
        while self.hdma_block_active {
            let src = self.hdma_src;
            let byte = if src < 0x8000 || (src & 0xE000) == 0xC000 || (src & 0xE000) == 0xA000 {
                self.read_dma_source(src)
            } else {
                0xFF
            };
            self.hdma_src = self.hdma_src.wrapping_add(1);
            total_t += cycles as u32;
            self.advance_t_cycles(cycles);
            let addr = (self.hdma_dst & 0x1FFF) as usize;
            self.hdma_dst = self.hdma_dst.wrapping_add(1);
            self.vram[vram_base + addr] = byte;
            if self.ppu.vram_write_blocked() {
                self.vram[(vram_base ^ 0x2000) + addr] = byte;
            }
            if (self.hdma_dst & 0x0F) == 0 {
                self.hdma_remaining = self.hdma_remaining.wrapping_sub(1);
                if self.hdma_remaining == 0 || self.hdma_dst == 0 {
                    self.hdma_block_active = false;
                    self.hdma_hblank_mode = false;
                } else if self.hdma_hblank_mode {
                    self.hdma_block_active = false;
                }
            }
        }
        if !self.double_speed {
            total_t += 2;
            self.advance_t_cycles(2);
        }
        self.hdma_active = self.hdma_hblank_mode;
        self.m_cycles += (total_t / 4) as u64;
    }

    fn step_oam_dma(&mut self) {
        if self.dma.dest == 0xA1 {
            return;
        }
        if self.dma.dest == 0xFF {
            self.dma.dest = 0;
            return;
        }
        if self.dma.dest >= OAM_DMA_BYTES {
            self.dma.dest = 0xA1;
            return;
        }
        let idx = self.dma.dest as usize;
        let byte = if self.dma.src >= 0xE000 {
            if self.console_cgb {
                0xFF
            } else {
                self.read_dma_source(self.dma.src & !0x2000)
            }
        } else {
            self.read_dma_source(self.dma.src)
        };
        self.oam[idx] = byte;
        self.dma.dest += 1;
        self.dma.src = self.dma.src.wrapping_add(1);
    }

    fn bus_for_addr(&self, addr: u16) -> Bus {
        if addr < 0x8000 {
            Bus::Main
        } else if addr < 0xA000 {
            Bus::Vram
        } else if addr < 0xC000 {
            Bus::Main
        } else if self.console_cgb {
            Bus::Ram
        } else {
            Bus::Main
        }
    }

    fn is_addr_in_dma_use(&self, addr: u16) -> bool {
        if !self.dma.is_active() || addr >= 0xFE00 {
            return false;
        }
        if self.dma.dest == 0xFF || self.dma.dest == 0 {
            return false;
        }
        if self.dma.src == addr {
            return false;
        }
        if self.dma.src >= 0xE000 && (self.dma.src & !0x2000) == addr {
            return false;
        }
        if self.console_cgb {
            if addr >= 0xC000 {
                return self.bus_for_addr(self.dma.src) != Bus::Vram;
            }
            if self.dma.src >= 0xE000 {
                return self.bus_for_addr(addr) != Bus::Vram;
            }
        }
        self.bus_for_addr(addr) == self.bus_for_addr(self.dma.src)
    }

    fn read_dma_source(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x7FFF => self.read_rom_patched(addr),
            0x8000..=0x9FFF => self.vram[self.vram_offset(addr)],
            0xA000..=0xBFFF => self.cartridge.read_ram(addr),
            0xC000..=0xDFFF => self.wram[self.wram_offset(addr)],
            0xE000..=0xFFFF => self.wram[self.wram_offset(addr & 0xDFFF)],
        }
    }
}

