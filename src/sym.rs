// symbol table support for disassembly!!
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Default)]
pub struct SymTable {
    by_bank_addr: HashMap<(u16, u16), String>,
    by_addr: HashMap<u16, String>,
    by_name: HashMap<String, (Option<u16>, u16)>,
    pub path: Option<PathBuf>,
}

impl SymTable {
    pub fn is_empty(&self) -> bool {
        self.by_bank_addr.is_empty() && self.by_addr.is_empty()
    }

    pub fn len(&self) -> usize {
        self.by_bank_addr.len().max(self.by_addr.len())
    }

    pub fn clear(&mut self) {
        self.by_bank_addr.clear();
        self.by_addr.clear();
        self.by_name.clear();
        self.path = None;
    }

    pub fn parse(text: &str) -> Self {
        let mut table = Self::default();
        let mut in_labels_section = true;

        for raw_line in text.lines() {
            let line = raw_line.split(';').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                let sec = line[1..line.len() - 1].trim().to_ascii_lowercase();
                in_labels_section = sec == "labels";
                continue;
            }
            if !in_labels_section {
                continue;
            }
            let mut parts = line.split_whitespace();
            let Some(loc) = parts.next() else {
                continue;
            };
            let Some(name) = parts.next() else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            if let Some((bank_str, addr_str)) = loc.split_once(':') {
                if let (Ok(bank), Ok(addr)) = (
                    u16::from_str_radix(bank_str.trim(), 16),
                    u16::from_str_radix(addr_str.trim(), 16),
                ) {
                    table.by_bank_addr.insert((bank, addr), name.to_owned());
                    table.by_addr.entry(addr).or_insert_with(|| name.to_owned());
                    table
                        .by_name
                        .entry(name.to_owned())
                        .or_insert((Some(bank), addr));
                }
            } else if let Ok(addr) = u16::from_str_radix(loc.trim(), 16) {
                table.by_addr.insert(addr, name.to_owned());
                table
                    .by_name
                    .entry(name.to_owned())
                    .or_insert((None, addr));
            }
        }
        table
    }

    pub fn active_bank(
        addr: u16,
        rom_bank: usize,
        vram_bank: u8,
        wram_bank: u8,
        sram_bank: usize,
    ) -> u16 {
        match addr {
            0x0000..=0x3FFF => 0,
            0x4000..=0x7FFF => rom_bank as u16,
            0x8000..=0x9FFF => vram_bank as u16,
            0xA000..=0xBFFF => sram_bank as u16,
            0xC000..=0xCFFF => 0,
            0xD000..=0xDFFF => wram_bank as u16,
            0xE000..=0xFFFF => 0,
        }
    }

    pub fn lookup(
        &self,
        addr: u16,
        rom_bank: usize,
        vram_bank: u8,
        wram_bank: u8,
        sram_bank: usize,
    ) -> Option<&str> {
        if self.is_empty() {
            return None;
        }
        let bank = Self::active_bank(addr, rom_bank, vram_bank, wram_bank, sram_bank);
        if let Some(name) = self.by_bank_addr.get(&(bank, addr)) {
            return Some(name.as_str());
        }
        self.by_addr.get(&addr).map(String::as_str)
    }

    pub fn resolve_input(&self, input: &str) -> Option<u16> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return None;
        }
        let hex_candidate = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
            .or_else(|| trimmed.strip_prefix('$'));
        if let Some(h) = hex_candidate {
            return u16::from_str_radix(h, 16).ok();
        }
        if let Some(&(_, addr)) = self.by_name.get(trimmed) {
            return Some(addr);
        }
        u16::from_str_radix(trimmed, 16).ok()
    }

    pub fn annotate_disasm(
        &self,
        text: &str,
        rom_bank: usize,
        vram_bank: u8,
        wram_bank: u8,
        sram_bank: usize,
    ) -> String {
        if self.is_empty() || !text.contains('$') {
            return text.to_owned();
        }
        let bytes = text.as_bytes();
        let mut out = String::with_capacity(text.len() + 16);
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'$' && i + 5 <= bytes.len() {
                if let Ok(slice) = std::str::from_utf8(&bytes[i + 1..i + 5]) {
                    if slice.bytes().all(|b| b.is_ascii_hexdigit()) {
                        let next_is_hex = bytes
                            .get(i + 5)
                            .map_or(false, |b| b.is_ascii_hexdigit());
                        if !next_is_hex {
                            if let Ok(addr) = u16::from_str_radix(slice, 16) {
                                if let Some(name) =
                                    self.lookup(addr, rom_bank, vram_bank, wram_bank, sram_bank)
                                {
                                    out.push_str(name);
                                    out.push_str(" ($");
                                    out.push_str(slice);
                                    out.push(')');
                                    i += 5;
                                    continue;
                                }
                            }
                        }
                    }
                }
            }
            out.push(bytes[i] as char);
            i += 1;
        }
        out
    }
}
