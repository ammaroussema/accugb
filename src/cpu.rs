// the core processing unit for the gb and its variants! should be accurate enough considering it passes blargg's tests!
use crate::bus::MemoryBus;

const FLAG_Z: u8 = 0x80;
const FLAG_N: u8 = 0x40;
const FLAG_H: u8 = 0x20;
const FLAG_C: u8 = 0x10;
const STOP_STABILIZATION_M_CYCLES: u32 = 32_768;
const SPEED_SWITCH_M_CYCLES: u32 = 32_770;

#[derive(Debug, Clone, PartialEq, Eq)]
// cpu state and registers!
pub struct Cpu {
    pub a: u8,
    pub f: u8,
    pub b: u8,
    pub c: u8,
    pub d: u8,
    pub e: u8,
    pub h: u8,
    pub l: u8,
    pub sp: u16,
    pub pc: u16,
    pub ime: bool,
    pub ime_scheduled: bool,
    pub halted: bool,
    pub stopped: bool,
    pub stop_stabilization_m_cycles: u32,
    pub speed_switch_m_cycles: u32,
    halt_bug: bool,
    just_halted: bool,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    pub fn new() -> Self {
        Self {
            a: 0,
            f: 0,
            b: 0,
            c: 0,
            d: 0,
            e: 0,
            h: 0,
            l: 0,
            sp: 0xFFFE,
            pc: 0,
            ime: false,
            ime_scheduled: false,
            halted: false,
            stopped: false,
            stop_stabilization_m_cycles: 0,
            speed_switch_m_cycles: 0,
            halt_bug: false,
            just_halted: false,
        }
    }

    pub fn new_dmg_post_boot() -> Self {
        Self {
            a: 0x01,
            f: 0xB0,
            b: 0x00,
            c: 0x13,
            d: 0x00,
            e: 0xD8,
            h: 0x01,
            l: 0x4D,
            sp: 0xFFFE,
            pc: 0x0100,
            ime: false,
            ime_scheduled: false,
            halted: false,
            stopped: false,
            stop_stabilization_m_cycles: 0,
            speed_switch_m_cycles: 0,
            halt_bug: false,
            just_halted: false,
        }
    }

    pub fn new_dmg0_post_boot() -> Self {
        Self {
            a: 0x01,
            f: 0x00,
            b: 0xFF,
            c: 0x13,
            d: 0x00,
            e: 0xC1,
            h: 0x84,
            l: 0x03,
            sp: 0xFFFE,
            pc: 0x0100,
            ime: false,
            ime_scheduled: false,
            halted: false,
            stopped: false,
            stop_stabilization_m_cycles: 0,
            speed_switch_m_cycles: 0,
            halt_bug: false,
            just_halted: false,
        }
    }

    pub fn new_mgb_post_boot() -> Self {
        let mut cpu = Self::new_dmg_post_boot();
        cpu.a = 0xFF;
        cpu
    }

    pub fn new_sgb_post_boot(sgb2: bool) -> Self {
        Self {
            a: if sgb2 { 0xFF } else { 0x01 },
            f: 0x00,
            b: 0x00,
            c: 0x14,
            d: 0x00,
            e: 0x00,
            h: 0xC0,
            l: 0x60,
            sp: 0xFFFE,
            pc: 0x0100,
            ime: false,
            ime_scheduled: false,
            halted: false,
            stopped: false,
            stop_stabilization_m_cycles: 0,
            speed_switch_m_cycles: 0,
            halt_bug: false,
            just_halted: false,
        }
    }

    pub fn new_agb_post_boot() -> Self {
        Self {
            a: 0x11,
            f: 0x00,
            b: 0x01,
            c: 0x00,
            d: 0xFF,
            e: 0x56,
            h: 0x00,
            l: 0x0D,
            sp: 0xFFFE,
            pc: 0x0100,
            ime: false,
            ime_scheduled: false,
            halted: false,
            stopped: false,
            stop_stabilization_m_cycles: 0,
            speed_switch_m_cycles: 0,
            halt_bug: false,
            just_halted: false,
        }
    }

    pub fn new_agb_compat_post_boot(b: u8) -> Self {
        let (h, l) = if b == 0x43 || b == 0x58 {
            (0x99, 0x1A)
        } else {
            (0x00, 0x7C)
        };
        Self {
            a: 0x11,
            f: u8::from(b == 0xFF) << 7 | u8::from(b & 0x0F == 0x0F) << 5,
            b: b.wrapping_add(1),
            c: 0x00,
            d: 0x00,
            e: 0x08,
            h,
            l,
            sp: 0xFFFE,
            pc: 0x0100,
            ime: false,
            ime_scheduled: false,
            halted: false,
            stopped: false,
            stop_stabilization_m_cycles: 0,
            speed_switch_m_cycles: 0,
            halt_bug: false,
            just_halted: false,
        }
    }

    pub fn new_cgb_post_boot() -> Self {
        Self {
            a: 0x11,
            f: 0x80,
            b: 0x00,
            c: 0x00,
            d: 0xFF,
            e: 0x56,
            h: 0x00,
            l: 0x0D,
            sp: 0xFFFE,
            pc: 0x0100,
            ime: false,
            ime_scheduled: false,
            halted: false,
            stopped: false,
            stop_stabilization_m_cycles: 0,
            speed_switch_m_cycles: 0,
            halt_bug: false,
            just_halted: false,
        }
    }

    pub fn new_cgb_compat_post_boot(b: u8) -> Self {
        let (h, l) = if b == 0x43 || b == 0x58 {
            (0x99, 0x1A)
        } else {
            (0x00, 0x7C)
        };
        Self {
            a: 0x11,
            f: 0x80 | u8::from(b & 0x0F == 0x0F) << 5,
            b,
            c: 0x00,
            d: 0x00,
            e: 0x08,
            h,
            l,
            sp: 0xFFFE,
            pc: 0x0100,
            ime: false,
            ime_scheduled: false,
            halted: false,
            stopped: false,
            stop_stabilization_m_cycles: 0,
            speed_switch_m_cycles: 0,
            halt_bug: false,
            just_halted: false,
        }
    }

    pub fn snapshot(&self, out: &mut Vec<u8>) {
        let mut w = crate::snapshot::Writer::new(out);
        w.u8(self.a);
        w.u8(self.f);
        w.u8(self.b);
        w.u8(self.c);
        w.u8(self.d);
        w.u8(self.e);
        w.u8(self.h);
        w.u8(self.l);
        w.u16(self.sp);
        w.u16(self.pc);
        w.bool(self.ime);
        w.bool(self.ime_scheduled);
        w.bool(self.halted);
        w.bool(self.stopped);
        w.u32(self.stop_stabilization_m_cycles);
        w.u32(self.speed_switch_m_cycles);
        w.bool(self.halt_bug);
        w.bool(self.just_halted);
    }

    pub fn restore_snapshot(&mut self, r: &mut crate::snapshot::Reader) -> Option<()> {
        self.a = r.u8()?;
        self.f = r.u8()?;
        self.b = r.u8()?;
        self.c = r.u8()?;
        self.d = r.u8()?;
        self.e = r.u8()?;
        self.h = r.u8()?;
        self.l = r.u8()?;
        self.sp = r.u16()?;
        self.pc = r.u16()?;
        self.ime = r.bool()?;
        self.ime_scheduled = r.bool()?;
        self.halted = r.bool()?;
        self.stopped = r.bool()?;
        self.stop_stabilization_m_cycles = r.u32()?;
        self.speed_switch_m_cycles = r.u32()?;
        self.halt_bug = r.bool()?;
        self.just_halted = r.bool()?;
        Some(())
    }

    pub fn af(&self) -> u16 {
        u16::from_be_bytes([self.a, self.f])
    }

    pub fn bc(&self) -> u16 {
        u16::from_be_bytes([self.b, self.c])
    }

    pub fn de(&self) -> u16 {
        u16::from_be_bytes([self.d, self.e])
    }

    pub fn hl(&self) -> u16 {
        u16::from_be_bytes([self.h, self.l])
    }

    pub fn set_af(&mut self, val: u16) {
        self.a = (val >> 8) as u8;
        self.f = (val as u8) & 0xF0;
    }

    pub fn set_bc(&mut self, val: u16) {
        self.b = (val >> 8) as u8;
        self.c = val as u8;
    }

    pub fn set_de(&mut self, val: u16) {
        self.d = (val >> 8) as u8;
        self.e = val as u8;
    }

    pub fn set_hl(&mut self, val: u16) {
        self.h = (val >> 8) as u8;
        self.l = val as u8;
    }

    pub fn flag_z(&self) -> bool {
        self.f & FLAG_Z != 0
    }

    pub fn flag_n(&self) -> bool {
        self.f & FLAG_N != 0
    }

    pub fn flag_h(&self) -> bool {
        self.f & FLAG_H != 0
    }

    pub fn flag_c(&self) -> bool {
        self.f & FLAG_C != 0
    }

    fn set_flags(&mut self, z: bool, n: bool, h: bool, c: bool) {
        self.f = (if z { FLAG_Z } else { 0 })
            | (if n { FLAG_N } else { 0 })
            | (if h { FLAG_H } else { 0 })
            | (if c { FLAG_C } else { 0 });
    }

    // cpu stepping!!
    pub fn step(&mut self, bus: &mut MemoryBus) {
        if bus.intro_active() {
            bus.tick_m_cycle_halted();
            if !bus.intro_active() {
                bus.restore_boot_state();
            }
            return;
        }

        if bus.hdma_cpu_paused() {
            bus.tick_m_cycle();
            return;
        }

        if self.stopped {
            if bus.joypad_selected_line_low() {
                self.stopped = false;
                bus.leave_stop();
                self.stop_stabilization_m_cycles = STOP_STABILIZATION_M_CYCLES;
            } else {
                bus.tick_m_cycle_stopped();
                return;
            }
        }

        if self.stop_stabilization_m_cycles > 0 {
            if bus.interrupt_pending() {
                self.stop_stabilization_m_cycles = 0;
            } else {
                bus.tick_m_cycle_halted();
                self.stop_stabilization_m_cycles -= 1;
                return;
            }
        }

        if self.speed_switch_m_cycles > 0 {
            if bus.interrupt_pending() {
                self.speed_switch_m_cycles = 0;
                bus.end_speed_switch();
            } else {
                bus.tick_m_cycle_halted();
                self.speed_switch_m_cycles -= 1;
                if self.speed_switch_m_cycles == 0 {
                    self.halted = false;
                    bus.end_speed_switch();
                }
                return;
            }
        }

        if self.halted {
            bus.note_halted_m_cycle();
            if !bus.is_cgb() && !self.just_halted {
                bus.advance_halted_t_cycles(2);
            }
            let pending = bus.peek(0xFFFF) & bus.peek(0xFF0F) & 0x1F;
            bus.advance_halted_t_cycles(if bus.is_cgb() || self.just_halted { 4 } else { 2 });
            self.just_halted = false;
            let effective_ime = self.ime;
            if self.ime_scheduled {
                self.ime = true;
                self.ime_scheduled = false;
            }
            if !effective_ime && pending != 0 {
                self.halted = false;
                return;
            }
            if effective_ime && pending != 0 {
                self.halted = false;
                self.enter_isr(bus);
                bus.flush_pending_cycles();
                return;
            }
            return;
        }

        if self.service_interrupts(bus) {
            bus.flush_pending_cycles();
            return;
        }

        if self.ime_scheduled {
            self.ime = true;
            self.ime_scheduled = false;
        }

        bus.on_instruction_fetch();
        let opcode = self.fetch_u8(bus);
        bus.run_hdma_if_needed();
        self.execute(opcode, bus);

        bus.flush_pending_cycles();
    }

    fn service_interrupts(&mut self, bus: &mut MemoryBus) -> bool {
        let pending = bus.peek(0xFFFF) & bus.peek(0xFF0F) & 0x1F;
        if pending == 0 {
            return false;
        }

        self.halted = false;

        if !self.ime {
            return false;
        }

        self.enter_isr(bus);
        true
    }

    fn enter_isr(&mut self, bus: &mut MemoryBus) {
        self.ime = false;
        self.ime_scheduled = false;

        let _ = bus.read_cycle(self.pc);
        self.pc = self.pc.wrapping_add(1);
        bus.tick_m_cycle_oam_bug(self.pc);
        self.pc = self.pc.wrapping_sub(1);
        bus.trigger_oam_bug(self.sp);
        bus.tick_m_cycle();

        self.sp = self.sp.wrapping_sub(1);
        bus.write_cycle(self.sp, (self.pc >> 8) as u8);

        let ie = bus.peek(0xFFFF) & 0x1F;
        let if_val = if self.sp == 0xFF10 {
            self.sp = self.sp.wrapping_sub(1);
            bus.cycle_write_if(self.pc as u8)
        } else {
            self.sp = self.sp.wrapping_sub(1);
            bus.write_cycle(self.sp, self.pc as u8);
            bus.peek(0xFF0F) & 0x1F
        };
        let effective = ie & if_val;
        let vector = if effective != 0 {
            let bit = effective.trailing_zeros() as u8;
            bus.dispatch_finish_pending();
            bus.clear_if_bit(bit);
            0x0040 + (bit as u16) * 8
        } else {
            0x0000
        };

        bus.flush_pending_cycles();
        self.pc = vector;
    }

    fn fetch_u8(&mut self, bus: &mut MemoryBus) -> u8 {
        let val = bus.read_cycle(self.pc);
        if self.halt_bug {
            self.halt_bug = false;
        } else {
            self.pc = self.pc.wrapping_add(1);
        }
        val
    }

    fn fetch_u16(&mut self, bus: &mut MemoryBus) -> u16 {
        let lo = self.fetch_u8(bus);
        let hi = self.fetch_u8(bus);
        u16::from_le_bytes([lo, hi])
    }

    fn push_u16(&mut self, bus: &mut MemoryBus, val: u16) {
        self.sp = self.sp.wrapping_sub(1);
        bus.write_cycle(self.sp, (val >> 8) as u8);
        self.sp = self.sp.wrapping_sub(1);
        bus.write_cycle(self.sp, val as u8);
    }

    fn pop_u16(&mut self, bus: &mut MemoryBus) -> u16 {
        let lo = bus.read_cycle(self.sp);
        self.sp = self.sp.wrapping_add(1);
        let hi = bus.read_cycle(self.sp);
        self.sp = self.sp.wrapping_add(1);
        u16::from_le_bytes([lo, hi])
    }

    fn read_r8(&self, idx: u8, bus: &mut MemoryBus) -> u8 {
        match idx {
            0 => self.b,
            1 => self.c,
            2 => self.d,
            3 => self.e,
            4 => self.h,
            5 => self.l,
            6 => bus.read_cycle(self.hl()),
            7 => self.a,
            _ => unreachable!(),
        }
    }

    fn write_r8(&mut self, idx: u8, val: u8, bus: &mut MemoryBus) {
        match idx {
            0 => self.b = val,
            1 => self.c = val,
            2 => self.d = val,
            3 => self.e = val,
            4 => self.h = val,
            5 => self.l = val,
            6 => bus.write_cycle(self.hl(), val),
            7 => self.a = val,
            _ => unreachable!(),
        }
    }

    fn read_r16(&self, idx: u8) -> u16 {
        match idx {
            0 => self.bc(),
            1 => self.de(),
            2 => self.hl(),
            3 => self.sp,
            _ => unreachable!(),
        }
    }

    fn write_r16(&mut self, idx: u8, val: u16) {
        match idx {
            0 => self.set_bc(val),
            1 => self.set_de(val),
            2 => self.set_hl(val),
            3 => self.sp = val,
            _ => unreachable!(),
        }
    }

    fn check_cc(&self, cc: u8) -> bool {
        match cc {
            0 => !self.flag_z(),
            1 => self.flag_z(),
            2 => !self.flag_c(),
            3 => self.flag_c(),
            _ => unreachable!(),
        }
    }

    fn execute(&mut self, opcode: u8, bus: &mut MemoryBus) {
        match opcode {
            0x00 => {}
            0x10 => {
                bus.flush_pending_cycles();
                let _ = bus.peek(self.pc);
                let joypad_low = bus.joypad_selected_line_low();
                let speed_switch = bus.is_cgb() && bus.key1_armed() && !joypad_low;
                let immediate_exit = speed_switch || joypad_low;
                let interrupt_pending = bus.interrupt_pending();
                if !joypad_low {
                    bus.enter_stop(self.ime);
                }
                if !interrupt_pending {
                    let _ = self.fetch_u8(bus);
                }
                if speed_switch {
                    bus.flush_pending_cycles();
                    bus.begin_speed_switch(interrupt_pending);
                }
                if immediate_exit {
                    bus.leave_stop();
                    if !interrupt_pending {
                        self.halted = true;
                        self.just_halted = true;
                        if speed_switch {
                            self.speed_switch_m_cycles = SPEED_SWITCH_M_CYCLES;
                        }
                    } else {
                        self.speed_switch_m_cycles = 0;
                    }
                } else {
                    self.stopped = true;
                }
            }
            0x76 => {
                bus.flush_pending_cycles();
                if (0xFE00..=0xFEFF).contains(&self.pc) && !bus.is_oam_blocked() {
                    bus.trigger_oam_bug(self.pc);
                }
                let pending = bus.peek(0xFFFF) & bus.peek(0xFF0F) & 0x1F;
                if pending != 0 {
                    if self.ime {
                        self.halted = false;
                        self.pc = self.pc.wrapping_sub(1);
                    } else {
                        self.halted = false;
                        self.halt_bug = true;
                    }
                } else {
                    self.halted = true;
                }
                self.just_halted = true;
            }
            0xF3 => {
                self.ime = false;
                self.ime_scheduled = false;
            }
            0xFB => {
                self.ime_scheduled = true;
            }

            0x01 | 0x11 | 0x21 | 0x31 => {
                let val = self.fetch_u16(bus);
                self.write_r16(opcode >> 4, val);
            }
            0x08 => {
                let addr = self.fetch_u16(bus);
                bus.write_cycle(addr, self.sp as u8);
                bus.write_cycle(addr.wrapping_add(1), (self.sp >> 8) as u8);
            }
            0xF9 => {
                bus.tick_m_cycle_oam_bug(self.hl());
                self.sp = self.hl();
            }
            0xF8 => {
                let offset = self.fetch_u8(bus) as i8 as i16 as u16;
                bus.tick_m_cycle();
                let sp = self.sp;
                let res = sp.wrapping_add(offset);
                let h = ((sp & 0x0F) + (offset & 0x0F)) > 0x0F;
                let c = ((sp & 0xFF) + (offset & 0xFF)) > 0xFF;
                self.set_flags(false, false, h, c);
                self.set_hl(res);
            }
            0xE8 => {
                let offset = self.fetch_u8(bus) as i8 as i16 as u16;
                bus.tick_m_cycle();
                bus.tick_m_cycle();
                let sp = self.sp;
                let res = sp.wrapping_add(offset);
                let h = ((sp & 0x0F) + (offset & 0x0F)) > 0x0F;
                let c = ((sp & 0xFF) + (offset & 0xFF)) > 0xFF;
                self.set_flags(false, false, h, c);
                self.sp = res;
            }

            0x02 => bus.write_cycle(self.bc(), self.a),
            0x12 => bus.write_cycle(self.de(), self.a),
            0x22 => {
                let hl = self.hl();
                bus.write_cycle(hl, self.a);
                self.set_hl(hl.wrapping_add(1));
            }
            0x32 => {
                let hl = self.hl();
                bus.write_cycle(hl, self.a);
                self.set_hl(hl.wrapping_sub(1));
            }
            0x0A => self.a = bus.read_cycle(self.bc()),
            0x1A => self.a = bus.read_cycle(self.de()),
            0x2A => {
                let hl = self.hl();
                self.a = bus.read_cycle(hl);
                self.set_hl(hl.wrapping_add(1));
            }
            0x3A => {
                let hl = self.hl();
                self.a = bus.read_cycle(hl);
                self.set_hl(hl.wrapping_sub(1));
            }

            0x06 | 0x0E | 0x16 | 0x1E | 0x26 | 0x2E | 0x36 | 0x3E => {
                let val = self.fetch_u8(bus);
                self.write_r8((opcode >> 3) & 0x07, val, bus);
            }

            0x40..=0x75 | 0x77..=0x7F => {
                let dst = (opcode >> 3) & 0x07;
                let src = opcode & 0x07;
                let val = self.read_r8(src, bus);
                self.write_r8(dst, val, bus);
            }

            0xE0 => {
                let offset = self.fetch_u8(bus) as u16;
                bus.write_cycle(0xFF00 | offset, self.a);
            }
            0xF0 => {
                let offset = self.fetch_u8(bus) as u16;
                self.a = bus.read_cycle(0xFF00 | offset);
            }
            0xE2 => bus.write_cycle(0xFF00 | (self.c as u16), self.a),
            0xF2 => self.a = bus.read_cycle(0xFF00 | (self.c as u16)),
            0xEA => {
                let addr = self.fetch_u16(bus);
                bus.write_cycle(addr, self.a);
            }
            0xFA => {
                let addr = self.fetch_u16(bus);
                self.a = bus.read_cycle(addr);
            }

            0xC5 => {
                bus.tick_m_cycle_oam_bug(self.sp);
                self.push_u16(bus, self.bc());
            }
            0xD5 => {
                bus.tick_m_cycle_oam_bug(self.sp);
                self.push_u16(bus, self.de());
            }
            0xE5 => {
                bus.tick_m_cycle_oam_bug(self.sp);
                self.push_u16(bus, self.hl());
            }
            0xF5 => {
                bus.tick_m_cycle_oam_bug(self.sp);
                self.push_u16(bus, self.af());
            }
            0xC1 => {
                let val = self.pop_u16(bus);
                self.set_bc(val);
            }
            0xD1 => {
                let val = self.pop_u16(bus);
                self.set_de(val);
            }
            0xE1 => {
                let val = self.pop_u16(bus);
                self.set_hl(val);
            }
            0xF1 => {
                let val = self.pop_u16(bus);
                self.set_af(val);
            }

            0x03 | 0x13 | 0x23 | 0x33 => {
                let idx = opcode >> 4;
                let val = self.read_r16(idx);
                bus.tick_m_cycle_oam_bug(val);
                self.write_r16(idx, val.wrapping_add(1));
            }
            0x0B | 0x1B | 0x2B | 0x3B => {
                let idx = opcode >> 4;
                let val = self.read_r16(idx);
                bus.tick_m_cycle_oam_bug(val);
                self.write_r16(idx, val.wrapping_sub(1));
            }
            0x09 | 0x19 | 0x29 | 0x39 => {
                bus.tick_m_cycle();
                let hl = self.hl();
                let rr = self.read_r16(opcode >> 4);
                let (res, carry) = hl.overflowing_add(rr);
                let h = ((hl & 0x0FFF) + (rr & 0x0FFF)) > 0x0FFF;
                self.set_flags(self.flag_z(), false, h, carry);
                self.set_hl(res);
            }

            0x04 | 0x0C | 0x14 | 0x1C | 0x24 | 0x2C | 0x34 | 0x3C => {
                let idx = (opcode >> 3) & 0x07;
                let val = self.read_r8(idx, bus);
                let res = val.wrapping_add(1);
                self.set_flags(res == 0, false, (val & 0x0F) == 0x0F, self.flag_c());
                self.write_r8(idx, res, bus);
            }
            0x05 | 0x0D | 0x15 | 0x1D | 0x25 | 0x2D | 0x35 | 0x3D => {
                let idx = (opcode >> 3) & 0x07;
                let val = self.read_r8(idx, bus);
                let res = val.wrapping_sub(1);
                self.set_flags(res == 0, true, (val & 0x0F) == 0x00, self.flag_c());
                self.write_r8(idx, res, bus);
            }

            0x80..=0x87 => {
                let val = self.read_r8(opcode & 0x07, bus);
                self.alu_add(val, false);
            }
            0x88..=0x8F => {
                let val = self.read_r8(opcode & 0x07, bus);
                self.alu_add(val, self.flag_c());
            }
            0x90..=0x97 => {
                let val = self.read_r8(opcode & 0x07, bus);
                self.alu_sub(val, false);
            }
            0x98..=0x9F => {
                let val = self.read_r8(opcode & 0x07, bus);
                self.alu_sub(val, self.flag_c());
            }
            0xA0..=0xA7 => {
                let val = self.read_r8(opcode & 0x07, bus);
                self.alu_and(val);
            }
            0xA8..=0xAF => {
                let val = self.read_r8(opcode & 0x07, bus);
                self.alu_xor(val);
            }
            0xB0..=0xB7 => {
                let val = self.read_r8(opcode & 0x07, bus);
                self.alu_or(val);
            }
            0xB8..=0xBF => {
                let val = self.read_r8(opcode & 0x07, bus);
                self.alu_cp(val);
            }

            0xC6 => {
                let val = self.fetch_u8(bus);
                self.alu_add(val, false);
            }
            0xCE => {
                let val = self.fetch_u8(bus);
                self.alu_add(val, self.flag_c());
            }
            0xD6 => {
                let val = self.fetch_u8(bus);
                self.alu_sub(val, false);
            }
            0xDE => {
                let val = self.fetch_u8(bus);
                self.alu_sub(val, self.flag_c());
            }
            0xE6 => {
                let val = self.fetch_u8(bus);
                self.alu_and(val);
            }
            0xEE => {
                let val = self.fetch_u8(bus);
                self.alu_xor(val);
            }
            0xF6 => {
                let val = self.fetch_u8(bus);
                self.alu_or(val);
            }
            0xFE => {
                let val = self.fetch_u8(bus);
                self.alu_cp(val);
            }

            0x07 => {
                let c = self.a & 0x80 != 0;
                self.a = self.a.rotate_left(1);
                self.set_flags(false, false, false, c);
            }
            0x0F => {
                let c = self.a & 0x01 != 0;
                self.a = self.a.rotate_right(1);
                self.set_flags(false, false, false, c);
            }
            0x17 => {
                let old_c = u8::from(self.flag_c());
                let c = self.a & 0x80 != 0;
                self.a = (self.a << 1) | old_c;
                self.set_flags(false, false, false, c);
            }
            0x1F => {
                let old_c = u8::from(self.flag_c()) << 7;
                let c = self.a & 0x01 != 0;
                self.a = (self.a >> 1) | old_c;
                self.set_flags(false, false, false, c);
            }

            0x27 => self.alu_daa(),
            0x2F => {
                self.a = !self.a;
                self.set_flags(self.flag_z(), true, true, self.flag_c());
            }
            0x37 => self.set_flags(self.flag_z(), false, false, true),
            0x3F => self.set_flags(self.flag_z(), false, false, !self.flag_c()),

            0x18 => {
                let offset = self.fetch_u8(bus) as i8 as i16 as u16;
                self.pc = self.pc.wrapping_add(offset);
                bus.tick_m_cycle_oam_bug(self.pc);
            }
            0x20 | 0x28 | 0x30 | 0x38 => {
                let offset = self.fetch_u8(bus) as i8 as i16 as u16;
                if self.check_cc((opcode >> 3) & 0x03) {
                    self.pc = self.pc.wrapping_add(offset);
                    bus.tick_m_cycle_oam_bug(self.pc);
                }
            }

            0xC3 => {
                let addr = self.fetch_u16(bus);
                bus.tick_m_cycle();
                self.pc = addr;
            }
            0xC2 | 0xCA | 0xD2 | 0xDA => {
                let addr = self.fetch_u16(bus);
                if self.check_cc((opcode >> 3) & 0x03) {
                    bus.tick_m_cycle();
                    self.pc = addr;
                }
            }
            0xE9 => self.pc = self.hl(),

            0xCD => {
                let addr = self.fetch_u16(bus);
                bus.tick_m_cycle_oam_bug(self.sp);
                self.push_u16(bus, self.pc);
                self.pc = addr;
            }
            0xC4 | 0xCC | 0xD4 | 0xDC => {
                let addr = self.fetch_u16(bus);
                if self.check_cc((opcode >> 3) & 0x03) {
                    bus.tick_m_cycle_oam_bug(self.sp);
                    self.push_u16(bus, self.pc);
                    self.pc = addr;
                }
            }

            0xC9 => {
                let addr = self.pop_u16(bus);
                bus.tick_m_cycle();
                self.pc = addr;
            }
            0xD9 => {
                let addr = self.pop_u16(bus);
                bus.tick_m_cycle();
                self.pc = addr;
                self.ime = true;
            }
            0xC0 | 0xC8 | 0xD0 | 0xD8 => {
                bus.tick_m_cycle();
                if self.check_cc((opcode >> 3) & 0x03) {
                    let addr = self.pop_u16(bus);
                    bus.tick_m_cycle();
                    self.pc = addr;
                }
            }

            0xC7 | 0xCF | 0xD7 | 0xDF | 0xE7 | 0xEF | 0xF7 | 0xFF => {
                bus.tick_m_cycle_oam_bug(self.sp);
                self.push_u16(bus, self.pc);
                self.pc = (opcode & 0x38) as u16;
            }

            0xCB => {
                let cb = self.fetch_u8(bus);
                self.execute_cb(cb, bus);
            }

            0xD3 | 0xDB | 0xDD | 0xE3 | 0xE4 | 0xEB | 0xEC | 0xED | 0xF4 | 0xFC | 0xFD => {
                eprintln!("Illegal Opcode. Halting.");
                bus.clear_ie();
                self.halted = true;
            }
        }
    }

    fn execute_cb(&mut self, opcode: u8, bus: &mut MemoryBus) {
        let reg = opcode & 0x07;
        let bit = (opcode >> 3) & 0x07;
        let val = self.read_r8(reg, bus);

        match opcode >> 6 {
            0 => {
                let res = match bit {
                    0 => {
                        let c = val & 0x80 != 0;
                        let r = val.rotate_left(1);
                        self.set_flags(r == 0, false, false, c);
                        r
                    }
                    1 => {
                        let c = val & 0x01 != 0;
                        let r = val.rotate_right(1);
                        self.set_flags(r == 0, false, false, c);
                        r
                    }
                    2 => {
                        let old_c = u8::from(self.flag_c());
                        let c = val & 0x80 != 0;
                        let r = (val << 1) | old_c;
                        self.set_flags(r == 0, false, false, c);
                        r
                    }
                    3 => {
                        let old_c = u8::from(self.flag_c()) << 7;
                        let c = val & 0x01 != 0;
                        let r = (val >> 1) | old_c;
                        self.set_flags(r == 0, false, false, c);
                        r
                    }
                    4 => {
                        let c = val & 0x80 != 0;
                        let r = val << 1;
                        self.set_flags(r == 0, false, false, c);
                        r
                    }
                    5 => {
                        let c = val & 0x01 != 0;
                        let r = ((val as i8) >> 1) as u8;
                        self.set_flags(r == 0, false, false, c);
                        r
                    }
                    6 => {
                        let r = val.rotate_left(4);
                        self.set_flags(r == 0, false, false, false);
                        r
                    }
                    7 => {
                        let c = val & 0x01 != 0;
                        let r = val >> 1;
                        self.set_flags(r == 0, false, false, c);
                        r
                    }
                    _ => unreachable!(),
                };
                self.write_r8(reg, res, bus);
            }
            1 => {
                let z = (val & (1 << bit)) == 0;
                self.set_flags(z, false, true, self.flag_c());
            }
            2 => {
                self.write_r8(reg, val & !(1 << bit), bus);
            }
            3 => {
                self.write_r8(reg, val | (1 << bit), bus);
            }
            _ => unreachable!(),
        }
    }

    fn alu_add(&mut self, val: u8, carry: bool) {
        let c_in = u8::from(carry);
        let a = self.a;
        let sum = (a as u16) + (val as u16) + (c_in as u16);
        let res = sum as u8;
        let h = ((a & 0x0F) + (val & 0x0F) + c_in) > 0x0F;
        let c = sum > 0xFF;
        self.a = res;
        self.set_flags(res == 0, false, h, c);
    }

    fn alu_sub(&mut self, val: u8, carry: bool) {
        let c_in = u8::from(carry);
        let a = self.a;
        let diff = (a as i16) - (val as i16) - (c_in as i16);
        let res = diff as u8;
        let h = ((a & 0x0F) as i16 - (val & 0x0F) as i16 - (c_in as i16)) < 0;
        let c = diff < 0;
        self.a = res;
        self.set_flags(res == 0, true, h, c);
    }

    fn alu_and(&mut self, val: u8) {
        self.a &= val;
        self.set_flags(self.a == 0, false, true, false);
    }

    fn alu_xor(&mut self, val: u8) {
        self.a ^= val;
        self.set_flags(self.a == 0, false, false, false);
    }

    fn alu_or(&mut self, val: u8) {
        self.a |= val;
        self.set_flags(self.a == 0, false, false, false);
    }

    fn alu_cp(&mut self, val: u8) {
        let a = self.a;
        let diff = (a as i16) - (val as i16);
        let res = diff as u8;
        let h = ((a & 0x0F) as i16 - (val & 0x0F) as i16) < 0;
        let c = diff < 0;
        self.set_flags(res == 0, true, h, c);
    }

    fn alu_daa(&mut self) {
        let mut a = self.a;
        let mut c = self.flag_c();

        if !self.flag_n() {
            if c || a > 0x99 {
                a = a.wrapping_add(0x60);
                c = true;
            }
            if self.flag_h() || (a & 0x0F) > 0x09 {
                a = a.wrapping_add(0x06);
            }
        } else {
            if c {
                a = a.wrapping_sub(0x60);
            }
            if self.flag_h() {
                a = a.wrapping_sub(0x06);
            }
        }

        self.a = a;
        self.set_flags(a == 0, self.flag_n(), false, c);
    }
}

