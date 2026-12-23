// gb printer accessory support!
#[derive(Debug, Clone)]
pub struct PrintJob {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone)]
// printer state machine!
pub struct Printer {
    stage: u8,
    pending_response: u8,
    last_byte_at: u64,
    pkt_cmd: u8,
    pkt_compression: u8,
    pkt_len: u16,
    pkt_data: Vec<u8>,
    checksum: u16,
    recv_checksum_lo: u8,
    buffer: Vec<u8>,
    checksum_error: bool,
    packet_error: bool,
    empty_data_seen: bool,
    printing: bool,
    print_polls_left: u8,
    print_done: bool,
    print_sheets: u8,
    print_margins: u8,
    print_palette: u8,
    print_exposure: u8,
    status_override: Option<u8>,
    jobs: Vec<PrintJob>,
}

const PACKET_TIMEOUT_M_CYCLES: u64 = 104_858;
const MAX_IMAGE_BYTES: usize = 0x2000;

impl Printer {
    pub fn new() -> Self {
        Self {
            stage: 0,
            pending_response: 0,
            last_byte_at: 0,
            pkt_cmd: 0,
            pkt_compression: 0,
            pkt_len: 0,
            pkt_data: Vec::new(),
            checksum: 0,
            recv_checksum_lo: 0,
            buffer: Vec::new(),
            checksum_error: false,
            packet_error: false,
            empty_data_seen: false,
            printing: false,
            print_polls_left: 0,
            print_done: false,
            print_sheets: 0,
            print_margins: 0,
            print_palette: 0xE4,
            print_exposure: 0x40,
            status_override: None,
            jobs: Vec::new(),
        }
    }

    pub fn take_jobs(&mut self) -> Vec<PrintJob> {
        std::mem::take(&mut self.jobs)
    }

    fn reset_link(&mut self) {
        self.stage = 0;
        self.pending_response = 0;
        self.pkt_data.clear();
        self.buffer.clear();
        self.checksum_error = false;
        self.packet_error = false;
        self.empty_data_seen = false;
        self.printing = false;
        self.print_done = false;
        self.status_override = None;
    }

    fn status_byte(&mut self) -> u8 {
        if let Some(s) = self.status_override.take() {
            return s;
        }
        if self.printing {
            if self.print_polls_left > 0 {
                self.print_polls_left -= 1;
                let mut s = 0x02;
                if self.buffer.len() >= 5760 {
                    s |= 0x04;
                }
                return s;
            }
            self.finish_print();
            return 0x04;
        }
        let mut s = 0u8;
        if self.checksum_error {
            s |= 0x01;
        }
        if self.packet_error {
            s |= 0x10;
        }
        if !self.buffer.is_empty() {
            s |= 0x08;
        }
        if self.buffer.len() >= 5760 {
            s |= 0x04;
        }
        if self.print_done {
            s |= 0x04;
        }
        s
    }

    fn finish_print(&mut self) {
        self.printing = false;
        self.print_done = true;
        if self.print_sheets == 0 {
            self.buffer.clear();
            return;
        }
        let top = (self.print_margins >> 4) as usize;
        let bottom = (self.print_margins & 0xF) as usize;
        let tile_rows = self.buffer.len() / 16;
        let img_rows = tile_rows / 20;
        let data_h = img_rows * 8;
        let total_h = top * 8 + data_h + bottom * 8;
        let exposure_factor = 0.75f32 + (self.print_exposure as f32 / 127.0) * 0.5;
        let mut pixels = vec![255u8; 160 * total_h];
        for ty in 0..img_rows {
            for tx in 0..20usize {
                let t = ty * 20 + tx;
                for row in 0..8usize {
                    let lo = self.buffer[t * 16 + row * 2];
                    let hi = self.buffer[t * 16 + row * 2 + 1];
                    for bit in 0..8usize {
                        let b = 7 - bit;
                        let shade = (((hi >> b) & 1) << 1) | ((lo >> b) & 1);
                        let level = (self.print_palette >> (shade * 2)) & 3;
                        let gray255 = 255 - (level as u32) * 85;
                        let gray = (gray255 as f32 * exposure_factor).clamp(0.0, 255.0) as u8;
                        let x = tx * 8 + bit;
                        let y = top * 8 + ty * 8 + row;
                        pixels[y * 160 + x] = gray;
                    }
                }
            }
        }
        for _ in 0..self.print_sheets {
            self.jobs.push(PrintJob {
                width: 160,
                height: total_h as u32,
                pixels: pixels.clone(),
            });
        }
        self.buffer.clear();
    }

    fn execute_packet(&mut self) {
        if self.checksum_error {
            return;
        }
        match self.pkt_cmd {
            1 => {
                self.buffer.clear();
                self.print_done = false;
                self.printing = false;
                self.empty_data_seen = false;
                self.packet_error = false;
            }
            2 => {
                if self.pkt_data.len() >= 4 && self.empty_data_seen {
                    self.print_sheets = self.pkt_data[0];
                    self.print_margins = self.pkt_data[1];
                    self.print_palette = self.pkt_data[2];
                    self.print_exposure = self.pkt_data[3] & 0x7F;
                    if !self.buffer.is_empty() {
                        self.status_override = Some(0x08);
                    }
                    self.printing = true;
                    self.print_polls_left = 3;
                }
            }
            4 => {
                self.empty_data_seen = self.pkt_data.is_empty();
                if self.pkt_compression == 0 {
                    for &b in &self.pkt_data {
                        if self.buffer.len() < MAX_IMAGE_BYTES {
                            self.buffer.push(b);
                        }
                    }
                } else {
                    let mut i = 0usize;
                    while i < self.pkt_data.len() {
                        let ctrl = self.pkt_data[i];
                        i += 1;
                        if ctrl & 0x80 != 0 {
                            if i >= self.pkt_data.len() {
                                break;
                            }
                            let v = self.pkt_data[i];
                            i += 1;
                            for _ in 0..((ctrl & 0x7F) as usize + 1) {
                                if self.buffer.len() < MAX_IMAGE_BYTES {
                                    self.buffer.push(v);
                                }
                            }
                        } else {
                            let count = (ctrl & 0x7F) as usize + 1;
                            for _ in 0..count {
                                if i < self.pkt_data.len() && self.buffer.len() < MAX_IMAGE_BYTES {
                                    self.buffer.push(self.pkt_data[i]);
                                    i += 1;
                                }
                            }
                        }
                    }
                }
                if !self.pkt_data.is_empty() {
                    self.print_done = false;
                }
            }
            0x0F => {}
            _ => {
                self.packet_error = true;
            }
        }
    }

    // printer link exchange!
    pub fn exchange(&mut self, byte: u8, now_m_cycles: u64) -> u8 {
        if self.stage != 0 && now_m_cycles.saturating_sub(self.last_byte_at) > PACKET_TIMEOUT_M_CYCLES {
            self.reset_link();
        }
        self.last_byte_at = now_m_cycles;
        let resp = self.pending_response;
        match self.stage {
            0 => {
                if byte == 0x88 {
                    self.stage = 1;
                }
                self.pending_response = 0x00;
            }
            1 => {
                if byte == 0x33 {
                    self.stage = 2;
                    self.checksum = 0;
                    self.checksum_error = false;
                    self.pkt_data.clear();
                } else if byte == 0x88 {
                    self.stage = 1;
                } else {
                    self.stage = 0;
                }
                self.pending_response = 0x00;
            }
            2 => {
                self.pkt_cmd = byte;
                self.checksum = self.checksum.wrapping_add(byte as u16);
                self.stage = 3;
                self.pending_response = 0x00;
            }
            3 => {
                self.pkt_compression = byte;
                self.checksum = self.checksum.wrapping_add(byte as u16);
                self.stage = 4;
                self.pending_response = 0x00;
            }
            4 => {
                self.pkt_len = byte as u16;
                self.checksum = self.checksum.wrapping_add(byte as u16);
                self.stage = 5;
                self.pending_response = 0x00;
            }
            5 => {
                self.pkt_len |= (byte as u16) << 8;
                self.checksum = self.checksum.wrapping_add(byte as u16);
                self.stage = if self.pkt_len == 0 { 7 } else { 6 };
                self.pending_response = 0x00;
            }
            6 => {
                self.pkt_data.push(byte);
                self.checksum = self.checksum.wrapping_add(byte as u16);
                if self.pkt_data.len() >= self.pkt_len as usize {
                    self.stage = 7;
                }
                self.pending_response = 0x00;
            }
            7 => {
                self.recv_checksum_lo = byte;
                self.stage = 8;
                self.pending_response = 0x00;
            }
            8 => {
                let received = (byte as u16) << 8 | self.recv_checksum_lo as u16;
                if received != self.checksum {
                    self.checksum_error = true;
                } else {
                    self.execute_packet();
                }
                self.stage = 9;
                self.pending_response = 0x81;
            }
            9 => {
                self.stage = 10;
                self.pending_response = self.status_byte();
            }
            _ => {
                self.stage = 0;
                self.pending_response = 0x00;
            }
        }
        resp
    }

    pub fn snapshot(&self, out: &mut Vec<u8>) {
        let mut w = crate::snapshot::Writer::new(out);
        w.u8(self.stage);
        w.u8(self.pending_response);
        w.u64(self.last_byte_at);
        w.u8(self.pkt_cmd);
        w.u8(self.pkt_compression);
        w.u16(self.pkt_len);
        w.u32(self.pkt_data.len() as u32);
        w.bytes(&self.pkt_data);
        w.u16(self.checksum);
        w.u8(self.recv_checksum_lo);
        w.u32(self.buffer.len() as u32);
        w.bytes(&self.buffer);
        w.bool(self.checksum_error);
        w.bool(self.packet_error);
        w.bool(self.empty_data_seen);
        w.bool(self.printing);
        w.u8(self.print_polls_left);
        w.bool(self.print_done);
        w.u8(self.print_sheets);
        w.u8(self.print_margins);
        w.u8(self.print_palette);
        w.u8(self.print_exposure);
        match self.status_override {
            Some(v) => {
                w.bool(true);
                w.u8(v);
            }
            None => w.bool(false),
        }
        w.u32(self.jobs.len() as u32);
        for job in &self.jobs {
            w.u32(job.width);
            w.u32(job.height);
            w.u32(job.pixels.len() as u32);
            w.bytes(&job.pixels);
        }
    }

    pub fn restore_snapshot(&mut self, r: &mut crate::snapshot::Reader) -> Option<()> {
        self.stage = r.u8()?;
        self.pending_response = r.u8()?;
        self.last_byte_at = r.u64()?;
        self.pkt_cmd = r.u8()?;
        self.pkt_compression = r.u8()?;
        self.pkt_len = r.u16()?;
        let data_len = r.u32()? as usize;
        self.pkt_data = r.bytes(data_len)?.to_vec();
        self.checksum = r.u16()?;
        self.recv_checksum_lo = r.u8()?;
        let buf_len = r.u32()? as usize;
        self.buffer = r.bytes(buf_len)?.to_vec();
        self.checksum_error = r.bool()?;
        self.packet_error = r.bool()?;
        self.empty_data_seen = r.bool()?;
        self.printing = r.bool()?;
        self.print_polls_left = r.u8()?;
        self.print_done = r.bool()?;
        self.print_sheets = r.u8()?;
        self.print_margins = r.u8()?;
        self.print_palette = r.u8()?;
        self.print_exposure = r.u8()?;
        self.status_override = if r.bool()? { Some(r.u8()?) } else { None };
        self.jobs.clear();
        let job_count = r.u32()?;
        for _ in 0..job_count {
            let width = r.u32()?;
            let height = r.u32()?;
            let len = r.u32()? as usize;
            let pixels = r.bytes(len)?.to_vec();
            self.jobs.push(PrintJob {
                width,
                height,
                pixels,
            });
        }
        Some(())
    }
}

impl Default for Printer {
    fn default() -> Self {
        Self::new()
    }
}
