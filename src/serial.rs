// serial link support!
#[derive(Debug, Clone)]
// the serial state machine!
pub struct Serial {
    sb: u8,
    sc: u8,
    bits_remaining: u8,
    outgoing: u8,
    output: Vec<u8>,
}

impl Default for Serial {
    fn default() -> Self {
        Self::new()
    }
}

impl Serial {
    pub fn new() -> Self {
        Self {
            sb: 0x00,
            sc: 0x7E,
            bits_remaining: 0,
            outgoing: 0,
            output: Vec::new(),
        }
    }

    pub fn snapshot(&self, out: &mut Vec<u8>) {
        let mut w = crate::snapshot::Writer::new(out);
        w.u8(self.sb);
        w.u8(self.sc);
        w.u8(self.bits_remaining);
        w.u8(self.outgoing);
        w.u32(self.output.len() as u32);
        w.bytes(&self.output);
    }

    pub fn restore_snapshot(&mut self, r: &mut crate::snapshot::Reader) -> Option<()> {
        self.sb = r.u8()?;
        self.sc = r.u8()?;
        self.bits_remaining = r.u8()?;
        self.outgoing = r.u8()?;
        let len = r.u32()? as usize;
        self.output = r.bytes(len)?.to_vec();
        Some(())
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF01 => self.sb,
            0xFF02 => self.sc | 0x7E,
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        match addr {
            0xFF01 => {
                if self.bits_remaining == 0 {
                    self.sb = val;
                }
            }
            0xFF02 => {
                self.sc = val & 0x83;
                if val & 0x80 != 0 {
                    self.bits_remaining = 8;
                    self.outgoing = self.sb;
                } else {
                    self.bits_remaining = 0;
                }
            }
            _ => {}
        }
    }

    pub fn is_fast(&self) -> bool {
        self.sc & 0x02 != 0
    }

    pub fn is_active(&self) -> bool {
        self.bits_remaining > 0
    }

    pub fn is_internal_clock(&self) -> bool {
        self.sc & 0x01 != 0
    }

    pub fn outgoing_bit(&self) -> u8 {
        (self.sb >> 7) & 1
    }

    pub fn sb_value(&self) -> u8 {
        self.sb
    }

    pub fn outgoing(&self) -> u8 {
        self.outgoing
    }

    pub fn set_sb(&mut self, val: u8) {
        self.sb = val;
    }

    pub fn complete_with(&mut self, val: u8) {
        self.sb = val;
        self.bits_remaining = 0;
        self.sc &= 0x7F;
        self.output.push(self.outgoing);
    }

    pub fn tick_bit_with(&mut self, incoming: bool) -> bool {
        if self.bits_remaining == 0 {
            return false;
        }
        self.shift_bit(incoming)
    }

    #[inline]
    pub fn tick_bit(&mut self) -> bool {
        if self.bits_remaining == 0 || self.sc & 0x01 == 0 {
            return false;
        }
        self.shift_bit(true)
    }

    pub fn tick_external_bit(&mut self, incoming: bool) -> bool {
        if self.bits_remaining == 0 || self.sc & 0x01 != 0 {
            return false;
        }
        self.shift_bit(incoming)
    }

    fn shift_bit(&mut self, incoming: bool) -> bool {
        self.sb = (self.sb << 1) | u8::from(incoming);
        self.bits_remaining -= 1;
        if self.bits_remaining == 0 {
            self.sc &= 0x7F;
            self.output.push(self.outgoing);
            true
        } else {
            false
        }
    }

    pub fn output(&self) -> &[u8] {
        &self.output
    }

    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.output)
    }
}

