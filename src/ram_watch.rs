// ram watch tas tool!
use std::path::PathBuf;

#[derive(Clone)]
pub struct RamWatchEntry {
    pub name: String,
    pub addr: u16,
    pub size: u8,
    pub signed: bool,
    pub hex: bool,
    pub is_sep: bool,
    pub pinned: bool,
    pub val: u64,
}

impl RamWatchEntry {
    pub fn format_value(&self) -> String {
        if self.is_sep {
            return String::new();
        }
        if self.hex {
            match self.size {
                1 => format!("{:02X}", self.val & 0xFF),
                2 => format!("{:04X}", self.val & 0xFFFF),
                _ => format!("{:08X}", self.val & 0xFFFF_FFFF),
            }
        } else if self.signed {
            let v = match self.size {
                1 => (self.val as u8 as i8) as i64,
                2 => (self.val as u16 as i16) as i64,
                _ => (self.val as u32 as i32) as i64,
            };
            format!("{}", v)
        } else {
            format!("{}", self.val)
        }
    }
}

pub struct RamWatchState {
    pub entries: Vec<RamWatchEntry>,
    pub selected: Option<usize>,
    pub file_path: Option<PathBuf>,
    pub note: String,
    pub editing: bool,
    pub edit_index: Option<usize>,
    pub edit_addr: String,
    pub edit_name: String,
    pub edit_size: u8,
    pub edit_signed: bool,
    pub edit_hex: bool,
}

impl Default for RamWatchState {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            selected: None,
            file_path: None,
            note: String::new(),
            editing: false,
            edit_index: None,
            edit_addr: String::new(),
            edit_name: String::new(),
            edit_size: 1,
            edit_signed: false,
            edit_hex: false,
        }
    }
}

impl RamWatchState {
    pub fn has_pinned(&self) -> bool {
        self.entries.iter().any(|e| !e.is_sep && e.pinned)
    }

    pub fn refresh<F>(&mut self, read: F)
    where
        F: Fn(u16) -> u8,
    {
        for e in &mut self.entries {
            if e.is_sep {
                continue;
            }
            let mut v = 0u64;
            for k in 0..e.size as u16 {
                v |= (read(e.addr.wrapping_add(k)) as u64) << (8 * k);
            }
            e.val = v;
        }
    }

    pub fn add_from_search(&mut self, addr: u16, size: u8, signed: bool, hex: bool) {
        self.entries.push(RamWatchEntry {
            name: format!("Watch {:04X}", addr),
            addr,
            size,
            signed,
            hex,
            is_sep: false,
            pinned: false,
            val: 0,
        });
        self.selected = Some(self.entries.len() - 1);
        self.note = format!("Added {:04X}", addr);
    }

    pub fn start_new(&mut self) {
        self.editing = true;
        self.edit_index = None;
        self.edit_addr.clear();
        self.edit_name.clear();
        self.edit_size = 1;
        self.edit_signed = false;
        self.edit_hex = false;
    }

    pub fn start_edit(&mut self, idx: usize) {
        if let Some(e) = self.entries.get(idx) {
            if e.is_sep {
                return;
            }
            self.editing = true;
            self.edit_index = Some(idx);
            self.edit_addr = format!("{:04X}", e.addr);
            self.edit_name = e.name.clone();
            self.edit_size = e.size;
            self.edit_signed = e.signed;
            self.edit_hex = e.hex;
        }
    }

    pub fn commit_edit(&mut self) {
        let hex = self
            .edit_addr
            .trim()
            .trim_start_matches("0x")
            .trim_start_matches("0X");
        let Ok(addr) = u16::from_str_radix(hex, 16) else {
            self.note = "Invalid hex address".to_owned();
            return;
        };
        let prev_pinned = self
            .edit_index
            .and_then(|idx| self.entries.get(idx))
            .map_or(false, |e| e.pinned);
        let entry = RamWatchEntry {
            name: self.edit_name.trim().to_owned(),
            addr,
            size: self.edit_size,
            signed: self.edit_signed,
            hex: self.edit_hex,
            is_sep: false,
            pinned: prev_pinned,
            val: 0,
        };
        if let Some(idx) = self.edit_index {
            if idx < self.entries.len() {
                self.entries[idx] = entry;
                self.selected = Some(idx);
            }
        } else {
            self.entries.push(entry);
            self.selected = Some(self.entries.len() - 1);
        }
        self.editing = false;
        self.note.clear();
    }

    pub fn to_wch_text(&self) -> String {
        let mut out = String::new();
        for e in &self.entries {
            if e.is_sep {
                out.push_str(&format!("SEP\t{}\n", e.name));
            } else {
                let fmt = if e.hex {
                    'h'
                } else if e.signed {
                    's'
                } else {
                    'u'
                };
                if e.pinned {
                    out.push_str(&format!(
                        "{:04X}\t{}\t{}\t{}\tpin\n",
                        e.addr, e.size, fmt, e.name
                    ));
                } else {
                    out.push_str(&format!("{:04X}\t{}\t{}\t{}\n", e.addr, e.size, fmt, e.name));
                }
            }
        }
        out
    }

    pub fn parse_wch_text(text: &str) -> Vec<RamWatchEntry> {
        let mut out = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.first().copied() == Some("SEP") {
                out.push(RamWatchEntry {
                    name: parts.get(1).copied().unwrap_or("---").to_owned(),
                    addr: 0,
                    size: 1,
                    signed: false,
                    hex: false,
                    is_sep: true,
                    pinned: false,
                    val: 0,
                });
                continue;
            }
            if parts.len() >= 3 {
                if let Ok(addr) = u16::from_str_radix(parts[0].trim(), 16) {
                    let size = match parts[1].trim() {
                        "2" => 2,
                        "4" => 4,
                        _ => 1,
                    };
                    let fmt = parts[2].trim();
                    let hex = fmt == "h";
                    let signed = fmt == "s";
                    let name = parts.get(3).copied().unwrap_or("").to_owned();
                    let pinned = parts
                        .get(4)
                        .map_or(false, |s| s.trim().eq_ignore_ascii_case("pin") || s.trim() == "1");
                    out.push(RamWatchEntry {
                        name,
                        addr,
                        size,
                        signed,
                        hex,
                        is_sep: false,
                        pinned,
                        val: 0,
                    });
                }
            }
        }
        out
    }
}
