// ram search tas tool!
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SearchDomain {
    AllRam,
    Wram,
    Sram,
    Hram,
    AllWithRom,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CompareTo {
    Previous,
    SpecificValue,
    SpecificAddress,
    Changes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CompareOp {
    Equal,
    NotEqual,
    Less,
    Greater,
    LessOrEqual,
    GreaterOrEqual,
    DiffBy,
    ModBy,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    Unsigned,
    Signed,
    Hex,
}

#[derive(Clone)]
pub struct SearchCandidate {
    pub addr: u16,
    pub prev: u32,
    pub cur: u32,
    pub changes: u32,
}

pub struct RamSearchState {
    pub domain: SearchDomain,
    pub size: u8,
    pub value_type: ValueType,
    pub aligned: bool,
    pub compare_to: CompareTo,
    pub op: CompareOp,
    pub auto_search: bool,
    pub value_text: String,
    pub param_text: String,
    pub candidates: Vec<SearchCandidate>,
    undo_stack: Vec<Vec<SearchCandidate>>,
    pub selected: Option<usize>,
    pub initialized: bool,
    pub note: String,
}

impl Default for RamSearchState {
    fn default() -> Self {
        Self {
            domain: SearchDomain::AllRam,
            size: 1,
            value_type: ValueType::Unsigned,
            aligned: true,
            compare_to: CompareTo::Previous,
            op: CompareOp::NotEqual,
            auto_search: false,
            value_text: String::new(),
            param_text: String::new(),
            candidates: Vec::new(),
            undo_stack: Vec::new(),
            selected: None,
            initialized: false,
            note: String::new(),
        }
    }
}

impl RamSearchState {
    fn domain_ranges(&self) -> Vec<(u16, u16)> {
        match self.domain {
            SearchDomain::AllRam => vec![(0xA000, 0xBFFF), (0xC000, 0xDFFF), (0xFF80, 0xFFFE)],
            SearchDomain::Wram => vec![(0xC000, 0xDFFF)],
            SearchDomain::Sram => vec![(0xA000, 0xBFFF)],
            SearchDomain::Hram => vec![(0xFF80, 0xFFFE)],
            SearchDomain::AllWithRom => vec![
                (0x0000, 0x7FFF),
                (0xA000, 0xBFFF),
                (0xC000, 0xDFFF),
                (0xFF80, 0xFFFE),
            ],
        }
    }

    fn read_value<F>(&self, addr: u16, read: &F) -> u32
    where
        F: Fn(u16) -> u8,
    {
        let mut val = 0u32;
        for i in 0..self.size as u16 {
            val |= (read(addr.wrapping_add(i)) as u32) << (8 * i);
        }
        val
    }

    fn as_i64(&self, raw: u32) -> i64 {
        if self.value_type == ValueType::Signed {
            match self.size {
                1 => (raw as i8) as i64,
                2 => (raw as i16) as i64,
                _ => (raw as i32) as i64,
            }
        } else {
            raw as i64
        }
    }

    fn parse_input(&self, text: &str) -> Option<i64> {
        let t = text.trim();
        if t.is_empty() {
            return None;
        }
        if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
            i64::from_str_radix(hex, 16).ok()
        } else if self.value_type == ValueType::Hex {
            i64::from_str_radix(t, 16).ok()
        } else {
            t.parse::<i64>().ok()
        }
    }

    pub fn format_value(&self, raw: u32) -> String {
        match self.value_type {
            ValueType::Unsigned => format!("{}", raw),
            ValueType::Signed => format!("{}", self.as_i64(raw)),
            ValueType::Hex => match self.size {
                1 => format!("{:02X}", raw & 0xFF),
                2 => format!("{:04X}", raw & 0xFFFF),
                _ => format!("{:08X}", raw),
            },
        }
    }

    pub fn reset<F>(&mut self, read: F)
    where
        F: Fn(u16) -> u8,
    {
        self.candidates.clear();
        self.undo_stack.clear();
        self.selected = None;
        let step = if self.aligned { self.size as u16 } else { 1 };
        let size_m1 = (self.size as u16).saturating_sub(1);
        for (start, end) in self.domain_ranges() {
            let mut a = start;
            while a <= end.saturating_sub(size_m1) {
                let v = self.read_value(a, &read);
                self.candidates.push(SearchCandidate {
                    addr: a,
                    prev: v,
                    cur: v,
                    changes: 0,
                });
                match a.checked_add(step) {
                    Some(next) if next > a => a = next,
                    _ => break,
                }
            }
        }
        self.initialized = true;
        self.note = format!("Reset: {} addresses", self.candidates.len());
    }

    pub fn refresh<F>(&mut self, read: F)
    where
        F: Fn(u16) -> u8,
    {
        if !self.initialized {
            self.reset(&read);
            return;
        }
        let mut updated = Vec::with_capacity(self.candidates.len());
        for mut c in std::mem::take(&mut self.candidates) {
            let v = self.read_value(c.addr, &read);
            if v != c.cur {
                c.changes = c.changes.saturating_add(1);
            }
            c.cur = v;
            updated.push(c);
        }
        self.candidates = updated;
        if self.auto_search {
            self.search(&read);
        }
    }

    pub fn search<F>(&mut self, read: F)
    where
        F: Fn(u16) -> u8,
    {
        if !self.initialized {
            self.reset(&read);
            return;
        }
        let rhs_fixed = match self.compare_to {
            CompareTo::SpecificValue => self.parse_input(&self.value_text),
            CompareTo::SpecificAddress => {
                let hex = self
                    .value_text
                    .trim()
                    .trim_start_matches("0x")
                    .trim_start_matches("0X");
                u16::from_str_radix(hex, 16)
                    .ok()
                    .map(|addr| self.as_i64(self.read_value(addr, &read)))
            }
            CompareTo::Changes => self.parse_input(&self.value_text),
            CompareTo::Previous => None,
        };
        if matches!(
            self.compare_to,
            CompareTo::SpecificValue | CompareTo::SpecificAddress | CompareTo::Changes
        ) && rhs_fixed.is_none()
        {
            self.note = "Invalid comparison value".to_owned();
            return;
        }
        let param = if matches!(self.op, CompareOp::DiffBy | CompareOp::ModBy) {
            match self.parse_input(&self.param_text) {
                Some(p) => p,
                None => {
                    self.note = "Invalid parameter".to_owned();
                    return;
                }
            }
        } else {
            0
        };

        self.undo_stack.push(self.candidates.clone());
        if self.undo_stack.len() > 20 {
            self.undo_stack.remove(0);
        }

        let mut kept = Vec::new();
        for mut c in std::mem::take(&mut self.candidates) {
            let cur_v = self.read_value(c.addr, &read);
            let lhs = match self.compare_to {
                CompareTo::Changes => c.changes as i64,
                _ => self.as_i64(cur_v),
            };
            let rhs = match self.compare_to {
                CompareTo::Previous => self.as_i64(c.prev),
                _ => rhs_fixed.unwrap_or(0),
            };
            let matched = match self.op {
                CompareOp::Equal => lhs == rhs,
                CompareOp::NotEqual => lhs != rhs,
                CompareOp::Less => lhs < rhs,
                CompareOp::Greater => lhs > rhs,
                CompareOp::LessOrEqual => lhs <= rhs,
                CompareOp::GreaterOrEqual => lhs >= rhs,
                CompareOp::DiffBy => (lhs - rhs).abs() == param,
                CompareOp::ModBy => param != 0 && (lhs - rhs) % param == 0,
            };
            if matched {
                c.prev = cur_v;
                c.cur = cur_v;
                kept.push(c);
            }
        }
        self.candidates = kept;
        self.selected = None;
        self.note = format!("{} results", self.candidates.len());
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.candidates = prev;
            self.selected = None;
            self.note = format!("Undo: {} results", self.candidates.len());
        }
    }

    pub fn eliminate_selected(&mut self) {
        if let Some(idx) = self.selected {
            if idx < self.candidates.len() {
                self.undo_stack.push(self.candidates.clone());
                if self.undo_stack.len() > 20 {
                    self.undo_stack.remove(0);
                }
                self.candidates.remove(idx);
                if self.candidates.is_empty() {
                    self.selected = None;
                } else if idx >= self.candidates.len() {
                    self.selected = Some(self.candidates.len() - 1);
                }
            }
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }
}
