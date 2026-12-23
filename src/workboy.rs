// workboy accessory support!
#[cfg(not(windows))]
use std::time::{SystemTime, UNIX_EPOCH};

pub const WB_NONE: u8 = 0xFF;
pub const WB_REQUIRE_SHIFT: u8 = 0x40;
pub const WB_FORBID_SHIFT: u8 = 0x80;
pub const WB_SHIFT_DOWN: u8 = 39;
pub const WB_SHIFT_UP: u8 = 50;

#[derive(Debug, Clone)]
// workboy serial protocol state machine!
pub struct WorkBoy {
    byte_to_send: u8,
    bit_to_send: bool,
    byte_being_received: u8,
    bits_received: u8,
    mode: u8,
    key: u8,
    shift_down: bool,
    user_shift_down: bool,
    buffer: [u8; 0x15],
    buffer_index: u8,
    time_offset: i64,
}

fn bcd(v: u8) -> u8 {
    (v % 10) + ((v / 10) << 4)
}

fn unbcd(v: u8) -> u8 {
    (v & 0xF) + (v >> 4) * 10
}

#[derive(Clone, Copy)]
struct BrokenDown {
    sec: u8,
    min: u8,
    hour: u8,
    mday: u8,
    mon: u8,
    year_since_1900: u8,
    wday: u8,
}

#[cfg(windows)]
fn local_now() -> (i64, BrokenDown) {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }
    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    unsafe extern "system" {
        fn GetLocalTime(st: *mut SystemTime);
        fn GetSystemTimeAsFileTime(ft: *mut FileTime);
    }
    unsafe {
        let mut st = SystemTime {
            year: 0,
            month: 0,
            day_of_week: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            milliseconds: 0,
        };
        GetLocalTime(&mut st);
        let mut ft = FileTime { low: 0, high: 0 };
        GetSystemTimeAsFileTime(&mut ft);
        let ft100 = ((ft.high as u64) << 32) | ft.low as u64;
        let unix = (ft100 / 10_000_000).saturating_sub(11_644_473_600) as i64;
        (
            unix,
            BrokenDown {
                sec: st.second as u8,
                min: st.minute as u8,
                hour: st.hour as u8,
                mday: st.day as u8,
                mon: st.month as u8,
                year_since_1900: (st.year.wrapping_sub(1900)) as u8,
                wday: st.day_of_week as u8,
            },
        )
    }
}

#[cfg(not(windows))]
fn local_now() -> (i64, BrokenDown) {
    #[repr(C)]
    struct Tm {
        tm_sec: i32,
        tm_min: i32,
        tm_hour: i32,
        tm_mday: i32,
        tm_mon: i32,
        tm_year: i32,
        tm_wday: i32,
        tm_yday: i32,
        tm_isdst: i32,
    }
    unsafe extern "C" {
        fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
    }
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let mut tm = Tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 0,
        tm_mon: 0,
        tm_year: 0,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
    };
    if unsafe { !localtime_r(&unix, &mut tm).is_null() } {
        (
            unix,
            BrokenDown {
                sec: tm.tm_sec as u8,
                min: tm.tm_min as u8,
                hour: tm.tm_hour as u8,
                mday: tm.tm_mday as u8,
                mon: tm.tm_mon as u8,
                year_since_1900: tm.tm_year as u8,
                wday: tm.tm_wday as u8,
            },
        )
    } else {
        (unix, civil_from_unix(unix))
    }
}

#[cfg(not(windows))]
fn civil_from_unix(secs: i64) -> BrokenDown {
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (sec, min, hour) = (
        (tod % 60) as u8,
        ((tod / 60) % 60) as u8,
        ((tod / 3600) % 24) as u8,
    );
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = if m <= 2 { y + 1 } else { y };
    let wday = (days + 4).rem_euclid(7) as u8;
    BrokenDown {
        sec,
        min,
        hour,
        mday: d,
        mon: m,
        year_since_1900: (year - 1900) as u8,
        wday,
    }
}

#[cfg(not(windows))]
fn unix_from_civil(bd: &BrokenDown) -> i64 {
    let year = bd.year_since_1900 as i64 + 1900;
    let m = bd.mon as i64;
    let y = if m <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + bd.mday as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe as i64 - 719_468;
    days * 86_400 + bd.hour as i64 * 3600 + bd.min as i64 * 60 + bd.sec as i64
}

impl Default for WorkBoy {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkBoy {
    pub fn new() -> Self {
        Self {
            byte_to_send: 0,
            bit_to_send: false,
            byte_being_received: 0,
            bits_received: 0,
            mode: 0,
            key: WB_NONE,
            shift_down: false,
            user_shift_down: false,
            buffer: [0; 0x15],
            buffer_index: 0,
            time_offset: 0,
        }
    }

    pub fn snapshot(&self, out: &mut Vec<u8>) {
        let mut w = crate::snapshot::Writer::new(out);
        w.u8(self.byte_to_send);
        w.bool(self.bit_to_send);
        w.u8(self.byte_being_received);
        w.u8(self.bits_received);
        w.u8(self.mode);
        w.u8(self.key);
        w.bool(self.shift_down);
        w.bool(self.user_shift_down);
        w.bytes(&self.buffer);
        w.u8(self.buffer_index);
        w.u64(self.time_offset as u64);
    }

    pub fn restore_snapshot(&mut self, r: &mut crate::snapshot::Reader) -> Option<()> {
        self.byte_to_send = r.u8()?;
        self.bit_to_send = r.bool()?;
        self.byte_being_received = r.u8()?;
        self.bits_received = r.u8()?;
        self.mode = r.u8()?;
        self.key = r.u8()?;
        self.shift_down = r.bool()?;
        self.user_shift_down = r.bool()?;
        self.buffer.copy_from_slice(r.bytes(0x15)?);
        self.buffer_index = r.u8()?;
        self.time_offset = r.u64()? as i64;
        Some(())
    }

    fn now_broken_down(&self) -> BrokenDown {
        let (unix, bd) = local_now();
        if self.time_offset == 0 {
            bd
        } else {
            civil_from_unix(unix + self.time_offset)
        }
    }

    fn fill_clock_buffer(&mut self) {
        let tm = self.now_broken_down();
        self.buffer = [0; 0x15];
        self.buffer[0] = 4;
        self.buffer[2] = bcd(tm.sec);
        self.buffer[3] = bcd(tm.min);
        self.buffer[4] = bcd(tm.hour);
        self.buffer[5] = bcd(tm.mday);
        self.buffer[6] = bcd(tm.mon) | (tm.wday << 5);
        self.buffer[0xF] = tm.year_since_1900;
    }

    fn apply_clock_buffer(&mut self) {
        let bd = BrokenDown {
            sec: unbcd(self.buffer[7]),
            min: unbcd(self.buffer[8]),
            hour: unbcd(self.buffer[9]),
            mday: unbcd(self.buffer[0xA]),
            mon: (unbcd(self.buffer[0xB] & 0x3F)).max(1),
            year_since_1900: self.buffer[0x14].wrapping_add(self.buffer[0xA] >> 6),
            wday: 0,
        };
        let target_unix = unix_from_broken_down(&bd);
        let (now_unix, _) = local_now();
        self.time_offset = target_unix - now_unix;
    }

    // bit level receive and transmit!
    pub fn serial_start(&mut self, bit_received: bool) {
        self.byte_being_received = (self.byte_being_received << 1) | bit_received as u8;
        self.bits_received += 1;
        if self.bits_received != 8 {
            return;
        }
        let received = self.byte_being_received;
        self.byte_to_send = 0;
        if self.mode != b'W' && received == b'R' {
            self.byte_to_send = b'D';
            self.key = WB_NONE;
            self.mode = b'R';
            self.buffer_index = 1;
            self.fill_clock_buffer();
        } else if self.mode != b'W' && received == b'W' {
            self.byte_to_send = b'D';
            self.key = WB_NONE;
            self.mode = b'W';
            self.buffer_index = 0;
        } else if self.mode != b'W' && (received == b'O' || self.mode == b'O') {
            self.mode = b'O';
            self.byte_to_send = self.next_key_byte();
        } else if self.mode == b'R' {
            if (self.buffer_index as usize) / 2 >= self.buffer.len() {
                self.byte_to_send = 0;
            } else {
                let byte = self.buffer[(self.buffer_index as usize) / 2];
                let nibble = if self.buffer_index & 1 != 0 {
                    byte & 0xF
                } else {
                    byte >> 4
                };
                self.byte_to_send = b"0123456789ABCDEF"[nibble as usize];
                self.buffer_index += 1;
            }
        } else if self.mode == b'W' {
            self.byte_to_send = b'D';
            if self.buffer_index < 2 {
                self.buffer_index += 1;
            } else if ((self.buffer_index - 2) as usize) < self.buffer.len() {
                self.buffer[(self.buffer_index - 2) as usize] = received;
                self.buffer_index += 1;
                if (self.buffer_index - 2) as usize == self.buffer.len() {
                    self.apply_clock_buffer();
                    self.mode = b'O';
                }
            }
        }
        self.bits_received = 0;
        self.byte_being_received = 0;
    }

    fn next_key_byte(&mut self) -> u8 {
        let mut byte = self.key;
        if byte == WB_NONE {
            return byte;
        }
        if byte & WB_REQUIRE_SHIFT != 0 {
            byte &= !WB_REQUIRE_SHIFT;
            if self.shift_down {
                self.key = WB_NONE;
                byte
            } else {
                self.shift_down = true;
                WB_SHIFT_DOWN
            }
        } else if byte & WB_FORBID_SHIFT != 0 {
            byte &= !WB_FORBID_SHIFT;
            if !self.shift_down {
                self.key = WB_NONE;
                byte
            } else {
                self.shift_down = false;
                WB_SHIFT_UP
            }
        } else {
            if byte == WB_SHIFT_DOWN {
                self.shift_down = true;
                self.user_shift_down = true;
            } else if byte == WB_SHIFT_UP {
                self.shift_down = false;
                self.user_shift_down = false;
            }
            self.key = WB_NONE;
            byte
        }
    }

    pub fn serial_end(&mut self) -> bool {
        let ret = self.bit_to_send;
        self.bit_to_send = (self.byte_to_send & 0x80) != 0;
        self.byte_to_send <<= 1;
        ret
    }

    // byte transfer protocol!
    pub fn transfer_byte(&mut self, out: u8) -> u8 {
        self.serial_start(((out >> 7) & 1) != 0);
        let mut in_byte: u8 = 0;
        for pos in 0..8 {
            let bit = self.serial_end();
            in_byte = (in_byte << 1) | bit as u8;
            if pos < 7 {
                self.serial_start(((out >> (6 - pos)) & 1) != 0);
            }
        }
        in_byte
    }

    pub fn set_key(&mut self, mut key: u8) {
        if self.user_shift_down != self.shift_down
            && (key & (WB_REQUIRE_SHIFT | WB_FORBID_SHIFT)) == 0
        {
            if self.user_shift_down {
                key |= WB_REQUIRE_SHIFT;
            } else {
                key |= WB_FORBID_SHIFT;
            }
        }
        self.key = key;
    }
}

#[cfg(windows)]
fn civil_from_unix(secs: i64) -> BrokenDown {
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (sec, min, hour) = (
        (tod % 60) as u8,
        ((tod / 60) % 60) as u8,
        ((tod / 3600) % 24) as u8,
    );
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = if m <= 2 { y + 1 } else { y };
    BrokenDown {
        sec,
        min,
        hour,
        mday: d,
        mon: m,
        year_since_1900: (year - 1900) as u8,
        wday: (days + 4).rem_euclid(7) as u8,
    }
}

fn unix_from_broken_down(bd: &BrokenDown) -> i64 {
    let year = bd.year_since_1900 as i64 + 1900;
    let m = bd.mon as i64;
    let y = if m <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + bd.mday as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe as i64 - 719_468;
    days * 86_400 + bd.hour as i64 * 3600 + bd.min as i64 * 60 + bd.sec as i64
}

pub fn key_code_for_char(ch: char) -> Option<u8> {
    let shifted = WB_REQUIRE_SHIFT;
    let forbid = WB_FORBID_SHIFT;
    Some(match ch {
        'a' => 28,
        'b' => 44,
        'c' => 42,
        'd' => 30,
        'e' => 19,
        'f' => 31,
        'g' => 32,
        'h' => 33,
        'i' => 24,
        'j' => 34,
        'k' => 35,
        'l' => 36,
        'm' => 46,
        'n' => 45,
        'o' => 25,
        'p' => 26,
        'q' => 17,
        'r' => 20,
        's' => 29,
        't' => 21,
        'u' => 23,
        'v' => 43,
        'w' => 18,
        'x' => 41,
        'y' => 22,
        'z' => 40,
        'A' => 28 | shifted,
        'B' => 44 | shifted,
        'C' => 42 | shifted,
        'D' => 30 | shifted,
        'E' => 19 | shifted,
        'F' => 31 | shifted,
        'G' => 32 | shifted,
        'H' => 33 | shifted,
        'I' => 24 | shifted,
        'J' => 34 | shifted,
        'K' => 35 | shifted,
        'L' => 36 | shifted,
        'M' => 46 | shifted,
        'N' => 45 | shifted,
        'O' => 25 | shifted,
        'P' => 26 | shifted,
        'Q' => 17 | shifted,
        'R' => 20 | shifted,
        'S' => 29 | shifted,
        'T' => 21 | shifted,
        'U' => 23 | shifted,
        'V' => 43 | shifted,
        'W' => 18 | shifted,
        'X' => 41 | shifted,
        'Y' => 22 | shifted,
        'Z' => 40 | shifted,
        '0' => 51 | shifted,
        '1' => 17 | shifted,
        '2' => 18 | shifted,
        '3' => 19 | shifted,
        '4' => 28 | shifted,
        '5' => 29 | shifted,
        '6' => 30 | shifted,
        '7' => 40 | shifted,
        '8' => 41 | shifted,
        '9' => 42 | shifted,
        '!' => 24 | shifted,
        '@' => 53 | shifted,
        '$' => 27 | forbid,
        '%' => 44 | shifted,
        '*' => 26 | shifted,
        '(' => 35 | shifted,
        ')' => 36 | shifted,
        '-' => 32 | shifted,
        '=' => 45 | shifted,
        '+' => 31 | shifted,
        ':' => 37,
        ';' => 37 | forbid,
        '\'' => 53 | forbid,
        '"' => 53 | shifted,
        '<' => 47 | shifted,
        ',' => 47 | forbid,
        '>' => 48 | shifted,
        '.' => 48 | forbid,
        '?' => 49 | shifted,
        '/' => 49 | forbid,
        '~' => 25 | shifted,
        ' ' => 52,
        _ => return None,
    })
}
