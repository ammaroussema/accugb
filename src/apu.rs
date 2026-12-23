// this is the gb/gbc apu implementation! now technically the apus differ between console variants but those differences are minor so i can just implement them in one file!!
const CPU_CLOCK_HZ: u64 = 4_194_304;
const DEFAULT_SAMPLE_RATE_HZ: u64 = 44_100;
const HIGHPASS_CHARGE_PER_CYCLE: f64 = 0.999958;
const DAC_ATTACK_SPEED: f64 = 5_000.0;
const DAC_DECAY_SPEED: f64 = 5_000.0;
const FIR_TAPS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighPassMode {
    Accurate,
    PreserveWaveform,
    Off,
}

impl Default for HighPassMode {
    fn default() -> Self {
        Self::Accurate
    }
}

const DUTY_TABLE: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 1, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 0],
];

#[derive(Debug, Clone, Copy, Default)]
// envelope clock!!!
struct EnvelopeClock {
    clock: bool,
    should_lock: bool,
    locked: bool,
}

#[derive(Debug, Clone, Default)]
struct PulseChannel {
    has_sweep: bool,
    enabled: bool,
    dac_enabled: bool,
    clock_active: bool,

    duty: u8,
    duty_step: u8,
    duty_output: bool,
    
    
    
    pcm_sample: u8,
    suppressed: bool,
    length_counter: u16,
    length_enabled: bool,

    env_initial: u8,
    env_add: bool,
    env_period: u8,
    volume: u8,
    volume_countdown: u8,
    env_clock: EnvelopeClock,

    frequency: u16,
    sample_countdown: i32,
    delay: i32,
    just_reloaded: bool,
    did_tick: bool,
    pcm_mask_candidate: bool,
}

// square channel!
impl PulseChannel {
    fn snapshot(&self, out: &mut Vec<u8>) {
        let mut w = crate::snapshot::Writer::new(out);
        w.bool(self.has_sweep);
        w.bool(self.enabled);
        w.bool(self.dac_enabled);
        w.bool(self.clock_active);
        w.u8(self.duty);
        w.u8(self.duty_step);
        w.bool(self.duty_output);
        w.u8(self.pcm_sample);
        w.u16(self.length_counter);
        w.bool(self.length_enabled);
        w.u8(self.env_initial);
        w.bool(self.env_add);
        w.u8(self.env_period);
        w.u8(self.volume);
        w.u8(self.volume_countdown);
        w.bool(self.env_clock.clock);
        w.bool(self.env_clock.should_lock);
        w.bool(self.env_clock.locked);
        w.u16(self.frequency);
        w.u32(self.sample_countdown as u32);
        w.u32(self.delay as u32);
        w.bool(self.just_reloaded);
        w.bool(self.did_tick);
        w.bool(self.suppressed);
    }

    fn restore_snapshot(&mut self, r: &mut crate::snapshot::Reader) -> Option<()> {
        self.has_sweep = r.bool()?;
        self.enabled = r.bool()?;
        self.dac_enabled = r.bool()?;
        self.clock_active = r.bool()?;
        self.duty = r.u8()?;
        self.duty_step = r.u8()?;
        self.duty_output = r.bool()?;
        self.pcm_sample = r.u8()?;
        self.length_counter = r.u16()?;
        self.length_enabled = r.bool()?;
        self.env_initial = r.u8()?;
        self.env_add = r.bool()?;
        self.env_period = r.u8()?;
        self.volume = r.u8()?;
        self.volume_countdown = r.u8()?;
        self.env_clock.clock = r.bool()?;
        self.env_clock.should_lock = r.bool()?;
        self.env_clock.locked = r.bool()?;
        self.frequency = r.u16()?;
        self.sample_countdown = r.u32()? as i32;
        self.delay = r.u32()? as i32;
        self.just_reloaded = r.bool()?;
        self.did_tick = r.bool()?;
        self.suppressed = r.bool()?;
        Some(())
    }

    fn new(has_sweep: bool) -> Self {
        Self {
            has_sweep,
            ..Default::default()
        }
    }

    fn reset(&mut self) {
        let has_sweep = self.has_sweep;
        *self = Self::new(has_sweep);
    }

    fn tick_unit(&mut self, cgb_console: bool) {
        if !(self.enabled || (!cgb_console && self.clock_active)) {
            return;
        }
        let mut cycles_left: i32 = 1;
        if self.delay > 0 {
            self.delay -= 1;
        }
        if cycles_left > self.sample_countdown {
            cycles_left -= self.sample_countdown + 1;
            self.sample_countdown = ((self.frequency ^ 0x7FF) as i32) * 2 + 1;
            self.duty_step = (self.duty_step + 1) & 7;
            self.duty_output =
                DUTY_TABLE[self.duty as usize][self.duty_step as usize] != 0;
            self.suppressed = false;
            self.did_tick = true;
            self.just_reloaded = cycles_left == 0;
            self.pcm_mask_candidate = self.pcm_sample == 0;
            if self.enabled {
                self.update_pcm_sample();
            }
        } else {
            self.just_reloaded = false;
            self.pcm_mask_candidate = false;
            if cycles_left > 0 {
                self.sample_countdown -= cycles_left;
            }
        }
    }

    fn clock_length(&mut self) {
        if self.length_enabled && self.length_counter > 0 {
            self.length_counter -= 1;
            if self.length_counter == 0 {
                self.enabled = false;
            }
        }
    }

    fn update_pcm_sample(&mut self) {
        if self.suppressed {
            return;
        }
        self.pcm_sample =
            DUTY_TABLE[self.duty as usize][self.duty_step as usize] * self.volume;
    }

    fn digital_output(&self, cgb_live_duty: bool) -> u8 {
        if cgb_live_duty {
            
            
            return if self.enabled { self.pcm_sample } else { 0 };
        }
        if !self.enabled || self.suppressed {
            return 0;
        }
        if self.duty_output {
            self.volume
        } else {
            0
        }
    }

    fn dac_analog(&self) -> f32 {
        (7.5 - self.digital_output(false) as f32) * (1.0 / 7.5)
    }
}

#[derive(Debug, Clone)]
// wave channel!!
struct WaveChannel {
    enabled: bool,
    dac_enabled: bool,
    length_counter: u16,
    length_enabled: bool,
    output_level: u8,
    frequency: u16,
    freq_timer: u16,
    sample_idx: u8,
    ticks_since_read: u8,
    sample_byte: u8,
    wave_ram: [u8; 16],
}

impl Default for WaveChannel {
    fn default() -> Self {
        Self {
            enabled: false,
            dac_enabled: false,
            length_counter: 0,
            length_enabled: false,
            output_level: 0,
            frequency: 0,
            freq_timer: 0,
            sample_idx: 0,
            ticks_since_read: 0xFF,
            sample_byte: 0,
            wave_ram: [0; 16],
        }
    }
}

impl WaveChannel {
    fn snapshot(&self, out: &mut Vec<u8>) {
        let mut w = crate::snapshot::Writer::new(out);
        w.bool(self.enabled);
        w.bool(self.dac_enabled);
        w.u16(self.length_counter);
        w.bool(self.length_enabled);
        w.u8(self.output_level);
        w.u16(self.frequency);
        w.u16(self.freq_timer);
        w.u8(self.sample_idx);
        w.u8(self.ticks_since_read);
        w.u8(self.sample_byte);
        w.bytes(&self.wave_ram);
    }

    fn restore_snapshot(&mut self, r: &mut crate::snapshot::Reader) -> Option<()> {
        self.enabled = r.bool()?;
        self.dac_enabled = r.bool()?;
        self.length_counter = r.u16()?;
        self.length_enabled = r.bool()?;
        self.output_level = r.u8()?;
        self.frequency = r.u16()?;
        self.freq_timer = r.u16()?;
        self.sample_idx = r.u8()?;
        self.ticks_since_read = r.u8()?;
        self.sample_byte = r.u8()?;
        self.wave_ram.copy_from_slice(r.bytes(16)?);
        Some(())
    }

    fn reset_regs(&mut self) {
        let wave_ram = self.wave_ram;
        *self = Self::default();
        self.wave_ram = wave_ram;
    }

    fn tick_t_cycle(&mut self) {
        if !self.enabled {
            self.ticks_since_read = 0xFF;
            return;
        }
        if self.freq_timer > 0 {
            self.freq_timer -= 1;
        }
        if self.freq_timer == 0 {
            self.freq_timer = (2048 - self.frequency) * 2;
            self.sample_idx = (self.sample_idx + 1) & 31;
            self.sample_byte = self.wave_ram[(self.sample_idx >> 1) as usize];
            self.ticks_since_read = 0;
        } else {
            self.ticks_since_read = self.ticks_since_read.saturating_add(1);
        }
    }

    fn clock_length(&mut self) {
        if self.length_enabled && self.length_counter > 0 {
            self.length_counter -= 1;
            if self.length_counter == 0 {
                self.enabled = false;
            }
        }
    }

    fn trigger(&mut self, frame_step: u8, monochrome: bool) {
        if self.enabled && self.freq_timer <= 2 {
            if monochrome {
                let byte_idx = (((self.sample_idx + 1) >> 1) as usize) & 0x0F;
                if byte_idx < 4 {
                    self.wave_ram[0] = self.wave_ram[byte_idx];
                } else {
                    let block = byte_idx & !3;
                    self.wave_ram.copy_within(block..block + 4, 0);
                }
            }
            self.sample_byte = self.wave_ram[0];
        }
        self.enabled = self.dac_enabled;
        let _ = frame_step;
        self.freq_timer = (2048 - self.frequency) * 2 + 6;
        self.sample_idx = 0;
        self.ticks_since_read = 0xFF;
    }

    fn digital_output(&self) -> u8 {
        if !self.enabled {
            return 0;
        }
        let nibble = if self.sample_idx & 1 == 0 {
            self.sample_byte >> 4
        } else {
            self.sample_byte & 0x0F
        };
        match self.output_level {
            0 => 0,
            1 => nibble,
            2 => nibble >> 1,
            3 => nibble >> 2,
            _ => unreachable!(),
        }
    }

    fn dac_analog(&self) -> f32 {
        (7.5 - self.digital_output() as f32) * (1.0 / 7.5)
    }
}

#[derive(Debug, Clone)]
// noise channel!
struct NoiseChannel {
    enabled: bool,
    dac_enabled: bool,
    length_counter: u16,
    length_enabled: bool,

    env_initial: u8,
    env_add: bool,
    env_period: u8,
    volume: u8,
    volume_countdown: u8,
    env_clock: EnvelopeClock,

    clock_shift: u8,
    width_mode: bool,
    divisor_code: u8,
    lfsr: u16,
    current_lfsr_sample: bool,
    feedback_latch: bool,
    counter: u16,
    counter_countdown: i32,
    countdown_reloaded: bool,
    did_step_counter: bool,
    dmg_delayed_start: i32,
    pcm_mask_candidate: bool,
}

impl Default for NoiseChannel {
    fn default() -> Self {
        Self {
            enabled: false,
            dac_enabled: false,
            length_counter: 0,
            length_enabled: false,
            env_initial: 0,
            env_add: false,
            env_period: 0,
            volume: 0,
            volume_countdown: 0,
            env_clock: EnvelopeClock::default(),
            clock_shift: 0,
            width_mode: false,
            divisor_code: 0,
            lfsr: 0,
            current_lfsr_sample: false,
            feedback_latch: false,
            counter: 0,
            counter_countdown: 0,
            countdown_reloaded: false,
            did_step_counter: false,
            dmg_delayed_start: 0,
            pcm_mask_candidate: false,
        }
    }
}

impl NoiseChannel {
    fn snapshot(&self, out: &mut Vec<u8>) {
        let mut w = crate::snapshot::Writer::new(out);
        w.bool(self.enabled);
        w.bool(self.dac_enabled);
        w.u16(self.length_counter);
        w.bool(self.length_enabled);
        w.u8(self.env_initial);
        w.bool(self.env_add);
        w.u8(self.env_period);
        w.u8(self.volume);
        w.u8(self.volume_countdown);
        w.bool(self.env_clock.clock);
        w.bool(self.env_clock.should_lock);
        w.bool(self.env_clock.locked);
        w.u8(self.clock_shift);
        w.bool(self.width_mode);
        w.u8(self.divisor_code);
        w.u16(self.lfsr);
        w.bool(self.current_lfsr_sample);
        w.bool(self.feedback_latch);
        w.u16(self.counter);
        w.u32(self.counter_countdown as u32);
        w.bool(self.countdown_reloaded);
        w.bool(self.did_step_counter);
        w.u32(self.dmg_delayed_start as u32);
    }

    fn restore_snapshot(&mut self, r: &mut crate::snapshot::Reader) -> Option<()> {
        self.enabled = r.bool()?;
        self.dac_enabled = r.bool()?;
        self.length_counter = r.u16()?;
        self.length_enabled = r.bool()?;
        self.env_initial = r.u8()?;
        self.env_add = r.bool()?;
        self.env_period = r.u8()?;
        self.volume = r.u8()?;
        self.volume_countdown = r.u8()?;
        self.env_clock.clock = r.bool()?;
        self.env_clock.should_lock = r.bool()?;
        self.env_clock.locked = r.bool()?;
        self.clock_shift = r.u8()?;
        self.width_mode = r.bool()?;
        self.divisor_code = r.u8()?;
        self.lfsr = r.u16()?;
        self.current_lfsr_sample = r.bool()?;
        self.feedback_latch = r.bool()?;
        self.counter = r.u16()?;
        self.counter_countdown = r.u32()? as i32;
        self.countdown_reloaded = r.bool()?;
        self.did_step_counter = r.bool()?;
        self.dmg_delayed_start = r.u32()? as i32;
        Some(())
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    fn lfsr_feedback(&self) -> bool {
        ((self.lfsr ^ (self.lfsr >> 1) ^ 1) & 1) != 0
    }

    fn shift_lfsr(&mut self, new_high_bit: bool) {
        let high_bit_mask: u16 = if self.width_mode { 0x4040 } else { 0x4000 };
        self.lfsr >>= 1;
        if new_high_bit {
            self.lfsr |= high_bit_mask;
        } else {
            self.lfsr &= !high_bit_mask;
        }
        self.current_lfsr_sample = (self.lfsr & 1) != 0;
    }

    fn step_lfsr(&mut self) {
        let fb = self.lfsr_feedback();
        self.shift_lfsr(fb);
    }

    fn clock_lfsr(&mut self, cgb_console: bool) {
        let fb = if !cgb_console {
            self.feedback_latch
        } else {
            self.lfsr_feedback()
        };
        self.shift_lfsr(fb);
    }

    fn clock_length(&mut self) {
        if self.length_enabled && self.length_counter > 0 {
            self.length_counter -= 1;
            if self.length_counter == 0 {
                self.enabled = false;
            }
        }
    }

    fn digital_output(&self) -> u8 {
        if self.enabled && self.current_lfsr_sample {
            self.volume
        } else {
            0
        }
    }

    fn dac_analog(&self) -> f32 {
        (7.5 - self.digital_output() as f32) * (1.0 / 7.5)
    }
}

#[derive(Debug, Clone)]
// apu registers and power on state!
pub struct Apu {
    power: bool,
    cgb_console: bool,
    agb_console: bool,
    frame_step: u8,
    nr10: u8,
    nr11: u8,
    nr12: u8,
    nr14: u8,
    nr21: u8,
    nr22: u8,
    nr24: u8,
    nr30: u8,
    nr32: u8,
    nr34: u8,
    nr42: u8,
    nr43: u8,
    nr44: u8,
    nr50: u8,
    nr51: u8,

    ch1: PulseChannel,
    ch2: PulseChannel,
    ch3: WaveChannel,
    ch4: NoiseChannel,

    sample_accum: u64,
    sample_rate_hz: u64,
    clock_hz: u64,
    mix_accum_left: f32,
    mix_accum_right: f32,
    mix_count: u32,
    capacitor_left: f64,
    capacitor_right: f64,
    hp_dc_left: f64,
    hp_dc_right: f64,
    highpass_mode: HighPassMode,
    interference_volume: f32,
    interference_rng: u32,
    interference_halted: bool,
    interference_lcd_enabled: bool,
    interference_mode: u8,
    interference_rp_bit: bool,
    fir_taps: [f64; FIR_TAPS],
    fir_history: [(f32, f32); FIR_TAPS],
    fir_pos: usize,
    fir_filled: u32,
    fir_phase: u8,
    dac_fade: [f64; 4],
    dac_last_analog: [f32; 4],
    dac_analog: [f32; 4],
    samples: Vec<f32>,
    cgb0: bool,
    cgb_revision: u8,
    double_speed: bool,
    lf_counter: u8,
    lf_div_bit: bool,
    div_divider: u8,
    skip_div_event: u8,
    unit_counter: u32,
    unit_phase: u8,
    pending_envelope_tick: bool,
    pending_div_event: bool,
    pending_secondary_event: bool,
    during_div_write: bool,
    div_apu_bit: bool,
    sweep_countdown: u8,
    sweep_calculate_countdown: i32,
    sweep_calculate_countdown_reload_timer: i32,
    sweep_instant_calculation_done: bool,
    unshifted_sweep: bool,
    shadow_sweep_sample_length: u16,
    sweep_length_addend: u16,
    channel1_completed_addend: u16,
    channel1_restart_hold: i32,
    noise_counter_active: bool,
    noise_background_counter_active: bool,
    noise_started_with_dac_disabled: bool,
    pending_noise_trigger: Option<u8>,
    sweep_batch_units: i32,
    pending_square_units: u8,
    pcm_mask: [u8; 2],
    units_this_m: u8,
}

fn fir_taps() -> [f64; FIR_TAPS] {
    let mut taps = [0.0f64; FIR_TAPS];
    let cutoff = 0.09;
    let mut sum = 0.0;
    for (i, tap) in taps.iter_mut().enumerate() {
        let n = i as f64 - (FIR_TAPS as f64 - 1.0) / 2.0;
        let sinc = (2.0 * std::f64::consts::PI * cutoff * n).sin()
            / (std::f64::consts::PI * n);
        let window = 0.42
            - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (FIR_TAPS - 1) as f64).cos()
            + 0.08 * (4.0 * std::f64::consts::PI * i as f64 / (FIR_TAPS - 1) as f64).cos();
        *tap = sinc * window;
        sum += *tap;
    }
    for tap in taps.iter_mut() {
        *tap /= sum;
    }
    taps
}

impl Default for Apu {
    fn default() -> Self {
        Self::new()
    }
}

impl Apu {
    pub fn new() -> Self {
        Self {
            power: true,
            cgb_console: false,
            agb_console: false,
            frame_step: 0,
            nr10: 0,
            nr11: 0x80,
            nr12: 0xF3,
            nr14: 0,
            nr21: 0,
            nr22: 0,
            nr24: 0,
            nr30: 0,
            nr32: 0,
            nr34: 0,
            nr42: 0,
            nr43: 0,
            nr44: 0,
            nr50: 0x77,
            nr51: 0xF3,
            ch1: PulseChannel::new(true),
            ch2: PulseChannel::new(false),
            ch3: WaveChannel::default(),
            ch4: NoiseChannel::default(),
            sample_accum: 0,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            clock_hz: CPU_CLOCK_HZ,
            mix_accum_left: 0.0,
            mix_accum_right: 0.0,
            mix_count: 0,
            capacitor_left: 0.0,
            capacitor_right: 0.0,
            hp_dc_left: 0.0,
            hp_dc_right: 0.0,
            highpass_mode: HighPassMode::Accurate,
            interference_volume: 0.0,
            interference_rng: 0x2545_F491,
            interference_halted: false,
            interference_lcd_enabled: false,
            interference_mode: 0,
            interference_rp_bit: false,
            fir_taps: fir_taps(),
            fir_history: [(0.0, 0.0); FIR_TAPS],
            fir_pos: 0,
            fir_filled: 0,
            fir_phase: 0,
            dac_fade: [0.0; 4],
            dac_last_analog: [0.0; 4],
            dac_analog: [0.0; 4],
            samples: Vec::with_capacity(2048),
            cgb0: false,
            cgb_revision: 5,
            double_speed: false,
            lf_counter: 0,
            lf_div_bit: false,
            div_divider: 0,
            skip_div_event: 0,
            unit_counter: 0,
            unit_phase: 0,
            pending_envelope_tick: false,
            pending_div_event: false,
            pending_secondary_event: false,
            during_div_write: false,
            div_apu_bit: false,
            sweep_countdown: 0,
            sweep_calculate_countdown: 0,
            sweep_calculate_countdown_reload_timer: 0,
            sweep_instant_calculation_done: false,
            unshifted_sweep: false,
            shadow_sweep_sample_length: 0,
            sweep_length_addend: 0,
            channel1_completed_addend: 0,
            channel1_restart_hold: 0,
            noise_counter_active: false,
            noise_background_counter_active: false,
            noise_started_with_dac_disabled: false,
            pending_noise_trigger: None,
            sweep_batch_units: 0,
            pending_square_units: 0,
            pcm_mask: [0xFF, 0xFF],
            units_this_m: 0,
        }
    }

    pub fn snapshot(&self, out: &mut Vec<u8>) {
        let mut w = crate::snapshot::Writer::new(out);
        w.bool(self.power);
        w.bool(self.cgb_console);
        w.bool(self.agb_console);
        w.u8(self.frame_step);
        w.u8(self.nr10);
        w.u8(self.nr11);
        w.u8(self.nr12);
        w.u8(self.nr14);
        w.u8(self.nr21);
        w.u8(self.nr22);
        w.u8(self.nr24);
        w.u8(self.nr30);
        w.u8(self.nr32);
        w.u8(self.nr34);
        w.u8(self.nr42);
        w.u8(self.nr43);
        w.u8(self.nr44);
        w.u8(self.nr50);
        w.u8(self.nr51);
        self.ch1.snapshot(w.out);
        self.ch2.snapshot(w.out);
        self.ch3.snapshot(w.out);
        self.ch4.snapshot(w.out);
        w.u64(self.sample_accum);
        w.u64(self.sample_rate_hz);
        w.u64(self.clock_hz);
        w.f32(self.mix_accum_left);
        w.f32(self.mix_accum_right);
        w.u32(self.mix_count);
        w.f64(self.capacitor_left);
        w.f64(self.capacitor_right);
        w.f64(self.hp_dc_left);
        w.f64(self.hp_dc_right);
        w.u8(match self.highpass_mode {
            HighPassMode::Accurate => 0,
            HighPassMode::PreserveWaveform => 1,
            HighPassMode::Off => 2,
        });
        w.f32(self.interference_volume);
        w.u32(self.interference_rng);
        for &(left, right) in &self.fir_history {
            w.f32(left);
            w.f32(right);
        }
        w.u32(self.fir_pos as u32);
        w.u32(self.fir_filled);
        w.u8(self.fir_phase);
        for value in &self.dac_fade {
            w.f64(*value);
        }
        for value in &self.dac_last_analog {
            w.f32(*value);
        }
        for value in &self.dac_analog {
            w.f32(*value);
        }
        w.bool(self.cgb0);
        w.u8(self.cgb_revision);
        w.bool(self.double_speed);
        w.u8(self.lf_counter);
        w.bool(self.lf_div_bit);
        w.u8(self.div_divider);
        w.u8(self.skip_div_event);
        w.u32(self.unit_counter);
        w.u8(self.unit_phase);
        w.bool(self.pending_envelope_tick);
        w.bool(self.pending_div_event);
        w.bool(self.pending_secondary_event);
        w.bool(self.div_apu_bit);
        w.u8(self.sweep_countdown);
        w.u32(self.sweep_calculate_countdown as u32);
        w.u32(self.sweep_calculate_countdown_reload_timer as u32);
        w.bool(self.sweep_instant_calculation_done);
        w.bool(self.unshifted_sweep);
        w.u16(self.shadow_sweep_sample_length);
        w.u16(self.sweep_length_addend);
        w.u16(self.channel1_completed_addend);
        w.u32(self.channel1_restart_hold as u32);
        w.bool(self.noise_counter_active);
        w.bool(self.noise_background_counter_active);
        w.bool(self.noise_started_with_dac_disabled);
        match self.pending_noise_trigger {
            Some(v) => {
                w.bool(true);
                w.u8(v);
            }
            None => w.bool(false),
        }
        w.u32(self.sweep_batch_units as u32);
        w.u8(self.pcm_mask[0]);
        w.u8(self.pcm_mask[1]);
    }

    pub fn restore_snapshot(&mut self, r: &mut crate::snapshot::Reader) -> Option<()> {
        self.power = r.bool()?;
        self.cgb_console = r.bool()?;
        self.agb_console = r.bool()?;
        self.frame_step = r.u8()?;
        self.nr10 = r.u8()?;
        self.nr11 = r.u8()?;
        self.nr12 = r.u8()?;
        self.nr14 = r.u8()?;
        self.nr21 = r.u8()?;
        self.nr22 = r.u8()?;
        self.nr24 = r.u8()?;
        self.nr30 = r.u8()?;
        self.nr32 = r.u8()?;
        self.nr34 = r.u8()?;
        self.nr42 = r.u8()?;
        self.nr43 = r.u8()?;
        self.nr44 = r.u8()?;
        self.nr50 = r.u8()?;
        self.nr51 = r.u8()?;
        self.ch1.restore_snapshot(r)?;
        self.ch2.restore_snapshot(r)?;
        self.ch3.restore_snapshot(r)?;
        self.ch4.restore_snapshot(r)?;
        self.sample_accum = r.u64()?;
        self.sample_rate_hz = r.u64()?;
        self.clock_hz = r.u64()?;
        if self.clock_hz == 0 {
            self.clock_hz = CPU_CLOCK_HZ;
        }
        self.mix_accum_left = r.f32()?;
        self.mix_accum_right = r.f32()?;
        self.mix_count = r.u32()?;
        self.capacitor_left = r.f64()?;
        self.capacitor_right = r.f64()?;
        self.hp_dc_left = r.f64()?;
        self.hp_dc_right = r.f64()?;
        self.highpass_mode = match r.u8()? {
            1 => HighPassMode::PreserveWaveform,
            2 => HighPassMode::Off,
            _ => HighPassMode::Accurate,
        };
        self.interference_volume = r.f32()?.clamp(0.0, 1.0);
        self.interference_rng = r.u32()?;
        if self.interference_rng == 0 {
            self.interference_rng = 0x2545_F491;
        }
        for entry in &mut self.fir_history {
            entry.0 = r.f32()?;
            entry.1 = r.f32()?;
        }
        self.fir_pos = r.u32()? as usize;
        self.fir_filled = r.u32()?;
        self.fir_phase = r.u8()?;
        for value in &mut self.dac_fade {
            *value = r.f64()?;
        }
        for value in &mut self.dac_last_analog {
            *value = r.f32()?;
        }
        for value in &mut self.dac_analog {
            *value = r.f32()?;
        }
        self.cgb0 = r.bool()?;
        self.cgb_revision = r.u8()?;
        self.double_speed = r.bool()?;
        self.lf_counter = r.u8()?;
        self.lf_div_bit = r.bool()?;
        self.div_divider = r.u8()?;
        self.skip_div_event = r.u8()?;
        self.unit_counter = r.u32()?;
        self.unit_phase = r.u8()?;
        self.pending_envelope_tick = r.bool()?;
        self.pending_div_event = r.bool()?;
        self.pending_secondary_event = r.bool()?;
        self.div_apu_bit = r.bool()?;
        self.sweep_countdown = r.u8()?;
        self.sweep_calculate_countdown = r.u32()? as i32;
        self.sweep_calculate_countdown_reload_timer = r.u32()? as i32;
        self.sweep_instant_calculation_done = r.bool()?;
        self.unshifted_sweep = r.bool()?;
        self.shadow_sweep_sample_length = r.u16()?;
        self.sweep_length_addend = r.u16()?;
        self.channel1_completed_addend = r.u16()?;
        self.channel1_restart_hold = r.u32()? as i32;
        self.noise_counter_active = r.bool()?;
        self.noise_background_counter_active = r.bool()?;
        self.noise_started_with_dac_disabled = r.bool()?;
        self.pending_noise_trigger = if r.bool()? { Some(r.u8()?) } else { None };
        self.sweep_batch_units = r.u32()? as i32;
        self.pcm_mask[0] = r.u8()?;
        self.pcm_mask[1] = r.u8()?;
        self.during_div_write = false;
        self.samples.clear();
        Some(())
    }

    pub fn set_cgb_console(&mut self, cgb_console: bool) {
        self.cgb_console = cgb_console;
    }

    pub fn set_agb_console(&mut self, agb_console: bool) {
        self.agb_console = agb_console;
    }

    fn lf_div(&self) -> u8 {
        self.lf_div_bit as u8
    }

    fn model_le_c(&self) -> bool {
        !self.cgb_console || self.cgb_revision <= 3
    }

    fn model_is_de(&self) -> bool {
        self.cgb_console && self.cgb_revision >= 4
    }

    fn model_lt_d(&self) -> bool {
        !self.cgb_console || self.cgb_revision <= 3
    }

    pub fn set_cgb_revision(&mut self, revision: u8) {
        self.cgb_revision = revision;
        self.cgb0 = revision <= 3;
    }

    pub fn note_div_apu_bit(&mut self, div_counter: u16, double_speed: bool) {
        let mask = if double_speed { 1 << 13 } else { 1 << 12 };
        self.div_apu_bit = (div_counter & mask) != 0;
    }

    fn init_apu_state(&mut self) {
        self.lf_div_bit = true;
        self.div_divider = 0;
        self.skip_div_event = 0;
        self.unit_counter = 0;
        self.unit_phase = 0;
        self.pending_envelope_tick = false;
        self.sweep_countdown = 0;
        self.sweep_calculate_countdown = 0;
        self.sweep_calculate_countdown_reload_timer = 0;
        self.sweep_instant_calculation_done = false;
        self.unshifted_sweep = false;
        self.shadow_sweep_sample_length = 0;
        self.sweep_length_addend = 0;
        self.channel1_completed_addend = 0;
        self.channel1_restart_hold = 0;
        self.noise_counter_active = false;
        self.noise_background_counter_active = false;
        self.noise_started_with_dac_disabled = false;
        self.pending_noise_trigger = None;
        self.pcm_mask = [0xFF, 0xFF];
        self.ch1.sample_countdown = -1;
        self.ch2.sample_countdown = -1;
        if self.div_apu_bit {
            self.skip_div_event = 1;
            self.div_divider = 1;
        }
    }

    fn reset_apu_globals(&mut self) {
        self.lf_div_bit = false;
        self.div_divider = 0;
        self.skip_div_event = 0;
        self.unit_counter = 0;
        self.unit_phase = 0;
        self.pending_envelope_tick = false;
        self.sweep_countdown = 0;
        self.sweep_calculate_countdown = 0;
        self.sweep_calculate_countdown_reload_timer = 0;
        self.sweep_instant_calculation_done = false;
        self.unshifted_sweep = false;
        self.shadow_sweep_sample_length = 0;
        self.sweep_length_addend = 0;
        self.channel1_completed_addend = 0;
        self.channel1_restart_hold = 0;
        self.noise_counter_active = false;
        self.noise_background_counter_active = false;
        self.noise_started_with_dac_disabled = false;
        self.pending_noise_trigger = None;
        self.pcm_mask = [0xFF, 0xFF];
    }

    fn set_envelope_clock(clock: &mut EnvelopeClock, value: bool, direction: bool, volume: u8) {
        if clock.clock == value {
            return;
        }
        if value {
            clock.clock = true;
            clock.should_lock = (volume == 0xF && direction) || (volume == 0x0 && !direction);
        } else {
            clock.clock = false;
            clock.locked |= clock.should_lock;
        }
    }

    fn nrx2_glitch(
        volume: &mut u8,
        value: u8,
        old_value: u8,
        countdown: &mut u8,
        lock: &mut EnvelopeClock,
        model_le_c: bool,
    ) {
        fn one(
            volume: &mut u8,
            value: u8,
            old_value: u8,
            countdown: &mut u8,
            lock: &mut EnvelopeClock,
        ) {
            if lock.clock {
                *countdown = value & 7;
            }
            let mut should_tick = (value & 7) != 0 && (old_value & 7) == 0 && !lock.locked;
            let should_invert = ((value & 8) != 0) ^ ((old_value & 8) != 0);
            if (value & 0xF) == 8 && (old_value & 0xF) == 8 && !lock.locked {
                should_tick = true;
            }
            if should_invert {
                if (value & 8) != 0 {
                    if (old_value & 7) == 0 && !lock.locked {
                        *volume ^= 0xF;
                    } else {
                        *volume = (0xE_i32 - *volume as i32) as u8 & 0xF;
                    }
                    should_tick = false;
                } else {
                    *volume = (0x10_i32 - *volume as i32) as u8 & 0xF;
                }
            }
            if should_tick {
                if (value & 8) != 0 {
                    *volume = volume.wrapping_add(1);
                } else {
                    *volume = volume.wrapping_sub(1);
                }
                *volume &= 0xF;
            } else if (value & 7) == 0 && lock.clock {
                Apu::set_envelope_clock(lock, false, false, 0);
            }
        }
        if model_le_c {
            one(volume, 0xFF, old_value, countdown, lock);
            one(volume, value, 0xFF, countdown, lock);
        } else {
            one(volume, value, old_value, countdown, lock);
        }
    }

    fn tick_square_envelope(&mut self, index: usize) {
        let (nrx2, ch) = if index == 0 {
            (self.nr12, &mut self.ch1)
        } else {
            (self.nr22, &mut self.ch2)
        };
        Self::set_envelope_clock(&mut ch.env_clock, false, false, 0);
        if ch.env_clock.locked {
            return;
        }
        if (nrx2 & 7) == 0 {
            return;
        }
        Self::set_envelope_clock(&mut ch.env_clock, false, false, 0);
        if (nrx2 & 8) != 0 {
            ch.volume = ch.volume.wrapping_add(1);
        } else {
            ch.volume = ch.volume.wrapping_sub(1);
        }
        if ch.enabled {
            ch.update_pcm_sample();
        }
    }

    fn tick_noise_envelope(&mut self) {
        Self::set_envelope_clock(&mut self.ch4.env_clock, false, false, 0);
        if self.ch4.env_clock.locked {
            return;
        }
        if (self.nr42 & 7) == 0 {
            return;
        }
        if (self.nr42 & 8) != 0 {
            self.ch4.volume = self.ch4.volume.wrapping_add(1);
        } else {
            self.ch4.volume = self.ch4.volume.wrapping_sub(1);
        }
    }

    fn sweep_calculation_done(&mut self) {
        if self.channel1_restart_hold == 0 {
            self.shadow_sweep_sample_length = self.ch1.frequency;
        }
        if (self.nr10 & 8) != 0 {
            self.sweep_length_addend ^= 0x7FF;
        }
        if (self.shadow_sweep_sample_length as u32 + self.sweep_length_addend as u32) > 0x7FF
            && (self.nr10 & 8) == 0
        {
            self.ch1.enabled = false;
        }
        self.channel1_completed_addend = self.sweep_length_addend;
    }

    fn trigger_sweep_calculation(&mut self) {
        if (self.nr10 & 0x70) != 0 && self.sweep_countdown == 7 {
            if (self.nr10 & 7) != 0 {
                self.ch1.frequency = (self.sweep_length_addend
                    + self.shadow_sweep_sample_length
                    + ((self.nr10 & 8) != 0) as u16)
                    & 0x7FF;
            }
            if self.channel1_restart_hold == 0 {
                self.sweep_length_addend =
                    self.ch1.frequency >> (self.nr10 & 7);
            }
            self.sweep_calculate_countdown = (self.nr10 & 7) as i32;
            self.sweep_calculate_countdown_reload_timer = 1 + self.lf_div() as i32;
            if !self.double_speed && self.during_div_write {
                self.sweep_calculate_countdown_reload_timer = 1;
            }
            self.unshifted_sweep = (self.nr10 & 7) == 0;
            self.sweep_countdown = ((self.nr10 >> 4) & 7) ^ 7;
            if self.sweep_calculate_countdown == 0 {
                self.sweep_instant_calculation_done = true;
            }
        }
    }

    fn nr10_write_glitch(&mut self, value: u8) {
        if self.model_le_c() {
            if self.sweep_calculate_countdown_reload_timer == 1 && self.lf_div() == 0 {
                if self.double_speed {
                    const CORRUPTION: [i32; 8] = [7, 7, 5, 7, 3, 3, 5, 7];
                    let idx = (self.sweep_calculate_countdown & 7) as usize;
                    self.sweep_calculate_countdown = CORRUPTION[idx];
                }
            } else if self.sweep_calculate_countdown_reload_timer > 1 {
                if self.double_speed {
                    self.sweep_calculate_countdown = (value & 7) as i32;
                }
            } else if self.sweep_calculate_countdown != 0 {
                let mut should_zombie = false;
                if (self.nr10 & 7) == 0 {
                    should_zombie = (self.lf_div() != 0) ^ self.double_speed;
                } else if self.double_speed && self.sweep_calculate_countdown == 1 {
                    should_zombie = true;
                }
                if should_zombie {
                    self.sweep_calculate_countdown -= 1;
                    if self.sweep_calculate_countdown <= 1 {
                        self.sweep_calculate_countdown = 0;
                        self.sweep_calculation_done();
                    }
                }
            }
        } else {
            if self.sweep_calculate_countdown_reload_timer == 2 {
                self.sweep_calculate_countdown = (value & 7) as i32;
                if self.sweep_calculate_countdown == 0 {
                    self.sweep_calculate_countdown_reload_timer = 0;
                }
            }
            if (value & 7) != 0
                && (self.nr10 & 7) == 0
                && self.lf_div() == 0
                && self.sweep_calculate_countdown > 1
            {
                self.sweep_calculate_countdown -= 1;
                if self.sweep_calculate_countdown == 0 {
                    self.sweep_calculation_done();
                }
            }
        }
    }

    fn prepare_noise_start(&mut self) {
        let alignment = self.unit_counter;
        if !self.cgb_console {
            self.ch4.feedback_latch = false;
        }
        self.noise_counter_active = (self.nr42 & 0xF8) != 0;
        let was_started_with_dac_disabled = self.noise_started_with_dac_disabled;
        self.noise_started_with_dac_disabled = !self.noise_counter_active;
        let mut divisor: i32 = (self.nr43 & 0x07) as i32;
        let was_background_counting = self.noise_background_counter_active;
        self.noise_background_counter_active = true;
        let mut instant_step = false;
        let mut div_1_glitch = false;

        if divisor > 1 && self.ch4.counter_countdown == 1 {
            self.ch4.counter = (self.ch4.counter + 1) & 0x3FFF;
        } else if divisor > 1
            && self.ch4.counter_countdown == 2
            && self.ch4.enabled
            && self.model_le_c()
            && self.double_speed
        {
            self.ch4.counter = (self.ch4.counter + 1) & 0x3FFF;
        } else if self.ch4.counter_countdown == 2 && (alignment & 3) == 0 && self.ch4.enabled {
            if divisor == 0 {
                divisor = 8;
            } else if divisor == 1 {
                if !self.ch4.did_step_counter {
                    div_1_glitch = true;
                }
                let mask: u16 = 1u16 << (self.nr43 >> 4);
                let old_bit = (self.ch4.counter & mask) != 0;
                self.ch4.counter = (self.ch4.counter + 1) & 0x3FFF;
                let new_bit = (self.ch4.counter & mask) != 0;
                if new_bit && !old_bit {
                    instant_step = true;
                }
            }
        }
        self.ch4.counter_countdown = if divisor == 0 { 6 } else { divisor * 4 + 6 };
        if (alignment & 1) != 0 {
            if divisor == 0 {
                if self.model_le_c() {
                    self.ch4.counter_countdown += 1;
                } else if was_background_counting {
                    self.ch4.counter_countdown -= 1;
                } else {
                    self.ch4.counter_countdown += 1;
                }
            } else if (alignment & 2) != 0 {
                if divisor == 1 && !self.ch4.enabled {
                    self.ch4.counter_countdown += 1;
                } else {
                    self.ch4.counter_countdown -= 3;
                }
            } else {
                self.ch4.counter_countdown -= 1;
                if divisor == 1 && self.ch4.enabled {
                    self.ch4.counter_countdown -= 4;
                }
            }
        } else if divisor != 0 {
            if (alignment & 2) != 0 {
                if self.double_speed && self.model_le_c() && divisor == 1 {
                    self.ch4.counter_countdown += 2;
                } else {
                    self.ch4.counter_countdown -= 2;
                }
            } else if divisor > 1 && (!self.double_speed || !self.model_le_c()) {
                self.ch4.counter_countdown -= 4;
            } else if divisor == 1 && self.ch4.enabled && (self.nr43 & 0xF0) == 0 {
                self.ch4.counter_countdown -= 4;
            }
        } else if self.double_speed && self.model_le_c() {
            self.ch4.counter_countdown += 2;
        }

        if divisor > 1 {
            if !self.noise_counter_active && (alignment & 3) == 0 {
                self.ch4.counter_countdown += 4;
            }
        } else if was_background_counting && !self.ch4.enabled && (alignment & 3) == 0 {
            if divisor == 0 {
                if was_started_with_dac_disabled {
                    self.ch4.counter_countdown += 28;
                }
            } else {
                self.ch4.counter_countdown -= 4;
            }
        }
        if divisor == 0
            && self.model_le_c()
            && was_background_counting
            && !self.ch4.enabled
            && self.double_speed
        {
            self.ch4.counter_countdown -= 1;
        }
        if div_1_glitch {
            self.ch4.counter_countdown -= 4;
        }
        if divisor == 0 && self.ch4.enabled && (alignment & 3) == 3 {
            self.ch4.lfsr = 0x0055;
        } else {
            self.ch4.lfsr = 0;
        }
        if instant_step {
            self.ch4.step_lfsr();
        }
    }

    fn start_noise_trigger(&mut self) {
        self.ch4.lfsr = 0;
        self.prepare_noise_start();
        self.ch4.volume = self.nr42 >> 4;
        self.ch4.current_lfsr_sample = false;
        self.ch4.volume_countdown = self.nr42 & 7;
        self.ch4.did_step_counter = (self.unit_counter & 3) == 2;
        if (self.nr42 & 0xF8) != 0 {
            self.ch4.enabled = true;
        }
        if self.ch4.length_counter == 0 {
            self.ch4.length_counter = 64;
            self.ch4.length_enabled = false;
        }
    }

    fn nr43_write_glitch(&mut self, new_value: u8) {
        let old_narrow = self.ch4.width_mode;
        self.ch4.width_mode = (new_value & 8) != 0;
        let old = self.nr43;
        self.nr43 = new_value;
        self.ch4.clock_shift = new_value >> 4;
        self.ch4.width_mode = (new_value & 8) != 0;
        self.ch4.divisor_code = new_value & 7;
        let _ = old_narrow;
        if (old & 0xF0) == (new_value & 0xF0) {
            return;
        }
        let mut effective_counter = self.ch4.counter;
        if self.model_le_c() && self.ch4.countdown_reloaded {
            effective_counter |= (effective_counter.wrapping_sub(1)) & 0x3FFF;
        }
        let old_bit = ((effective_counter >> (old >> 4)) & 1) != 0;
        let glitch_value = (old & 0x7F) | (new_value & 0x80);
        let glitch_bit = ((effective_counter >> (glitch_value >> 4)) & 1) != 0;
        let new_bit = ((effective_counter >> (new_value >> 4)) & 1) != 0;
        if !self.cgb_console && old_bit && !glitch_bit {
            let fb = self.ch4.lfsr_feedback();
            self.ch4.feedback_latch = fb;
        }
        let mut prev = old_bit;
        for bit in [glitch_bit, new_bit] {
            if bit && !prev {
                self.ch4.step_lfsr();
            }
            prev = bit;
        }
    }

    fn run_unit(&mut self) {
        if self.pending_envelope_tick {
            self.pending_envelope_tick = false;
            if self.power {
                if self.ch1.env_clock.clock {
                    self.tick_square_envelope(0);
                }
                if self.ch2.env_clock.clock {
                    self.tick_square_envelope(1);
                }
                if self.ch4.env_clock.clock {
                    self.tick_noise_envelope();
                }
            }
        }
        self.lf_div_bit ^= true;
        self.unit_counter = self.unit_counter.wrapping_add(1);
        
        self.sweep_batch_units += 1;
        self.units_this_m = self.units_this_m.saturating_add(1);

        let cgb = self.cgb_console;
        
        
        
        
        self.pending_square_units = self.pending_square_units.saturating_add(1);
        let _ = cgb;

        self.ch4.pcm_mask_candidate = false;
        if self.noise_counter_active || self.noise_background_counter_active {
            let mut divisor: i32 = ((self.nr43 & 0x07) as i32) << 2;
            if divisor == 0 {
                divisor = 2;
            }
            if self.ch4.counter_countdown == 0 {
                self.ch4.counter_countdown = divisor;
            }
            let mut cycles_left: i32 = 1;
            while cycles_left >= self.ch4.counter_countdown && self.ch4.counter_countdown > 0 {
                cycles_left -= self.ch4.counter_countdown;
                self.ch4.counter_countdown = divisor;
                let mask: u16 = 1u16 << (self.nr43 >> 4);
                let old_bit = (self.ch4.counter & mask) != 0;
                self.ch4.counter = (self.ch4.counter + 1) & 0x3FFF;
                self.ch4.did_step_counter = true;
                let new_bit = (self.ch4.counter & mask) != 0;
                if !cgb && old_bit && !new_bit && self.ch4.enabled {
                    let fb = self.ch4.lfsr_feedback();
                    self.ch4.feedback_latch = fb;
                }
                if new_bit && !old_bit && self.ch4.enabled {
                    if cycles_left == 0 && !self.double_speed && self.ch4.digital_output() == 0 {
                        self.ch4.pcm_mask_candidate = true;
                    }
                    self.ch4.clock_lfsr(cgb);
                }
            }
            if cycles_left > 0 {
                self.ch4.counter_countdown -= cycles_left;
                self.ch4.countdown_reloaded = false;
            } else {
                self.ch4.countdown_reloaded = true;
            }
        }

        if self.ch4.dmg_delayed_start > 0 {
            self.ch4.dmg_delayed_start -= 1;
            if self.ch4.dmg_delayed_start == 0 {
                if let Some(value) = self.pending_noise_trigger.take() {
                    self.start_noise_trigger();
                    let _ = value;
                }
            }
        }
    }

    pub fn sync_sweep_batch(&mut self) {
        self.apply_sweep_batch();
    }

    fn apply_sweep_batch(&mut self) {
        
        
        let cycles = self.sweep_batch_units;
        if cycles == 0 {
            return;
        }
        self.sweep_batch_units = 0;
        let mut sweep_cycles: i32 = cycles / 2;
        if (cycles & 1) != 0 && self.lf_div() == 0 {
            sweep_cycles += 1;
        }
        if self.sweep_calculate_countdown_reload_timer > sweep_cycles {
            self.sweep_calculate_countdown_reload_timer -= sweep_cycles;
            sweep_cycles = 0;
        } else {
            if self.sweep_calculate_countdown_reload_timer != 0
                && self.sweep_calculate_countdown == 0
                && self.sweep_instant_calculation_done
            {
                self.sweep_calculation_done();
            }
            self.sweep_instant_calculation_done = false;
            sweep_cycles -= self.sweep_calculate_countdown_reload_timer;
            self.sweep_calculate_countdown_reload_timer = 0;
        }
        if self.sweep_calculate_countdown != 0
            && (((self.nr10 & 7) != 0) || self.unshifted_sweep)
        {
            if self.sweep_calculate_countdown > sweep_cycles {
                self.sweep_calculate_countdown -= sweep_cycles;
            } else {
                self.sweep_calculate_countdown = 0;
                self.sweep_calculation_done();
            }
        }
        if self.channel1_restart_hold > cycles {
            self.channel1_restart_hold -= cycles;
        } else {
            self.channel1_restart_hold = 0;
        }
    }

    pub fn div_event(&mut self, during_div_write: bool) {
        self.apply_sweep_batch();
        self.pcm_mask = [0xFF, 0xFF];
        self.during_div_write = during_div_write;
        if !self.power {
            self.during_div_write = false;
            return;
        }
        if self.skip_div_event == 1 {
            self.skip_div_event = 2;
            self.during_div_write = false;
            return;
        }
        if self.skip_div_event == 2 {
            self.skip_div_event = 0;
        } else {
            self.div_divider = self.div_divider.wrapping_add(1);
        }
        if (self.div_divider & 7) == 7 {
            if !self.ch1.env_clock.clock {
                self.ch1.volume_countdown = self.ch1.volume_countdown.wrapping_sub(1) & 7;
            }
            if !self.ch2.env_clock.clock {
                self.ch2.volume_countdown = self.ch2.volume_countdown.wrapping_sub(1) & 7;
            }
            if !self.ch4.env_clock.clock {
                self.ch4.volume_countdown = self.ch4.volume_countdown.wrapping_sub(1) & 7;
            }
        }
        if self.double_speed && self.model_is_de() {
            self.pending_envelope_tick = true;
        } else {
            if self.ch1.env_clock.clock {
                self.tick_square_envelope(0);
            }
            if self.ch2.env_clock.clock {
                self.tick_square_envelope(1);
            }
            if self.ch4.env_clock.clock {
                self.tick_noise_envelope();
            }
        }
        if (self.div_divider & 1) == 1 {
            self.ch1.clock_length();
            self.ch2.clock_length();
            self.ch3.clock_length();
            self.ch4.clock_length();
        }
        if (self.div_divider & 3) == 3 {
            self.sweep_countdown = self.sweep_countdown.wrapping_add(1) & 7;
            self.trigger_sweep_calculation();
        }
        self.frame_step = (self.frame_step + 1) & 7;
        self.during_div_write = false;
    }

    pub fn div_secondary_event(&mut self) {
        self.apply_sweep_batch();
        self.pcm_mask = [0xFF, 0xFF];
        if !self.power {
            return;
        }
        if self.ch1.enabled && self.ch1.volume_countdown == 0 {
            let period = self.nr12 & 7;
            self.ch1.volume_countdown = period;
            let (clock, vc) = (&mut self.ch1.env_clock, self.ch1.volume);
            Self::set_envelope_clock(clock, period != 0, (self.nr12 & 8) != 0, vc);
        }
        if self.ch2.enabled && self.ch2.volume_countdown == 0 {
            let period = self.nr22 & 7;
            self.ch2.volume_countdown = period;
            let (clock, vc) = (&mut self.ch2.env_clock, self.ch2.volume);
            Self::set_envelope_clock(clock, period != 0, (self.nr22 & 8) != 0, vc);
        }
        if self.ch4.enabled && self.ch4.volume_countdown == 0 {
            let period = self.nr42 & 7;
            self.ch4.volume_countdown = period;
            let (clock, vc) = (&mut self.ch4.env_clock, self.ch4.volume);
            Self::set_envelope_clock(clock, period != 0, (self.nr42 & 8) != 0, vc);
        }
    }

    pub fn note_div_event_pending(&mut self) {
        self.pending_div_event = true;
    }

    pub fn note_secondary_event_pending(&mut self) {
        self.pending_secondary_event = true;
    }

    // div clocked events have to be differed and processed later!
    pub fn process_pending_div_events(&mut self) {
        if self.pending_secondary_event {
            self.pending_secondary_event = false;
            self.div_secondary_event();
        }
        if self.pending_div_event {
            self.pending_div_event = false;
            self.div_event(false);
        }
    }

    pub fn new_cgb_console_post_boot(cgb0: bool) -> Self {
        let mut apu = Self::new_dmg_post_boot();
        apu.cgb_console = true;
        apu.cgb0 = cgb0;
        apu.cgb_revision = if cgb0 { 3 } else { 5 };
        apu.ch1.length_counter = 1;
        apu.ch2.length_counter = 1;
        if !cgb0 {
            for i in 0..16 {
                apu.ch3.wave_ram[i] = if i % 2 == 0 { 0x00 } else { 0xFF };
            }
        }
        apu
    }

    pub fn new_sgb_post_boot() -> Self {
        let mut apu = Self::new_dmg_post_boot();
        apu.ch1.enabled = false;
        apu.dac_fade[0] = 0.0;
        apu.dac_last_analog[0] = 0.0;
        apu.dac_analog[0] = 0.0;
        apu
    }

    pub fn new_dmg_post_boot() -> Self {
        let mut apu = Self::new();
        apu.power = true;
        apu.frame_step = 2;
        apu.nr10 = 0x80;
        apu.nr11 = 0xBF;
        apu.nr12 = 0xF3;
        apu.nr14 = 0xBF;
        apu.nr21 = 0x3F;
        apu.nr24 = 0xBF;
        apu.nr30 = 0x7F;
        apu.nr32 = 0x9F;
        apu.nr34 = 0xBF;
        apu.nr44 = 0xBF;
        apu.nr50 = 0x77;
        apu.nr51 = 0xF3;
        apu.ch1.enabled = true;
        apu.ch1.dac_enabled = true;
        apu.dac_fade[0] = 1.0;
        apu.dac_last_analog[0] = 1.0;
        apu.dac_analog[0] = 1.0;
        apu
    }

    pub fn take_samples(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.samples)
    }

    pub fn sample_rate(&self) -> u64 {
        self.sample_rate_hz
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: u64) {
        if sample_rate_hz > 0 {
            self.sample_rate_hz = sample_rate_hz;
        }
    }

    pub fn clock_hz(&self) -> u64 {
        self.clock_hz
    }

    pub fn set_clock_hz(&mut self, clock_hz: u64) {
        if clock_hz > 0 {
            self.clock_hz = clock_hz;
        }
    }

    pub fn set_highpass_mode(&mut self, mode: HighPassMode) {
        self.highpass_mode = mode;
    }

    pub fn set_interference_volume(&mut self, volume: f32) {
        self.interference_volume = volume.clamp(0.0, 1.0);
    }

    pub fn set_interference_halted(&mut self, halted: bool) {
        self.interference_halted = halted;
    }

    pub fn set_interference_lcd(&mut self, lcd_enabled: bool, mode: u8, rp_bit: bool) {
        self.interference_lcd_enabled = lcd_enabled;
        self.interference_mode = mode & 0x03;
        self.interference_rp_bit = rp_bit;
    }

    fn interference_bias(&mut self) -> f32 {
        let mut bias = 0.0f32;
        if self.interference_halted {
            bias -= if self.cgb_console { 1.0 / 5.0 } else { 1.0 / 12.0 };
        }
        if self.interference_lcd_enabled {
            bias += 1.0 / 7.0;
            if self.interference_mode == 3 && self.cgb_console {
                bias += 1.0 / 14.0;
            } else if self.interference_mode == 1 {
                bias -= 1.0 / 7.0;
            }
        }
        if self.power {
            bias += 1.0 / 10.0;
        }
        if self.cgb_console && self.interference_rp_bit {
            bias += 1.0 / 10.0;
        }
        if !self.cgb_console {
            bias /= 4.0;
        }
        let mut state = self.interference_rng;
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        self.interference_rng = state;
        bias += ((state >> 8) as f32 / 16_777_216.0) * (1.0 / 12.0);
        bias
    }

    pub fn clock_frame_sequencer(&mut self) {
        self.div_event(false);
    }

    fn write_square_hi(&mut self, index: usize, val: u8) {
        let nrx2 = if index == 0 { self.nr12 } else { self.nr22 };
        let old_nr14 = if index == 0 { self.nr14 } else { self.nr24 };
        let lf = self.lf_div() as i32;
        let model_de = self.model_is_de();
        let model_lt_d_v = self.model_lt_d();
        let double_v = self.double_speed;
        let cgb_v = self.cgb_console;
        let le_b_v = self.cgb_console && self.cgb_revision <= 2;
        let div_divider_v = self.div_divider;
        let model_le_c_v = self.model_le_c();
        let ch = if index == 0 { &mut self.ch1 } else { &mut self.ch2 };
        let was_active = ch.enabled;
        let old_sample_length = ch.frequency;
        if (val & 0x80) == 0
            && ch.enabled
            && (old_nr14 & 0x7) == 7
            && (val & 7) != 7
        {
            if model_de || (ch.sample_countdown & 1) != 0 {
                if ch.did_tick
                    && (ch.sample_countdown >> 1) == ((ch.frequency ^ 0x7FF) as i32)
                {
                    ch.duty_step = (ch.duty_step + 7) & 7;
                    ch.suppressed = false;
                }
            }
        }
        ch.frequency = (ch.frequency & 0x00FF) | (((val as u16) & 0x07) << 8);
        if ch.just_reloaded {
            ch.sample_countdown = ((ch.frequency ^ 0x7FF) as i32) * 2 + 1;
        }

        if (val & 0x80) != 0 {
            ch.clock_active = (nrx2 & 0xF8) != 0;
            ch.env_clock.locked = false;
            ch.env_clock.clock = false;
            ch.did_tick = false;
            let mut force_unsuppressed = false;
            let mut extra_delay: i32 = 0;
            if !was_active {
                if model_de {
                    if (val & 4) == 0
                        && (((ch.sample_countdown - ch.delay) / 2) & 0x400) == 0
                    {
                        ch.duty_step = (ch.duty_step + 1) & 7;
                        force_unsuppressed = true;
                    }
                }
                let sign = if model_lt_d_v && double_v {
                    1
                } else {
                    -1
                };
                ch.delay = 6 + lf * sign;
                ch.sample_countdown = ((ch.frequency ^ 0x7FF) as i32) * 2 + ch.delay;
            } else {
                if model_de {
                    if !ch.just_reloaded
                        && (val & 4) == 0
                        && (((ch.sample_countdown - 1 - ch.delay) / 2) & 0x400) == 0
                    {
                        ch.duty_step = (ch.duty_step + 1) & 7;
                        ch.suppressed = false;
                    } else if ch.frequency == 0x7FF
                        && old_sample_length != 0x7FF
                        && ch.suppressed
                    {
                        extra_delay += 2;
                    }
                }
                ch.delay = 4 - lf + extra_delay;
                ch.sample_countdown = ((ch.frequency ^ 0x7FF) as i32) * 2 + ch.delay;
            }
            ch.volume = nrx2 >> 4;
            if was_active {
                ch.update_pcm_sample();
            }
            ch.volume_countdown = nrx2 & 7;
            if (nrx2 & 0xF8) != 0 && !was_active {
                ch.enabled = true;
                ch.suppressed = !force_unsuppressed;
                ch.pcm_sample = 0;
            }
            if ch.length_counter == 0 {
                ch.length_counter = 64;
                ch.length_enabled = false;
            }
            if index == 0 {
                self.sweep_instant_calculation_done = false;
                self.shadow_sweep_sample_length = 0;
                self.channel1_completed_addend = 0;
                if (self.nr10 & 7) != 0 {
                    self.sweep_calculate_countdown = (self.nr10 & 7) as i32;
                    if ((lf != 0) ^ !double_v) && model_le_c_v {
                        self.sweep_calculate_countdown_reload_timer = 3;
                    } else {
                        self.sweep_calculate_countdown_reload_timer = 2;
                    }
                    self.unshifted_sweep = false;
                    if !was_active {
                        self.sweep_calculate_countdown_reload_timer += 1;
                    }
                    self.sweep_length_addend = ch.frequency >> (self.nr10 & 7);
                } else {
                    self.sweep_length_addend = 0;
                }
                self.channel1_restart_hold =
                    2 - lf + if cgb_v { 2 } else { 0 };
                self.sweep_countdown = ((self.nr10 >> 4) & 7) ^ 7;
            }
        }

        if (((val & 0x40) != 0) || le_b_v)
            && !ch.length_enabled
            && (div_divider_v & 1) == 1
            && ch.length_counter > 0
        {
            ch.length_counter -= 1;
            if ch.length_counter == 0 {
                if (val & 0x80) != 0 {
                    ch.length_counter = 0x3F;
                } else {
                    ch.enabled = false;
                }
            }
        }
        ch.length_enabled = (val & 0x40) != 0;
        if index == 0 {
            self.nr14 = val;
        } else {
            self.nr24 = val;
        }
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF10 => self.nr10 | 0x80,
            0xFF11 => self.nr11 | 0x3F,
            0xFF12 => self.nr12,
            0xFF13 => 0xFF,
            0xFF14 => self.nr14 | 0xBF,
            0xFF15 => 0xFF,
            0xFF16 => self.nr21 | 0x3F,
            0xFF17 => self.nr22,
            0xFF18 => 0xFF,
            0xFF19 => self.nr24 | 0xBF,
            0xFF1A => self.nr30 | 0x7F,
            0xFF1B => 0xFF,
            0xFF1C => self.nr32 | 0x9F,
            0xFF1D => 0xFF,
            0xFF1E => self.nr34 | 0xBF,
            0xFF1F | 0xFF20 => 0xFF,
            0xFF21 => self.nr42,
            0xFF22 => self.nr43,
            0xFF23 => self.nr44 | 0xBF,
            0xFF24 => self.nr50,
            0xFF25 => self.nr51,
            0xFF26 => {
                let mut v = 0x70;
                if self.power {
                    v |= 0x80;
                }
                if self.ch1.enabled {
                    v |= 0x01;
                }
                if self.ch2.enabled {
                    v |= 0x02;
                }
                if self.ch3.enabled {
                    v |= 0x04;
                }
                if self.ch4.enabled {
                    v |= 0x08;
                }
                v
            }
            0xFF27..=0xFF2F => 0xFF,
            0xFF76 => {
                if self.cgb_console {
                    let v = self.ch1.digital_output(true) | (self.ch2.digital_output(true) << 4);
                    if self.model_le_c() {
                        v & self.pcm_mask[0]
                    } else {
                        v
                    }
                } else {
                    0xFF
                }
            }
            0xFF77 => {
                if self.cgb_console {
                    let v = self.ch3.digital_output() | (self.ch4.digital_output() << 4);
                    if self.model_le_c() {
                        v & self.pcm_mask[1]
                    } else {
                        v
                    }
                } else {
                    0xFF
                }
            }
            0xFF30..=0xFF3F => {
                if self.ch3.enabled {
                    if self.agb_console {
                        0xFF
                    } else if self.cgb_console {
                        self.ch3.wave_ram[(self.ch3.sample_idx >> 1) as usize]
                    } else if self.ch3.ticks_since_read < 2 {
                        self.ch3.wave_ram[(self.ch3.sample_idx >> 1) as usize]
                    } else {
                        0xFF
                    }
                } else {
                    self.ch3.wave_ram[(addr - 0xFF30) as usize]
                }
            }
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        self.apply_sweep_batch();
        if addr == 0xFF26 {
            let new_power = val & 0x80 != 0;
            if self.power && !new_power {
                self.power_off();
            } else if !self.power && new_power {
                self.power = true;
                self.frame_step = 0;
                self.init_apu_state();
            }
            return;
        }

        if (0xFF30..=0xFF3F).contains(&addr) {
            if self.ch3.enabled {
                if self.agb_console {
                } else if self.cgb_console {
                    self.ch3.wave_ram[(self.ch3.sample_idx >> 1) as usize] = val;
                } else if self.ch3.ticks_since_read < 2 {
                    self.ch3.wave_ram[(self.ch3.sample_idx >> 1) as usize] = val;
                }
            } else {
                self.ch3.wave_ram[(addr - 0xFF30) as usize] = val;
            }
            return;
        }

        if !self.power {
            if !self.cgb_console {
                match addr {
                    0xFF11 => self.ch1.length_counter = 64 - (val & 0x3F) as u16,
                    0xFF16 => self.ch2.length_counter = 64 - (val & 0x3F) as u16,
                    0xFF1B => self.ch3.length_counter = 256 - val as u16,
                    0xFF20 => self.ch4.length_counter = 64 - (val & 0x3F) as u16,
                    _ => {}
                }
            }
            return;
        }

        match addr {
            0xFF10 => {
                if self.sweep_calculate_countdown != 0
                    || self.sweep_calculate_countdown_reload_timer != 0
                {
                    self.nr10_write_glitch(val);
                }
                let mut old_negate = (self.nr10 & 8) != 0;
                self.nr10 = val;
                if self.model_le_c() {
                    old_negate = true;
                }
                if self.shadow_sweep_sample_length as u32
                    + self.channel1_completed_addend as u32
                    + old_negate as u32
                    > 0x7FF
                    && (val & 8) == 0
                {
                    self.ch1.enabled = false;
                }
                self.trigger_sweep_calculation();
            }
            0xFF11 => {
                self.nr11 = val;
                self.ch1.duty = (val >> 6) & 0x03;
                self.ch1.length_counter = 64 - (val & 0x3F) as u16;
            }
            0xFF12 => {
                if (val & 0xF8) == 0 {
                    self.ch1.enabled = false;
                    self.ch1.clock_active = false;
                } else if self.ch1.enabled {
                    let old = self.nr12;
                    let model_le_c = self.model_le_c();
                    Self::nrx2_glitch(
                        &mut self.ch1.volume,
                        val,
                        old,
                        &mut self.ch1.volume_countdown,
                        &mut self.ch1.env_clock,
                        model_le_c,
                    );
                    if self.ch1.enabled {
                        self.ch1.update_pcm_sample();
                    }
                }
                self.nr12 = val;
                self.ch1.env_initial = val >> 4;
                self.ch1.env_add = val & 0x08 != 0;
                self.ch1.env_period = val & 0x07;
                self.ch1.dac_enabled = val & 0xF8 != 0;
            }
            0xFF13 => {
                self.ch1.frequency = (self.ch1.frequency & 0x0700) | (val as u16);
                if self.ch1.just_reloaded {
                    self.ch1.sample_countdown =
                        ((self.ch1.frequency ^ 0x7FF) as i32) * 2 + 1;
                }
            }
            0xFF14 => {
                self.write_square_hi(0, val);
            }
            0xFF16 => {
                self.nr21 = val;
                self.ch2.duty = (val >> 6) & 0x03;
                self.ch2.length_counter = 64 - (val & 0x3F) as u16;
            }
            0xFF17 => {
                if (val & 0xF8) == 0 {
                    self.ch2.enabled = false;
                    self.ch2.clock_active = false;
                } else if self.ch2.enabled {
                    let old = self.nr22;
                    let model_le_c = self.model_le_c();
                    Self::nrx2_glitch(
                        &mut self.ch2.volume,
                        val,
                        old,
                        &mut self.ch2.volume_countdown,
                        &mut self.ch2.env_clock,
                        model_le_c,
                    );
                    if self.ch2.enabled {
                        self.ch2.update_pcm_sample();
                    }
                }
                self.nr22 = val;
                self.ch2.env_initial = val >> 4;
                self.ch2.env_add = val & 0x08 != 0;
                self.ch2.env_period = val & 0x07;
                self.ch2.dac_enabled = val & 0xF8 != 0;
            }
            0xFF18 => {
                self.ch2.frequency = (self.ch2.frequency & 0x0700) | (val as u16);
                if self.ch2.just_reloaded {
                    self.ch2.sample_countdown =
                        ((self.ch2.frequency ^ 0x7FF) as i32) * 2 + 1;
                }
            }
            0xFF19 => {
                self.write_square_hi(1, val);
            }
            0xFF1A => {
                self.nr30 = val;
                self.ch3.dac_enabled = val & 0x80 != 0;
                if !self.ch3.dac_enabled {
                    self.ch3.enabled = false;
                }
            }
            0xFF1B => {
                self.ch3.length_counter = 256 - val as u16;
            }
            0xFF1C => {
                self.nr32 = val;
                self.ch3.output_level = (val >> 5) & 0x03;
            }
            0xFF1D => {
                self.ch3.frequency = (self.ch3.frequency & 0x0700) | (val as u16);
            }
            0xFF1E => {
                self.nr34 = val;
                self.ch3.frequency =
                    (self.ch3.frequency & 0x00FF) | (((val as u16) & 0x07) << 8);
                if val & 0x80 != 0 {
                    let monochrome = !self.cgb_console;
                    self.ch3.trigger(self.frame_step, monochrome);
                    if self.ch3.length_counter == 0 {
                        self.ch3.length_counter = 256;
                        self.ch3.length_enabled = false;
                    }
                }
                
                if ((val & 0x40) != 0 || (self.cgb_console && self.cgb_revision <= 2))
                    && !self.ch3.length_enabled
                    && (self.div_divider & 1) == 1
                    && self.ch3.length_counter > 0
                {
                    self.ch3.length_counter -= 1;
                    if self.ch3.length_counter == 0 {
                        if (val & 0x80) != 0 {
                            self.ch3.length_counter = 0xFF;
                        } else {
                            self.ch3.enabled = false;
                        }
                    }
                }
                self.ch3.length_enabled = val & 0x40 != 0;
            }
            0xFF20 => {
                self.ch4.length_counter = 64 - (val & 0x3F) as u16;
            }
            0xFF21 => {
                if (val & 0xF8) == 0 {
                    if self.ch4.enabled && (self.nr43 & 7) != 0 {
                        if self.ch4.counter_countdown <= 2 {
                            self.ch4.counter = (self.ch4.counter + 1) & 0x3FFF;
                        }
                        self.noise_background_counter_active = false;
                    }
                    if !self.cgb_console {
                        self.noise_background_counter_active = false;
                    }
                    self.ch4.enabled = false;
                    self.noise_counter_active = false;
                } else if self.ch4.enabled {
                    let old = self.nr42;
                    let model_le_c = self.model_le_c();
                    Self::nrx2_glitch(
                        &mut self.ch4.volume,
                        val,
                        old,
                        &mut self.ch4.volume_countdown,
                        &mut self.ch4.env_clock,
                        model_le_c,
                    );
                }
                self.nr42 = val;
                self.ch4.env_initial = val >> 4;
                self.ch4.env_add = val & 0x08 != 0;
                self.ch4.env_period = val & 0x07;
                self.ch4.dac_enabled = val & 0xF8 != 0;
            }
            0xFF22 => {
                if self.ch4.countdown_reloaded {
                    let mut divisor: i32 = ((val & 0x07) as i32) << 2;
                    if divisor == 0 {
                        divisor = 2;
                    }
                    let align_table: [i32; 4] = if self.model_le_c() {
                        [2, 1, 4, 3]
                    } else {
                        [2, 1, 0, 3]
                    };
                    self.ch4.counter_countdown = divisor
                        + if divisor == 2 {
                            0
                        } else {
                            align_table[(self.unit_counter & 3) as usize]
                        };
                }
                if self.model_le_c() {
                    if self.ch4.countdown_reloaded {
                        let old_bit = ((self.ch4.counter >> (self.nr43 >> 4)) & 1) != 0;
                        let glitch_bit = ((self.ch4.counter >> 7) & 1) != 0;
                        let new_bit = ((self.ch4.counter >> (val >> 4)) & 1) != 0;
                        if !old_bit && new_bit && glitch_bit {
                            let prev_counter = (self.ch4.counter.wrapping_sub(1)) & 0x3FFF;
                            let old_bit2 = ((prev_counter >> (self.nr43 >> 4)) & 1) != 0;
                            let glitch_bit2 = ((prev_counter >> 7) & 1) != 0;
                            let new_bit2 = ((prev_counter >> (val >> 4)) & 1) != 0;
                            if old_bit2 && !new_bit2 && glitch_bit2 {
                                self.ch4.step_lfsr();
                            }
                        }
                    }
                    self.nr43_write_glitch(0xFF);
                }
                self.nr43_write_glitch(val);
            }
            0xFF23 => {
                self.nr44 = val;
                if (val & 0x80) != 0 {
                    self.ch4.env_clock.locked = false;
                    self.ch4.env_clock.clock = false;
                    
                    
                    
                    
                    
                    self.start_noise_trigger();
                }
                if (val & 0x40) != 0
                    && !self.ch4.length_enabled
                    && (self.div_divider & 1) == 1
                    && self.ch4.length_counter > 0
                {
                    self.ch4.length_counter -= 1;
                    if self.ch4.length_counter == 0 {
                        if (val & 0x80) != 0 {
                            self.ch4.length_counter = 0x3F;
                        } else {
                            self.ch4.enabled = false;
                        }
                    }
                }
                self.ch4.length_enabled = val & 0x40 != 0;
            }
            0xFF24 => self.nr50 = val,
            0xFF25 => self.nr51 = val,
            _ => {}
        }
    }

    // m cycle ticking and audio output!!
    pub fn tick_m_cycle(&mut self, cycles: u8) {
        self.double_speed = cycles == 2;
        self.pcm_mask = [0xFF, 0xFF];
        self.units_this_m = 0;
        let units_per_m: u8 = if self.double_speed { 1 } else { 2 };
        for _ in 0..cycles {
            self.lf_counter = (self.lf_counter + 1) & 3;
            if self.power {
                self.ch3.tick_t_cycle();
                self.unit_phase += 1;
                
                
                
                let unit_len: u8 = 2;
                if self.unit_phase >= unit_len {
                    self.unit_phase -= unit_len;
                    self.run_unit();
                    if self.units_this_m >= units_per_m && self.ch4.pcm_mask_candidate {
                        self.pcm_mask[1] &= 0x0F;
                    }
                }
                self.update_dac_fades();
            }

            let (l, r) = self.mix_stereo();
            self.mix_accum_left += l;
            self.mix_accum_right += r;
            self.mix_count += 1;

            self.sample_accum += self.sample_rate_hz * 4;
            if self.sample_accum >= self.clock_hz {
                self.sample_accum -= self.clock_hz;
                let count = self.mix_count.max(1) as f32;
                let avg = (self.mix_accum_left / count, self.mix_accum_right / count);
                self.mix_accum_left = 0.0;
                self.mix_accum_right = 0.0;
                self.mix_count = 0;
                if let Some(filtered) = self.push_subsample(avg) {
                    let (mut l, mut r) = self.high_pass(filtered);
                    if self.interference_volume > 0.0 {
                        let bias = self.interference_bias() * self.interference_volume;
                        l = (l + bias).clamp(-1.0, 1.0);
                        r = (r + bias).clamp(-1.0, 1.0);
                    }
                    self.samples.push(l);
                    self.samples.push(r);
                }
            }
        }
        
        
        if self.power
            && (self.sweep_calculate_countdown != 0
                || self.channel1_restart_hold != 0
                || self.sweep_calculate_countdown_reload_timer != 0)
        {
            self.apply_sweep_batch();
        }
    }

    
    
    
    
    pub fn run_deferred_square_ticks(&mut self) {
        if self.power && self.pending_square_units > 0 {
            self.ch1.pcm_mask_candidate = false;
            self.ch2.pcm_mask_candidate = false;
            let cgb = self.cgb_console;
            for _ in 0..self.pending_square_units {
                self.ch1.tick_unit(cgb);
                self.ch2.tick_unit(cgb);
            }
            self.pending_square_units = 0;
            if self.ch1.pcm_mask_candidate {
                self.pcm_mask[0] &= 0xF0;
            }
            if self.ch2.pcm_mask_candidate {
                self.pcm_mask[0] &= 0x0F;
            }
        }
    }

    fn push_subsample(&mut self, sample: (f32, f32)) -> Option<(f32, f32)> {
        self.fir_history[self.fir_pos] = sample;
        self.fir_pos = (self.fir_pos + 1) % FIR_TAPS;
        self.fir_filled = (self.fir_filled + 1).min(FIR_TAPS as u32);
        self.fir_phase = (self.fir_phase + 1) % 4;
        if self.fir_filled < FIR_TAPS as u32 || self.fir_phase != 0 {
            return None;
        }
        let (mut left, mut right) = (0.0f64, 0.0f64);
        for (k, tap) in self.fir_taps.iter().enumerate() {
            let sample = self.fir_history[(self.fir_pos + k) % FIR_TAPS];
            left += tap * sample.0 as f64;
            right += tap * sample.1 as f64;
        }
        Some((left as f32, right as f32))
    }

    fn high_pass(&mut self, input: (f32, f32)) -> (f32, f32) {
        let dacs = [
            self.ch1.dac_enabled,
            self.ch2.dac_enabled,
            self.ch3.dac_enabled,
            self.ch4.dac_enabled,
        ];
        let left_active = (0..4).any(|i| dacs[i] && self.nr51 & (0x10 << i) != 0);
        let right_active = (0..4).any(|i| dacs[i] && self.nr51 & (1 << i) != 0);
        let mut out = (0.0f32, 0.0f32);
        match self.highpass_mode {
            HighPassMode::Off => {
                self.capacitor_left = 0.0;
                self.capacitor_right = 0.0;
                if left_active {
                    out.0 = input.0;
                }
                if right_active {
                    out.1 = input.1;
                }
            }
            HighPassMode::Accurate => {
                let charge = HIGHPASS_CHARGE_PER_CYCLE
                    .powf(self.clock_hz as f64 / self.sample_rate_hz as f64);
                if left_active {
                    let value = input.0 as f64 - self.capacitor_left;
                    self.capacitor_left = input.0 as f64 - value * charge;
                    out.0 = value as f32;
                }
                if right_active {
                    let value = input.1 as f64 - self.capacitor_right;
                    self.capacitor_right = input.1 as f64 - value * charge;
                    out.1 = value as f32;
                }
            }
            HighPassMode::PreserveWaveform => {
                let charge = HIGHPASS_CHARGE_PER_CYCLE
                    .powf(self.clock_hz as f64 / self.sample_rate_hz as f64);
                let left_vol = (((self.nr50 >> 4) & 0x07) + 1) as f64 / 8.0;
                let right_vol = ((self.nr50 & 0x07) + 1) as f64 / 8.0;
                let mut left_target = 0.0f64;
                let mut right_target = 0.0f64;
                for i in 0..4 {
                    if dacs[i] && self.nr51 & (0x10 << i) != 0 {
                        left_target += 0.25 * left_vol;
                    }
                    if dacs[i] && self.nr51 & (1 << i) != 0 {
                        right_target += 0.25 * right_vol;
                    }
                }
                if left_active {
                    out.0 = (input.0 as f64 - self.hp_dc_left) as f32;
                    self.hp_dc_left =
                        self.hp_dc_left * charge + left_target * (1.0 - charge);
                }
                if right_active {
                    out.1 = (input.1 as f64 - self.hp_dc_right) as f32;
                    self.hp_dc_right =
                        self.hp_dc_right * charge + right_target * (1.0 - charge);
                }
            }
        }
        out
    }

    fn power_off(&mut self) {
        let saved_lengths = (!self.cgb_console).then_some((
            self.ch1.length_counter,
            self.ch2.length_counter,
            self.ch3.length_counter,
            self.ch4.length_counter,
        ));
        self.power = false;
        self.nr10 = 0;
        self.nr11 = 0;
        self.nr12 = 0;
        self.nr14 = 0;
        self.nr21 = 0;
        self.nr22 = 0;
        self.nr24 = 0;
        self.nr30 = 0;
        self.nr32 = 0;
        self.nr34 = 0;
        self.nr42 = 0;
        self.nr43 = 0;
        self.nr44 = 0;
        self.nr50 = 0;
        self.nr51 = 0;
        self.ch1.reset();
        self.ch2.reset();
        self.ch3.reset_regs();
        self.ch4.reset();
        self.reset_apu_globals();
        if let Some((l1, l2, l3, l4)) = saved_lengths {
            self.ch1.length_counter = l1;
            self.ch2.length_counter = l2;
            self.ch3.length_counter = l3;
            self.ch4.length_counter = l4;
        }
        self.dac_fade = [0.0; 4];
        self.dac_last_analog = [0.0; 4];
        self.dac_analog = [0.0; 4];
    }

    fn update_dac_fades(&mut self) {
        let raws = [
            self.ch1.dac_analog(),
            self.ch2.dac_analog(),
            self.ch3.dac_analog(),
            self.ch4.dac_analog(),
        ];
        let enabled = [
            self.ch1.dac_enabled,
            self.ch2.dac_enabled,
            self.ch3.dac_enabled,
            self.ch4.dac_enabled,
        ];
        for i in 0..4 {
            if enabled[i] {
                self.dac_last_analog[i] = raws[i];
                self.dac_fade[i] =
                    (self.dac_fade[i] + DAC_ATTACK_SPEED / self.clock_hz as f64).min(1.0);
            } else {
                self.dac_fade[i] = (self.dac_fade[i] - DAC_DECAY_SPEED / self.clock_hz as f64)
                    .max(0.0);
            }
            self.dac_analog[i] = if enabled[i] && self.dac_fade[i] >= 1.0 {
                self.dac_last_analog[i]
            } else if !enabled[i] && self.dac_fade[i] <= 0.0 {
                0.0
            } else {
                let x = self.dac_fade[i];
                self.dac_last_analog[i] * (x * x * (3.0 - 2.0 * x)) as f32
            };
        }
    }

    fn mix_stereo(&self) -> (f32, f32) {
        if !self.power {
            return (0.0, 0.0);
        }

        let c1 = self.dac_analog[0];
        let c2 = self.dac_analog[1];
        let c3 = self.dac_analog[2];
        let c4 = self.dac_analog[3];

        let mut left = 0.0f32;
        let mut right = 0.0f32;

        if self.nr51 & 0x10 != 0 {
            left += c1;
        }
        if self.nr51 & 0x20 != 0 {
            left += c2;
        }
        if self.nr51 & 0x40 != 0 {
            left += c3;
        }
        if self.nr51 & 0x80 != 0 {
            left += c4;
        }

        if self.nr51 & 0x01 != 0 {
            right += c1;
        }
        if self.nr51 & 0x02 != 0 {
            right += c2;
        }
        if self.nr51 & 0x04 != 0 {
            right += c3;
        }
        if self.nr51 & 0x08 != 0 {
            right += c4;
        }

        let left_vol = (((self.nr50 >> 4) & 0x07) + 1) as f32 / 8.0;
        let right_vol = ((self.nr50 & 0x07) + 1) as f32 / 8.0;

        ((left / 4.0) * left_vol, (right / 4.0) * right_vol)
    }
}

