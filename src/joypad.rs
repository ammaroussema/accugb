// the input system!!
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoypadButton {
    Right,
    Left,
    Up,
    Down,
    A,
    B,
    Select,
    Start,
}

#[derive(Debug, Clone)]
// joypad state machine!
pub struct Joypad {
    select_bits: u8,
    dpad: [u8; 4],
    buttons: [u8; 4],
    sgb_players: u8,
    sgb_current: u8,
    allow_opposites: bool,
}

impl Default for Joypad {
    fn default() -> Self {
        Self::new()
    }
}

impl Joypad {
    pub fn new() -> Self {
        Self {
            select_bits: 0x00,
            dpad: [0x0F; 4],
            buttons: [0x0F; 4],
            sgb_players: 1,
            sgb_current: 0,
            allow_opposites: true,
        }
    }

    pub fn new_dmg_post_boot() -> Self {
        Self {
            select_bits: 0x00,
            dpad: [0x0F; 4],
            buttons: [0x0F; 4],
            sgb_players: 1,
            sgb_current: 0,
            allow_opposites: true,
        }
    }

    pub fn snapshot(&self, out: &mut Vec<u8>) {
        let mut w = crate::snapshot::Writer::new(out);
        w.u8(self.select_bits);
        w.u8(self.dpad[0]);
        w.u8(self.buttons[0]);
        w.u8(self.sgb_players);
        w.u8(self.sgb_current);
        for i in 1..4 {
            w.u8(self.dpad[i]);
            w.u8(self.buttons[i]);
        }
        w.bool(self.allow_opposites);
    }

    pub fn restore_snapshot(&mut self, r: &mut crate::snapshot::Reader) -> Option<()> {
        self.select_bits = r.u8()?;
        self.dpad[0] = r.u8()?;
        self.buttons[0] = r.u8()?;
        self.sgb_players = r.u8()?;
        self.sgb_current = r.u8()?;
        for i in 1..4 {
            self.dpad[i] = r.u8()?;
            self.buttons[i] = r.u8()?;
        }
        self.allow_opposites = r.bool()?;
        Some(())
    }

    pub fn set_allow_opposites(&mut self, allow: bool) {
        self.allow_opposites = allow;
    }

    pub fn read(&self) -> u8 {
        if self.sgb_players > 1 && self.select_bits == 0x30 {
            return 0xC0 | 0x30 | (0xF - self.sgb_current);
        }
        0xC0 | (self.select_bits & 0x30) | self.current_nibble()
    }

    pub fn select_bits(&self) -> u8 {
        self.select_bits
    }

    pub fn sgb_current(&self) -> u8 {
        self.sgb_current
    }

    pub fn sgb_players_count(&self) -> u8 {
        self.sgb_players
    }

    pub fn set_sgb_mlt(&mut self, count: u8, current: u8) {
        self.sgb_players = count;
        self.sgb_current = current;
    }

    pub fn write(&mut self, val: u8) -> bool {
        let prev = self.current_nibble();
        if self.sgb_players > 1
            && self.sgb_players % 2 == 0
            && (val & 0x20) != 0
            && (self.select_bits & 0x20) == 0
        {
            self.sgb_current = (self.sgb_current + 1) & (self.sgb_players - 1);
        }
        self.select_bits = val & 0x30;
        let next = self.current_nibble();
        (prev & !next) != 0
    }

    pub fn selected_line_low(&self) -> bool {
        self.current_nibble() != 0x0F
    }

    pub fn set_button(&mut self, button: JoypadButton, pressed: bool) -> bool {
        let prev = self.current_nibble();
        let (target, bit) = match button {
            JoypadButton::Right => (&mut self.dpad[0], 0),
            JoypadButton::Left => (&mut self.dpad[0], 1),
            JoypadButton::Up => (&mut self.dpad[0], 2),
            JoypadButton::Down => (&mut self.dpad[0], 3),
            JoypadButton::A => (&mut self.buttons[0], 0),
            JoypadButton::B => (&mut self.buttons[0], 1),
            JoypadButton::Select => (&mut self.buttons[0], 2),
            JoypadButton::Start => (&mut self.buttons[0], 3),
        };

        if pressed {
            *target &= !(1 << bit);
        } else {
            *target |= 1 << bit;
        }

        let next = self.current_nibble();
        (prev & !next) != 0
    }

    pub fn set_buttons(&mut self, states: [bool; 8]) -> bool {
        self.set_player_buttons(0, states)
    }

    pub fn set_player_buttons(&mut self, player: usize, states: [bool; 8]) -> bool {
        if player > 3 {
            return false;
        }
        let prev = self.current_nibble();
        let apply = |target: &mut u8, bits: u8, pressed: &[bool]| {
            for (i, &is_pressed) in pressed.iter().enumerate() {
                if is_pressed {
                    *target &= !(1 << (bits as usize + i));
                } else {
                    *target |= 1 << (bits as usize + i);
                }
            }
        };
        apply(&mut self.dpad[player], 0, &states[0..4]);
        apply(&mut self.buttons[player], 0, &states[4..8]);
        let next = self.current_nibble();
        (prev & !next) != 0
    }

    fn current_nibble(&self) -> u8 {
        let player = if self.sgb_players > 1 {
            (self.sgb_current as usize).min(3)
        } else {
            0
        };
        let mut nibble = 0x0F;
        if self.select_bits & 0x10 == 0 {
            nibble &= self.dpad[player];
        }
        if self.select_bits & 0x20 == 0 {
            nibble &= self.buttons[player];
        }
        if !self.allow_opposites {
            if nibble & 0x01 == 0 {
                nibble |= 0x02;
            }
            if nibble & 0x04 == 0 {
                nibble |= 0x08;
            }
        }
        nibble
    }
}

