// gb timer module!
pub struct TimerTick {
    pub tima_irq: bool,
    pub apu_div_tick: bool,
    pub apu_div_secondary_tick: bool,
    pub serial_clock: bool,
    pub serial_fast_clock: bool,
}

#[derive(Debug, Clone)]
// falling edge detection model!
pub struct Timer {
    div_counter: u16,
    tima: u8,
    tma: u8,
    tac: u8,
    prev_signal: bool,
    prev_apu_bit: bool,
    prev_serial_bit: bool,
    prev_serial_fast_bit: bool,
    overflow_countdown: Option<u8>,
    reloaded_this_cycle: bool,
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}

impl Timer {
    pub fn new() -> Self {
        Self::with_div_counter(0)
    }

    pub fn new_dmg_post_boot() -> Self {
        Self::with_div_counter(0xABCC)
    }

    pub fn new_dmg0_post_boot() -> Self {
        Self::with_div_counter(0x1830)
    }

    pub fn new_sgb_post_boot(div_counter: u16) -> Self {
        Self::with_div_counter(div_counter)
    }

    pub fn new_cgb_post_boot(div_counter: u16) -> Self {
        Self::with_div_counter(div_counter)
    }

    fn with_div_counter(div_counter: u16) -> Self {
        Self {
            div_counter,
            tima: 0,
            tma: 0,
            tac: 0,
            prev_signal: false,
            prev_apu_bit: (div_counter & (1 << 12)) != 0,
            prev_serial_bit: (div_counter.wrapping_add(1) & (1 << 8)) != 0,
            prev_serial_fast_bit: (div_counter.wrapping_add(1) & (1 << 3)) != 0,
            overflow_countdown: None,
            reloaded_this_cycle: false,
        }
    }

    pub fn snapshot(&self, out: &mut Vec<u8>) {
        let mut w = crate::snapshot::Writer::new(out);
        w.u16(self.div_counter);
        w.u8(self.tima);
        w.u8(self.tma);
        w.u8(self.tac);
        w.bool(self.prev_signal);
        w.bool(self.prev_apu_bit);
        w.bool(self.prev_serial_bit);
        w.bool(self.prev_serial_fast_bit);
        match self.overflow_countdown {
            Some(value) => {
                w.bool(true);
                w.u8(value);
            }
            None => w.bool(false),
        }
        w.bool(self.reloaded_this_cycle);
    }

    pub fn restore_snapshot(&mut self, r: &mut crate::snapshot::Reader) -> Option<()> {
        self.div_counter = r.u16()?;
        self.tima = r.u8()?;
        self.tma = r.u8()?;
        self.tac = r.u8()?;
        self.prev_signal = r.bool()?;
        self.prev_apu_bit = r.bool()?;
        self.prev_serial_bit = r.bool()?;
        self.prev_serial_fast_bit = r.bool()?;
        self.overflow_countdown = if r.bool()? { Some(r.u8()?) } else { None };
        self.reloaded_this_cycle = r.bool()?;
        Some(())
    }

    pub fn div_counter(&self) -> u16 {
        self.div_counter
    }

    pub fn set_div_counter(&mut self, div_counter: u16) {
        self.div_counter = div_counter;
        self.prev_signal = self.current_signal();
        self.prev_apu_bit = (div_counter & (1 << 12)) != 0;
        self.prev_serial_bit = (div_counter.wrapping_add(1) & (1 << 8)) != 0;
        self.prev_serial_fast_bit = (div_counter.wrapping_add(1) & (1 << 3)) != 0;
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF04 => (self.div_counter >> 8) as u8,
            0xFF05 => self.tima,
            0xFF06 => self.tma,
            0xFF07 => self.tac | 0xF8,
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) -> bool {
        match addr {
            0xFF04 => return self.reset_div(),
            0xFF05 => {
                if !self.reloaded_this_cycle {
                    self.tima = val;
                    self.overflow_countdown = None;
                }
            }
            0xFF06 => {
                self.tma = val;
                if self.reloaded_this_cycle {
                    self.tima = val;
                }
            }
            0xFF07 => {
                self.tac = val & 0x07;
                self.update_signal();
            }
            _ => {}
        }
        false
    }

    pub fn reset_div(&mut self) -> bool {
        self.div_counter = 0;
        self.update_signal();
        self.update_serial_bit();
        self.update_serial_fast_bit();
        self.update_apu_bit()
    }

    pub fn begin_m_cycle(&mut self) {
        self.reloaded_this_cycle = false;
    }

    #[inline]
    pub fn tick_t_cycles(&mut self, cycles: u8) -> TimerTick {
        self.tick_t_cycles_with_speed(cycles, false)
    }

    #[inline]
    // t cycle ticking!
    pub fn tick_t_cycles_with_speed(&mut self, cycles: u8, double_speed: bool) -> TimerTick {
        let mut tick = TimerTick {
            tima_irq: false,
            apu_div_tick: false,
            apu_div_secondary_tick: false,
            serial_clock: false,
            serial_fast_clock: false,
        };
        for _ in 0..cycles {
            if let Some(rem) = self.overflow_countdown {
                let next = rem - 1;
                if next == 0 {
                    self.overflow_countdown = None;
                    self.tima = self.tma;
                    self.reloaded_this_cycle = true;
                    tick.tima_irq = true;
                } else {
                    self.overflow_countdown = Some(next);
                }
            }
            self.div_counter = self.div_counter.wrapping_add(1);
            self.update_signal();
            {
                let mask = if double_speed { 1 << 13 } else { 1 << 12 };
                let bit = (self.div_counter & mask) != 0;
                if self.prev_apu_bit && !bit {
                    tick.apu_div_tick = true;
                } else if !self.prev_apu_bit && bit {
                    tick.apu_div_secondary_tick = true;
                }
                self.prev_apu_bit = bit;
            }
            if self.update_serial_bit() {
                tick.serial_clock = true;
            }
            if self.update_serial_fast_bit() {
                tick.serial_fast_clock = true;
            }
        }
        tick
    }

    pub fn tick_m_cycle(&mut self) -> TimerTick {
        self.begin_m_cycle();
        self.tick_t_cycles(4)
    }

    fn update_apu_bit(&mut self) -> bool {
        self.update_apu_bit_with_speed(false)
    }

    fn update_apu_bit_with_speed(&mut self, double_speed: bool) -> bool {
        let mask = if double_speed { 1 << 13 } else { 1 << 12 };
        let bit = (self.div_counter & mask) != 0;
        let falling = self.prev_apu_bit && !bit;
        self.prev_apu_bit = bit;
        falling
    }

    fn update_serial_bit(&mut self) -> bool {
        let bit = (self.div_counter.wrapping_add(1) & (1 << 8)) != 0;
        let falling = self.prev_serial_bit && !bit;
        self.prev_serial_bit = bit;
        falling
    }

    fn update_serial_fast_bit(&mut self) -> bool {
        let bit = (self.div_counter.wrapping_add(1) & (1 << 3)) != 0;
        let falling = self.prev_serial_fast_bit && !bit;
        self.prev_serial_fast_bit = bit;
        falling
    }

    fn current_signal(&self) -> bool {
        if self.tac & 0x04 == 0 {
            return false;
        }
        let bit = match self.tac & 0x03 {
            0 => 9,
            1 => 3,
            2 => 5,
            3 => 7,
            _ => unreachable!(),
        };
        (self.div_counter & (1 << bit)) != 0
    }

    fn update_signal(&mut self) {
        let new_signal = self.current_signal();
        if self.prev_signal && !new_signal {
            self.increment_tima();
        }
        self.prev_signal = new_signal;
    }

    fn increment_tima(&mut self) {
        let (next, overflow) = self.tima.overflowing_add(1);
        self.tima = next;
        if overflow {
            self.overflow_countdown = Some(4);
        }
    }
}

