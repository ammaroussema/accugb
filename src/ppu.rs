// the ppu of the gb and its variants! roughly accurate, but not to hardware dot level timing!
pub const SCREEN_WIDTH: usize = 160;
pub const SCREEN_HEIGHT: usize = 144;
const DOTS_PER_LINE: u16 = 456;
const MODE2_LENGTH: u16 = 80;
const VISIBLE_LINES: u8 = 144;
const TOTAL_LINES: u8 = 154;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PpuMode {
    HBlank = 0,
    VBlank = 1,
    OamScan = 2,
    PixelTransfer = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// fetcher state machine!
enum FetcherState {
    GetTileT1 = 0,
    GetTileT2 = 1,
    GetTileDataLowerT1 = 2,
    GetTileDataLowerT2 = 3,
    GetTileDataHighT1 = 4,
    GetTileDataHighT2 = 5,
    Push = 6,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ObjFetchState {
    Idle = 0,
    WaitFetcher = 1,
    WaitExtra = 2,
    ReadOam = 3,
    ReadLow = 4,
    ReadHigh = 5,
}

#[derive(Debug, Clone, Copy, Default)]
struct VisibleObj {
    oam_index: u8,
    x: u8,
    y: u8,
}

#[derive(Debug, Clone, Copy, Default)]
struct BgPixel {
    color_id: u8,
    palette: u8,
    bg_priority: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct ObjPixel {
    color_id: u8,
    palette: u8,
    priority: u8,
    bg_priority: bool,
    use_obp1: bool,
}

#[derive(Debug, Clone)]
struct PixelFifo<T: Copy + Default, const N: usize> {
    buf: [T; N],
    head: usize,
    len: usize,
}

impl<T: Copy + Default, const N: usize> PixelFifo<T, N> {
    fn new() -> Self {
        Self {
            buf: [T::default(); N],
            head: 0,
            len: 0,
        }
    }

    fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    fn len(&self) -> usize {
        self.len
    }

    fn push(&mut self, val: T) {
        if self.len < N {
            let idx = (self.head + self.len) % N;
            self.buf[idx] = val;
            self.len += 1;
        }
    }

    fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let val = self.buf[self.head];
        self.head = (self.head + 1) % N;
        self.len -= 1;
        Some(val)
    }

    fn get_mut(&mut self, offset: usize) -> Option<&mut T> {
        if offset >= self.len {
            return None;
        }
        let idx = (self.head + offset) % N;
        Some(&mut self.buf[idx])
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PpuTickResult {
    pub vblank_irq: bool,
    pub stat_irq: bool,
    pub vram_accessible: bool,
    pub oam_accessible: bool,
    pub frame_ready: bool,
}

#[derive(Debug, Clone)]
// ppu registers and state machine!
pub struct Ppu {
    lcdc: u8,
    stat: u8,
    scy: u8,
    scx: u8,
    ly: u8,
    lyc: u8,
    bgp: u8,
    obp0: u8,
    obp1: u8,
    wy: u8,
    wx: u8,

    mode: PpuMode,
    display_state: u8,
    state_wait: u16,
    cycles_for_line: u16,
    current_line: u8,
    oam_search_index: u8,

    mode_for_interrupt: i8,
    debug_disable_bg: bool,
    debug_disable_obj: bool,
    ly_for_comparison: i16,
    lyc_interrupt_line: bool,
    stat_lyc_bit: bool,
    stat_interrupt_line: bool,
    oam_read_blocked: bool,
    oam_write_blocked: bool,
    vram_read_blocked: bool,
    vram_write_blocked: bool,
    cgb_palettes_blocked: bool,
    accessed_oam_row: i16,
    delayed_glitch_hblank_interrupt: bool,
    wx_166_interrupt_glitch: bool,
    first_frame_after_lcd_on: bool,

    window_y: i16,
    wy_triggered: bool,
    wx_triggered: bool,
    wy_check_scheduled: bool,
    wy_check_modulo: u8,
    wy_just_checked: bool,
    window_tile_x: u8,
    window_is_being_fetched: bool,
    disable_window_pixel_insertion_glitch: bool,
    insert_bg_pixel: bool,
    wx_just_changed: bool,
    cgb_wx_glitch: bool,

    lcd_x: u8,
    position_in_line: u8,
    line_has_fractional_scrolling: bool,
    fetcher_state: FetcherState,
    last_tile_index_address: u16,
    last_tile_data_address: u16,
    fetcher_y: u8,
    current_tile: u8,
    current_tile_attributes: u8,
    current_tile_data: [u8; 2],
    tile_sel_glitch: bool,
    data_for_sel_glitch: u8,
    last_tileset: bool,

    visible_objs: [VisibleObj; 10],
    n_visible_objs: usize,
    orig_n_visible_objs: usize,
    obj_fetch_state: ObjFetchState,
    obj_fetch_wait: u8,
    during_object_fetch: bool,
    object_fetch_aborted: bool,
    mode2_y_bus: u8,
    mode2_x_bus: u8,
    object_flags: u8,
    object_low_line_address: u16,
    object_tile_data: [u8; 2],
    held_pair: (u8, u8),

    bg_fifo: PixelFifo<BgPixel, 8>,
    oam_fifo: PixelFifo<ObjPixel, 8>,

    framebuffer: Box<[u8; SCREEN_WIDTH * SCREEN_HEIGHT]>,
    cgb: bool,
    cgb_console: bool,
    cgb0: bool,
    cgb_revision: u8,
    compat: bool,
    opri: u8,
    vram_bank: u8,
    bg_palettes: [u8; 64],
    obj_palettes: [u8; 64],
    bg_palette_index: std::cell::Cell<u8>,
    bg_palette_autoinc: bool,
    obj_palette_index: std::cell::Cell<u8>,
    obj_palette_autoinc: bool,
    framebuffer_rgb: Box<[u16; SCREEN_WIDTH * SCREEN_HEIGHT]>,

    double_speed: bool,
    dma_active: bool,
    stopped: bool,
}

impl Default for Ppu {
    fn default() -> Self {
        Self::new()
    }
}

impl Ppu {
    pub fn new() -> Self {
        Self {
            lcdc: 0x91,
            stat: 0x85,
            scy: 0,
            scx: 0,
            ly: 0,
            lyc: 0,
            bgp: 0xFC,
            obp0: 0xFF,
            obp1: 0xFF,
            wy: 0,
            wx: 0,
            mode: PpuMode::OamScan,
            display_state: 8,
            state_wait: 2,
            cycles_for_line: 4,
            current_line: 0,
            oam_search_index: 0,
            mode_for_interrupt: -1,
            debug_disable_bg: false,
            debug_disable_obj: false,
            ly_for_comparison: 0,
            lyc_interrupt_line: true,
            stat_lyc_bit: true,
            stat_interrupt_line: false,
            oam_read_blocked: true,
            oam_write_blocked: true,
            vram_read_blocked: false,
            vram_write_blocked: false,
            cgb_palettes_blocked: false,
            accessed_oam_row: -1,
            delayed_glitch_hblank_interrupt: false,
            wx_166_interrupt_glitch: false,
            first_frame_after_lcd_on: false,
            window_y: -1,
            wy_triggered: false,
            wx_triggered: false,
            wy_check_scheduled: false,
            wy_check_modulo: 0,
            wy_just_checked: false,
            window_tile_x: 0,
            window_is_being_fetched: false,
            disable_window_pixel_insertion_glitch: false,
            insert_bg_pixel: false,
            wx_just_changed: false,
            cgb_wx_glitch: false,
            lcd_x: 0,
            position_in_line: 0xF0,
            line_has_fractional_scrolling: false,
            fetcher_state: FetcherState::GetTileT1,
            last_tile_index_address: 0,
            last_tile_data_address: 0,
            fetcher_y: 0,
            current_tile: 0,
            current_tile_attributes: 0,
            current_tile_data: [0; 2],
            tile_sel_glitch: false,
            data_for_sel_glitch: 0,
            last_tileset: false,
            visible_objs: [VisibleObj::default(); 10],
            n_visible_objs: 0,
            orig_n_visible_objs: 0,
            obj_fetch_state: ObjFetchState::Idle,
            obj_fetch_wait: 0,
            during_object_fetch: false,
            object_fetch_aborted: false,
            mode2_y_bus: 0,
            mode2_x_bus: 0,
            object_flags: 0,
            object_low_line_address: 0,
            object_tile_data: [0; 2],
            held_pair: (0, 0),
            bg_fifo: PixelFifo::new(),
            oam_fifo: PixelFifo::new(),
            framebuffer: Box::new([0; SCREEN_WIDTH * SCREEN_HEIGHT]),
            cgb: false,
            cgb_console: false,
            cgb0: false,
            cgb_revision: 5,
            compat: false,
            opri: 0,
            vram_bank: 0,
            bg_palettes: [0; 64],
            obj_palettes: [0; 64],
            bg_palette_index: std::cell::Cell::new(0),
            bg_palette_autoinc: false,
            obj_palette_index: std::cell::Cell::new(0),
            obj_palette_autoinc: false,
            framebuffer_rgb: Box::new([0; SCREEN_WIDTH * SCREEN_HEIGHT]),
            double_speed: false,
            dma_active: false,
            stopped: false,
        }
    }

    pub fn new_boot(cgb_console: bool) -> Self {
        let mut ppu = Self::new();
        ppu.lcdc = 0;
        ppu.stat = 0x80;
        ppu.scy = 0;
        ppu.scx = 0;
        ppu.ly = 0;
        ppu.lyc = 0;
        ppu.bgp = if cgb_console { 0 } else { 0xFC };
        ppu.obp0 = if cgb_console { 0 } else { 0xFF };
        ppu.obp1 = if cgb_console { 0 } else { 0xFF };
        ppu.wy = 0;
        ppu.wx = 0;
        ppu.mode = PpuMode::HBlank;
        ppu.display_state = 0;
        ppu.state_wait = 0;
        ppu.cycles_for_line = 0;
        ppu.oam_read_blocked = false;
        ppu.oam_write_blocked = false;
        ppu.lyc_interrupt_line = false;
        ppu.stat_lyc_bit = false;
        ppu.vram_bank = 0;
        if cgb_console {
            ppu.cgb = true;
            ppu.cgb_console = true;
            ppu.bg_palettes = [0; 64];
            ppu.obj_palettes = [0; 64];
        }
        ppu
    }

    pub fn set_cgb_mode(&mut self, cgb: bool, compat: bool) {
        self.cgb = cgb;
        self.compat = compat;
    }

    pub fn new_cgb() -> Self {
        let mut ppu = Self::new();
        ppu.cgb = true;
        ppu.cgb_console = true;
        ppu.obp0 = 0x00;
        ppu.obp1 = 0x00;
        ppu.bg_palettes = [0xFF; 64];
        ppu.obj_palettes = [0xFF; 64];
        ppu.obj_palettes[0] = 0x00;
        ppu.bg_palette_index = std::cell::Cell::new(0);
        ppu.bg_palette_autoinc = true;
        ppu.obj_palette_index = std::cell::Cell::new(1);
        ppu.obj_palette_autoinc = true;
        ppu
    }

    pub fn new_cgb_compat_post_boot(palettes: [[u8; 8]; 3]) -> Self {
        let mut ppu = Self::new();
        ppu.cgb_console = true;
        ppu.compat = true;
        ppu.opri = 1;
        ppu.obp0 = 0x00;
        ppu.obp1 = 0x00;
        ppu.bg_palettes = [0xFF; 64];
        ppu.bg_palettes[0..8].copy_from_slice(&palettes[2]);
        ppu.obj_palettes = [0xFF; 64];
        ppu.obj_palettes[0..8].copy_from_slice(&palettes[0]);
        ppu.obj_palettes[8..16].copy_from_slice(&palettes[1]);
        ppu.bg_palette_index = std::cell::Cell::new(8);
        ppu.bg_palette_autoinc = true;
        ppu.obj_palette_index = std::cell::Cell::new(16);
        ppu.obj_palette_autoinc = true;
        ppu
    }

    pub fn snapshot(&self, out: &mut Vec<u8>) {
        let mut w = crate::snapshot::Writer::new(out);
        w.u8(self.lcdc);
        w.u8(self.stat);
        w.u8(self.scy);
        w.u8(self.scx);
        w.u8(self.ly);
        w.u8(self.lyc);
        w.u8(self.bgp);
        w.u8(self.obp0);
        w.u8(self.obp1);
        w.u8(self.wy);
        w.u8(self.wx);
        w.u8(match self.mode {
            PpuMode::HBlank => 0,
            PpuMode::VBlank => 1,
            PpuMode::OamScan => 2,
            PpuMode::PixelTransfer => 3,
        });
        w.u8(self.display_state);
        w.u16(self.state_wait);
        w.u16(self.cycles_for_line);
        w.u8(self.current_line);
        w.u8(self.oam_search_index);
        w.u8(self.mode_for_interrupt as u8);
        w.i16(self.ly_for_comparison);
        w.bool(self.lyc_interrupt_line);
        w.bool(self.stat_lyc_bit);
        w.bool(self.stat_interrupt_line);
        w.bool(self.oam_read_blocked);
        w.bool(self.oam_write_blocked);
        w.bool(self.vram_read_blocked);
        w.bool(self.vram_write_blocked);
        w.bool(self.cgb_palettes_blocked);
        w.i16(self.accessed_oam_row);
        w.bool(self.delayed_glitch_hblank_interrupt);
        w.bool(self.wx_166_interrupt_glitch);
        w.bool(self.first_frame_after_lcd_on);
        w.i16(self.window_y);
        w.bool(self.wy_triggered);
        w.bool(self.wx_triggered);
        w.bool(self.wy_check_scheduled);
        w.u8(self.wy_check_modulo);
        w.bool(self.wy_just_checked);
        w.u8(self.window_tile_x);
        w.bool(self.window_is_being_fetched);
        w.bool(self.disable_window_pixel_insertion_glitch);
        w.bool(self.insert_bg_pixel);
        w.bool(self.wx_just_changed);
        w.bool(self.cgb_wx_glitch);
        w.u8(self.lcd_x);
        w.u8(self.position_in_line);
        w.bool(self.line_has_fractional_scrolling);
        w.u8(self.fetcher_state as u8);
        w.u16(self.last_tile_index_address);
        w.u16(self.last_tile_data_address);
        w.u8(self.fetcher_y);
        w.u8(self.current_tile);
        w.u8(self.current_tile_attributes);
        w.u8(self.current_tile_data[0]);
        w.u8(self.current_tile_data[1]);
        w.bool(self.tile_sel_glitch);
        w.u8(self.data_for_sel_glitch);
        w.bool(self.last_tileset);
        w.u8(self.n_visible_objs as u8);
        w.u8(self.orig_n_visible_objs as u8);
        for i in 0..10 {
            w.u8(self.visible_objs[i].oam_index);
            w.u8(self.visible_objs[i].x);
            w.u8(self.visible_objs[i].y);
        }
        w.u8(self.obj_fetch_state as u8);
        w.u8(self.obj_fetch_wait);
        w.bool(self.during_object_fetch);
        w.bool(self.object_fetch_aborted);
        w.u8(self.mode2_y_bus);
        w.u8(self.mode2_x_bus);
        w.u8(self.object_flags);
        w.u16(self.object_low_line_address);
        w.u8(self.object_tile_data[0]);
        w.u8(self.object_tile_data[1]);
        w.u8(self.held_pair.0);
        w.u8(self.held_pair.1);
        w.bool(self.cgb);
        w.bool(self.cgb_console);
        w.bool(self.cgb0);
        w.u8(self.cgb_revision);
        w.bool(self.compat);
        w.u8(self.opri);
        w.u8(self.vram_bank);
        w.bool(self.stopped);
        w.bytes(&self.bg_palettes);
        w.bytes(&self.obj_palettes);
        w.u8(self.bg_palette_index.get());
        w.bool(self.bg_palette_autoinc);
        w.u8(self.obj_palette_index.get());
        w.bool(self.obj_palette_autoinc);
        w.bytes(self.framebuffer.as_ref());
        for &px in self.framebuffer_rgb.iter() {
            w.u16(px);
        }
        w.bool(self.debug_disable_bg);
        w.bool(self.debug_disable_obj);
    }

    pub fn restore_snapshot(&mut self, r: &mut crate::snapshot::Reader) -> Option<()> {
        self.lcdc = r.u8()?;
        self.stat = r.u8()?;
        self.scy = r.u8()?;
        self.scx = r.u8()?;
        self.ly = r.u8()?;
        self.lyc = r.u8()?;
        self.bgp = r.u8()?;
        self.obp0 = r.u8()?;
        self.obp1 = r.u8()?;
        self.wy = r.u8()?;
        self.wx = r.u8()?;
        self.mode = match r.u8()? {
            0 => PpuMode::HBlank,
            1 => PpuMode::VBlank,
            2 => PpuMode::OamScan,
            3 => PpuMode::PixelTransfer,
            _ => return None,
        };
        self.display_state = r.u8()?;
        self.state_wait = r.u16()?;
        self.cycles_for_line = r.u16()?;
        self.current_line = r.u8()?;
        self.oam_search_index = r.u8()?;
        self.mode_for_interrupt = r.u8()? as i8;
        self.ly_for_comparison = r.i16()?;
        self.lyc_interrupt_line = r.bool()?;
        self.stat_lyc_bit = r.bool()?;
        self.stat_interrupt_line = r.bool()?;
        self.oam_read_blocked = r.bool()?;
        self.oam_write_blocked = r.bool()?;
        self.vram_read_blocked = r.bool()?;
        self.vram_write_blocked = r.bool()?;
        self.cgb_palettes_blocked = r.bool()?;
        self.accessed_oam_row = r.i16()?;
        self.delayed_glitch_hblank_interrupt = r.bool()?;
        self.wx_166_interrupt_glitch = r.bool()?;
        self.first_frame_after_lcd_on = r.bool()?;
        self.window_y = r.i16()?;
        self.wy_triggered = r.bool()?;
        self.wx_triggered = r.bool()?;
        self.wy_check_scheduled = r.bool()?;
        self.wy_check_modulo = r.u8()?;
        self.wy_just_checked = r.bool()?;
        self.window_tile_x = r.u8()?;
        self.window_is_being_fetched = r.bool()?;
        self.disable_window_pixel_insertion_glitch = r.bool()?;
        self.insert_bg_pixel = r.bool()?;
        self.wx_just_changed = r.bool()?;
        self.cgb_wx_glitch = r.bool()?;
        self.lcd_x = r.u8()?;
        self.position_in_line = r.u8()?;
        self.line_has_fractional_scrolling = r.bool()?;
        self.fetcher_state = match r.u8()? {
            0 => FetcherState::GetTileT1,
            1 => FetcherState::GetTileT2,
            2 => FetcherState::GetTileDataLowerT1,
            3 => FetcherState::GetTileDataLowerT2,
            4 => FetcherState::GetTileDataHighT1,
            5 => FetcherState::GetTileDataHighT2,
            _ => FetcherState::Push,
        };
        self.last_tile_index_address = r.u16()?;
        self.last_tile_data_address = r.u16()?;
        self.fetcher_y = r.u8()?;
        self.current_tile = r.u8()?;
        self.current_tile_attributes = r.u8()?;
        self.current_tile_data[0] = r.u8()?;
        self.current_tile_data[1] = r.u8()?;
        self.tile_sel_glitch = r.bool()?;
        self.data_for_sel_glitch = r.u8()?;
        self.last_tileset = r.bool()?;
        self.n_visible_objs = (r.u8()? as usize).min(10);
        self.orig_n_visible_objs = (r.u8()? as usize).min(10);
        for i in 0..10 {
            self.visible_objs[i] = VisibleObj {
                oam_index: r.u8()?,
                x: r.u8()?,
                y: r.u8()?,
            };
        }
        self.obj_fetch_state = match r.u8()? {
            0 => ObjFetchState::Idle,
            1 => ObjFetchState::WaitFetcher,
            2 => ObjFetchState::WaitExtra,
            3 => ObjFetchState::ReadOam,
            4 => ObjFetchState::ReadLow,
            _ => ObjFetchState::ReadHigh,
        };
        self.obj_fetch_wait = r.u8()?;
        self.during_object_fetch = r.bool()?;
        self.object_fetch_aborted = r.bool()?;
        self.mode2_y_bus = r.u8()?;
        self.mode2_x_bus = r.u8()?;
        self.object_flags = r.u8()?;
        self.object_low_line_address = r.u16()?;
        self.object_tile_data[0] = r.u8()?;
        self.object_tile_data[1] = r.u8()?;
        self.held_pair = (r.u8()?, r.u8()?);
        self.cgb = r.bool()?;
        self.cgb_console = r.bool()?;
        self.cgb0 = r.bool()?;
        self.cgb_revision = r.u8()?;
        self.compat = r.bool()?;
        self.opri = r.u8()?;
        self.vram_bank = r.u8()?;
        self.stopped = r.bool()?;
        self.bg_palettes.copy_from_slice(r.bytes(64)?);
        self.obj_palettes.copy_from_slice(r.bytes(64)?);
        self.bg_palette_index.set(r.u8()?);
        self.bg_palette_autoinc = r.bool()?;
        self.obj_palette_index.set(r.u8()?);
        self.obj_palette_autoinc = r.bool()?;
        self.framebuffer.copy_from_slice(r.bytes(SCREEN_WIDTH * SCREEN_HEIGHT)?);
        for px in self.framebuffer_rgb.iter_mut() {
            *px = r.u16()?;
        }
        self.debug_disable_bg = r.bool().unwrap_or(false);
        self.debug_disable_obj = r.bool().unwrap_or(false);
        Some(())
    }

    pub fn set_debug_disable_bg(&mut self, v: bool) {
        self.debug_disable_bg = v;
    }

    pub fn set_debug_disable_obj(&mut self, v: bool) {
        self.debug_disable_obj = v;
    }

    pub fn debug_layers(&self) -> (bool, bool) {
        (self.debug_disable_bg, self.debug_disable_obj)
    }

    pub fn opri(&self) -> u8 {
        self.opri
    }

    pub fn set_opri(&mut self, val: u8) {
        self.opri = val & 0x01;
    }

    fn dmg_obj_priority(&self) -> bool {
        !self.cgb_console || self.opri == 1
    }

    pub fn is_cgb(&self) -> bool {
        self.cgb
    }

    pub fn set_phase(&mut self, ly: u8, dot: u16) {
        self.ly = ly;
        self.current_line = ly;
        self.ly_for_comparison = ly as i16;
        self.cycles_for_line = dot;
        if ly >= VISIBLE_LINES {
            self.mode = PpuMode::VBlank;
            self.mode_for_interrupt = 1;
            self.display_state = 13;
            self.state_wait = DOTS_PER_LINE.saturating_sub(dot.max(5));
        } else if dot < 84 {
            self.mode = PpuMode::OamScan;
            self.mode_for_interrupt = -1;
            self.display_state = 8;
            let scanned = (dot.saturating_sub(4) / 2).min(39) as u8;
            self.oam_search_index = scanned;
            self.state_wait = 2;
        } else {
            self.mode = PpuMode::HBlank;
            self.mode_for_interrupt = 0;
            self.display_state = 11;
            self.state_wait = DOTS_PER_LINE.saturating_sub(dot);
        }
    }

    pub fn note_tile_sel_glitch(&mut self) {
        self.tile_sel_glitch = true;
    }

    pub fn vram_bank(&self) -> u8 {
        self.vram_bank
    }

    pub fn ly(&self) -> u8 {
        self.ly
    }

    pub fn dot(&self) -> u16 {
        self.cycles_for_line
    }

    pub fn cgb_palette_colors(&self, obj: bool) -> [u16; 16] {
        let src = if obj { &self.obj_palettes } else { &self.bg_palettes };
        let mut out = [0u16; 16];
        for i in 0..16 {
            out[i] = u16::from_le_bytes([src[i * 2], src[i * 2 + 1]]);
        }
        out
    }

    pub fn cgb_palette_bytes(&self, obj: bool) -> [u8; 64] {
        if obj {
            self.obj_palettes
        } else {
            self.bg_palettes
        }
    }

    pub fn load_cgb_palettes(&mut self, bg: &[u8], obj: &[u8]) {
        self.bg_palettes.fill(0);
        self.obj_palettes.fill(0);
        let n = bg.len().min(64);
        self.bg_palettes[..n].copy_from_slice(&bg[..n]);
        let n = obj.len().min(64);
        self.obj_palettes[..n].copy_from_slice(&obj[..n]);
    }

    pub fn position_in_line(&self) -> i16 {
        self.position_in_line as i8 as i16
    }

    pub fn window_is_being_fetched(&self) -> bool {
        self.window_is_being_fetched
    }

    pub fn set_wx_just_changed(&mut self, v: bool) {
        self.wx_just_changed = v;
    }

    pub fn set_tile_sel_glitch(&mut self, v: bool) {
        self.tile_sel_glitch = v;
    }

    pub fn set_disable_window_pixel_insertion_glitch(&mut self, v: bool) {
        self.disable_window_pixel_insertion_glitch = v;
    }

    pub fn set_cgb0(&mut self, cgb0: bool) {
        self.cgb0 = cgb0;
        self.cgb_revision = if cgb0 { 3 } else { 5 };
    }

    pub fn set_cgb_revision(&mut self, revision: u8) {
        self.cgb_revision = revision;
        self.cgb0 = revision <= 3;
    }

    pub fn set_stopped(&mut self, stopped: bool) {
        self.stopped = stopped;
    }

    fn fetch_vram(&self, vram: &[u8; 0x4000], addr: u16) -> u8 {
        if self.stopped {
            0
        } else {
            vram[addr as usize]
        }
    }

    pub fn framebuffer_rgb(&self) -> &[u16; SCREEN_WIDTH * SCREEN_HEIGHT] {
        &self.framebuffer_rgb
    }

    pub fn mode(&self) -> PpuMode {
        if !self.is_lcd_enabled() {
            PpuMode::HBlank
        } else if self.dma_active && self.mode == PpuMode::OamScan {
            PpuMode::HBlank
        } else {
            self.mode
        }
    }

    pub fn framebuffer(&self) -> &[u8; SCREEN_WIDTH * SCREEN_HEIGHT] {
        &self.framebuffer
    }

    pub fn framebuffer_mut(&mut self) -> &mut [u8; SCREEN_WIDTH * SCREEN_HEIGHT] {
        &mut self.framebuffer
    }

    pub fn framebuffer_rgb_mut(&mut self) -> &mut [u16; SCREEN_WIDTH * SCREEN_HEIGHT] {
        &mut self.framebuffer_rgb
    }

    pub fn blank_display(&mut self) {
        self.framebuffer.fill(0);
        self.framebuffer_rgb.fill(0);
    }

    pub fn is_lcd_enabled(&self) -> bool {
        self.lcdc & 0x80 != 0
    }

    pub fn display_state(&self) -> u8 {
        self.display_state
    }

    pub fn vram_write_blocked(&self) -> bool {
        self.vram_write_blocked
    }

    pub fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF40 => self.lcdc,
            0xFF41 => {
                let lyc_bit = if self.stat_lyc_bit { 0x04 } else { 0x00 };
                let mode_bits = if self.dma_active && self.mode == PpuMode::OamScan {
                    0
                } else {
                    self.mode() as u8
                };
                (self.stat & 0x78) | lyc_bit | mode_bits | 0x80
            }
            0xFF42 => self.scy,
            0xFF43 => self.scx,
            0xFF44 => self.ly,
            0xFF45 => self.lyc,
            0xFF47 => self.bgp,
            0xFF48 => self.obp0,
            0xFF49 => self.obp1,
            0xFF4A => self.wy,
            0xFF4B => self.wx,
            0xFF4F => self.vram_bank | 0xFE,
            0xFF68 => {
                self.bg_palette_index.get()
                    | if self.bg_palette_autoinc { 0x80 } else { 0 }
                    | 0x40
            }
            0xFF69 => {
                if self.cgb_palettes_blocked {
                    0xFF
                } else {
                    self.bg_palettes[self.bg_palette_index.get() as usize]
                }
            }
            0xFF6A => {
                self.obj_palette_index.get()
                    | if self.obj_palette_autoinc { 0x80 } else { 0 }
                    | 0x40
            }
            0xFF6B => {
                if self.cgb_palettes_blocked {
                    0xFF
                } else {
                    self.obj_palettes[self.obj_palette_index.get() as usize]
                }
            }
            _ => 0xFF,
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) -> bool {
        match addr {
            0xFF40 => {
                let was_enabled = self.is_lcd_enabled();
                let prev_lcdc = self.lcdc;
                let now_enabled = val & 0x80 != 0;
                let irq = false;
                if !was_enabled && now_enabled {
                    self.display_state = 0;
                    self.state_wait = 1;
                    self.cycles_for_line = 0;
                    self.first_frame_after_lcd_on = true;
                    self.lcdc = val;
                    self.wy_check_scheduled = true;
                } else if was_enabled && !now_enabled {
                    self.lcdc = val;
                    self.lcd_off();
                } else {
                    if !self.cgb_console
                        && (prev_lcdc & 0x02 != 0)
                        && (val & 0x02 == 0)
                        && self.during_object_fetch
                    {
                        self.object_fetch_aborted = true;
                    }
                    self.lcdc = val;
                    self.wy_check_scheduled = true;
                }
                irq
            }
            0xFF41 => {
                self.stat = (val & 0x78) | (self.stat & 0x07);
                if self.cgb_console
                    && self.double_speed
                    && self.display_state == 8
                    && self.oam_search_index == 0
                    && self.state_wait == 2
                    && (val & 0x20 != 0)
                {
                    let prev_mode = self.mode_for_interrupt;
                    self.mode_for_interrupt = 2;
                    let irq = self.stat_update();
                    self.mode_for_interrupt = prev_mode;
                    irq
                } else {
                    self.stat_update()
                }
            }
            0xFF42 => {
                self.scy = val;
                false
            }
            0xFF43 => {
                self.scx = val;
                false
            }
            0xFF44 => false,
            0xFF45 => {
                let mut irq = false;
                if self.display_state == 29 && self.cgb_console {
                    self.ly_for_comparison = 153;
                    irq |= self.stat_update();
                    self.ly_for_comparison = 0;
                }
                self.lyc = val;
                if !self.cgb_console
                    || !matches!(self.display_state, 35 | 26 | 15 | 16)
                {
                    if self.display_state == 14 && self.cgb_console {
                        self.ly_for_comparison = 153;
                        irq |= self.stat_update();
                        self.ly_for_comparison = -1;
                    } else {
                        irq |= self.stat_update();
                    }
                }
                irq
            }
            0xFF47 => {
                self.bgp = val;
                false
            }
            0xFF48 => {
                self.obp0 = val;
                false
            }
            0xFF49 => {
                self.obp1 = val;
                false
            }
            0xFF4A => {
                self.wy = val;
                self.wy_check_scheduled = true;
                false
            }
            0xFF4B => {
                self.wx = val;
                self.update_wx_glitch();
                false
            }
            0xFF4F => {
                self.vram_bank = val & 0x01;
                false
            }
            0xFF68 => {
                self.bg_palette_index.set(val & 0x3F);
                self.bg_palette_autoinc = val & 0x80 != 0;
                false
            }
            0xFF69 => {
                if !self.cgb_palettes_blocked {
                    self.bg_palettes[self.bg_palette_index.get() as usize] = val;
                }
                if self.bg_palette_autoinc {
                    self.bg_palette_index
                        .set((self.bg_palette_index.get() + 1) & 0x3F);
                }
                false
            }
            0xFF6A => {
                self.obj_palette_index.set(val & 0x3F);
                self.obj_palette_autoinc = val & 0x80 != 0;
                false
            }
            0xFF6B => {
                if !self.cgb_palettes_blocked {
                    self.obj_palettes[self.obj_palette_index.get() as usize] = val;
                }
                if self.obj_palette_autoinc {
                    self.obj_palette_index
                        .set((self.obj_palette_index.get() + 1) & 0x3F);
                }
                false
            }
            _ => false,
        }
    }

    pub fn vram_accessible(&self) -> bool {
        !self.is_lcd_enabled() || !self.vram_read_blocked
    }

    pub fn vram_write_accessible(&self) -> bool {
        !self.is_lcd_enabled() || !self.vram_write_blocked
    }

    pub fn oam_accessible(&self) -> bool {
        !self.is_lcd_enabled() || !self.oam_read_blocked
    }

    pub fn oam_write_accessible(&self) -> bool {
        !self.is_lcd_enabled() || !self.oam_write_blocked
    }

    pub fn is_during_object_fetch(&self) -> bool {
        self.during_object_fetch
    }

    pub fn lx(&self) -> u8 {
        self.lcd_x
    }

    pub fn note_cpu_oam_read(&mut self, addr: u16, oam: &[u8; 0xA0]) {
        let index = ((addr - 0xFE00) & !1) as usize;
        self.held_pair = (oam[index], oam[index + 1]);
    }

    pub fn oam_bug_row(&self) -> Option<usize> {
        if self.is_lcd_enabled() && self.accessed_oam_row >= 0 {
            Some(self.accessed_oam_row as usize)
        } else {
            None
        }
    }

    pub fn tick_m_cycle(&mut self, vram: &[u8; 0x4000], oam: &[u8; 0xA0]) -> PpuTickResult {
        self.tick_dots(4, vram, oam, None)
    }

    #[inline]
    pub fn tick_dots(
        &mut self,
        dots: u8,
        vram: &[u8; 0x4000],
        oam: &[u8; 0xA0],
        dma_dest: Option<u16>,
    ) -> PpuTickResult {
        self.tick_dots_with_ctx(dots, vram, oam, dma_dest, false, false)
    }

    #[inline]
    // dot ticking!
    pub fn tick_dots_with_ctx(
        &mut self,
        dots: u8,
        vram: &[u8; 0x4000],
        oam: &[u8; 0xA0],
        dma_dest: Option<u16>,
        double_speed: bool,
        dma_active: bool,
    ) -> PpuTickResult {
        self.double_speed = double_speed;
        self.dma_active = dma_active;
        let mut res = PpuTickResult {
            vram_accessible: true,
            oam_accessible: true,
            ..Default::default()
        };

        if !self.is_lcd_enabled() {
            return res;
        }

        for _ in 0..dots {
            self.step_dot(vram, oam, &mut res, dma_dest);
        }

        res.vram_accessible = self.vram_accessible();
        res.oam_accessible = self.oam_accessible();
        res
    }

    fn lcd_off(&mut self) {
        self.cycles_for_line = 0;
        self.display_state = 0;
        self.state_wait = 0;
        self.ly = 0;
        self.mode = PpuMode::HBlank;
        self.oam_read_blocked = false;
        self.vram_read_blocked = false;
        self.oam_write_blocked = false;
        self.vram_write_blocked = false;
        self.cgb_palettes_blocked = false;
        self.current_line = 0;
        self.ly_for_comparison = 0;
        self.accessed_oam_row = -1;
        self.wy_triggered = false;
        self.wx_triggered = false;
        self.obj_fetch_state = ObjFetchState::Idle;
        self.during_object_fetch = false;
        self.object_fetch_aborted = false;
    }

    fn wy_check(&mut self) {
        if !self.is_lcd_enabled() {
            return;
        }
        let mut comparison = self.current_line;
        if (!self.cgb_console || self.double_speed) && self.ly_for_comparison != -1 {
            comparison = self.ly_for_comparison as u8;
        }
        if (self.lcdc & 0x20 != 0) && self.wy == comparison {
            self.wy_triggered = true;
        }
    }

    fn stat_update(&mut self) -> bool {
        if !self.is_lcd_enabled() {
            return false;
        }
        let previous_interrupt_line = self.stat_interrupt_line;
        if self.ly_for_comparison != -1
            || ((!self.cgb_console || self.cgb0) && !self.double_speed)
        {
            if self.ly_for_comparison == self.lyc as i16 {
                self.lyc_interrupt_line = true;
                self.stat_lyc_bit = true;
            } else {
                if self.ly_for_comparison != -1 {
                    self.lyc_interrupt_line = false;
                }
                self.stat_lyc_bit = false;
            }
        }
        self.stat_interrupt_line = match self.mode_for_interrupt {
            0 => self.stat & 0x08 != 0,
            1 => self.stat & 0x10 != 0,
            2 => self.stat & 0x20 != 0,
            _ => false,
        };
        if (self.stat & 0x40 != 0) && self.lyc_interrupt_line {
            self.stat_interrupt_line = true;
        }
        self.stat_interrupt_line && !previous_interrupt_line
    }

    fn step_dot(
        &mut self,
        vram: &[u8; 0x4000],
        oam: &[u8; 0xA0],
        res: &mut PpuTickResult,
        dma_dest: Option<u16>,
    ) {
        if self.wy_triggered {
            self.wy_check_scheduled = false;
        } else if self.wy_check_scheduled {
            let modulo_offset = if self.double_speed {
                3
            } else if self.cgb_console {
                0
            } else {
                1
            };
            if ((self.wy_check_modulo.wrapping_add(modulo_offset)) & 3) == 0 {
                self.wy_check_scheduled = false;
                self.wy_check();
                if self.display_state == 21 && self.cgb_console && !self.double_speed {
                    self.wy_just_checked = true;
                }
            }
        }
        self.wy_check_modulo = self.wy_check_modulo.wrapping_add(1);

        if self.delayed_glitch_hblank_interrupt && self.current_line < VISIBLE_LINES {
            self.delayed_glitch_hblank_interrupt = false;
            self.mode_for_interrupt = 0;
            if self.stat_update() {
                res.stat_irq = true;
            }
            self.mode_for_interrupt = 3;
        }

        if self.state_wait > 0 {
            self.state_wait -= 1;
            if self.state_wait > 0 {
                self.wy_just_checked = false;
                return;
            }
        }

        self.advance_state_machine(vram, oam, res, dma_dest);
        self.wy_just_checked = false;
    }

    // state machine advancing!
    fn advance_state_machine(
        &mut self,
        vram: &[u8; 0x4000],
        oam: &[u8; 0xA0],
        res: &mut PpuTickResult,
        dma_dest: Option<u16>,
    ) {
        loop {
            match self.display_state {
                0 => {
                    if !self.cgb_console {
                        self.display_state = 23;
                        self.state_wait = 1;
                        return;
                    }
                    self.enter_first_line0(res);
                    return;
                }
                23 => {
                    self.enter_first_line0(res);
                    return;
                }
                2 => {
                    self.oam_write_blocked = true;
                    self.cycles_for_line += 2;
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                    self.display_state = 34;
                    self.state_wait = 2;
                    return;
                }
                34 => {
                    self.n_visible_objs = 0;
                    self.orig_n_visible_objs = 0;
                    self.cycles_for_line += 8;
                    self.mode = PpuMode::PixelTransfer;
                    self.mode_for_interrupt = 3;
                    self.oam_write_blocked = true;
                    self.oam_read_blocked = true;
                    self.vram_read_blocked = self.double_speed || !self.cgb_console;
                    self.vram_write_blocked = self.double_speed || !self.cgb_console;
                    self.cycles_for_line += 2;
                    self.display_state = 37;
                    self.state_wait = 2;
                    return;
                }
                37 => {
                    self.cgb_palettes_blocked = true;
                    self.cycles_for_line += 3;
                    self.display_state = 38;
                    self.state_wait = 3;
                    return;
                }
                38 => {
                    self.vram_read_blocked = true;
                    self.vram_write_blocked = true;
                    self.wx_triggered = false;
                    self.enter_mode3_start(vram, oam, dma_dest);
                    if self.state_wait > 0 {
                        return;
                    }
                }
                35 => {
                    self.oam_write_blocked = self.cgb_console;
                    self.display_state = 6;
                    self.state_wait = 1;
                    return;
                }
                6 => {
                    self.ly = self.current_line;
                    self.oam_read_blocked = !self.double_speed || !self.cgb0;
                    self.ly_for_comparison = if self.current_line != 0 {
                        -1
                    } else {
                        0
                    };
                    if self.current_line != 0 {
                        self.mode_for_interrupt = 2;
                        self.mode = PpuMode::HBlank;
                    } else if !self.cgb_console {
                        self.mode = PpuMode::HBlank;
                    }
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                    self.display_state = 7;
                    self.state_wait = 1;
                    return;
                }
                7 => {
                    self.oam_read_blocked = true;
                    self.mode = PpuMode::OamScan;
                    self.mode_for_interrupt = 2;
                    self.oam_write_blocked = true;
                    self.ly_for_comparison = self.current_line as i16;
                    self.wy_check();
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                    self.mode_for_interrupt = -1;
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                    self.n_visible_objs = 0;
                    self.orig_n_visible_objs = 0;
                    self.oam_search_index = 0;
                    if self.cgb_console {
                        self.add_object_from_index(0, oam, dma_dest);
                    }
                    self.display_state = 8;
                    self.state_wait = 2;
                    return;
                }
                8 => {
                    if !self.cgb_console {
                        self.add_object_from_index(self.oam_search_index, oam, dma_dest);
                        self.accessed_oam_row = ((self.oam_search_index as i16) & !1) * 4 + 8;
                    }
                    if self.oam_search_index == 37 {
                        self.vram_read_blocked = !self.cgb_console;
                        self.vram_write_blocked = false;
                        self.cgb_palettes_blocked = false;
                        self.oam_write_blocked = self.cgb_console;
                    }
                    self.oam_search_index += 1;
                    if self.oam_search_index < 40 {
                        if self.cgb_console {
                            self.add_object_from_index(self.oam_search_index, oam, dma_dest);
                        }
                        self.display_state = 8;
                        self.state_wait = 2;
                        return;
                    }
                    self.cycles_for_line = MODE2_LENGTH + 4;
                    self.orig_n_visible_objs = self.n_visible_objs;
                    self.accessed_oam_row = -1;
                    self.mode = PpuMode::PixelTransfer;
                    self.mode_for_interrupt = 3;
                    self.vram_read_blocked = true;
                    self.vram_write_blocked = true;
                    self.cgb_palettes_blocked = false;
                    self.oam_write_blocked = true;
                    self.oam_read_blocked = true;
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                    self.cycles_for_line += 3;
                    self.display_state = 10;
                    self.state_wait = 3;
                    return;
                }
                10 => {
                    self.cgb_palettes_blocked = true;
                    self.cycles_for_line += 2;
                    self.display_state = 32;
                    self.state_wait = 2;
                    return;
                }
                32 => {
                    self.enter_mode3_start(vram, oam, dma_dest);
                    if self.state_wait > 0 {
                        return;
                    }
                }
                42 | 27 | 41 | 20 | 39 | 40 | 21 => {
                    self.step_mode3_loop(vram, oam, res, dma_dest);
                    if self.state_wait > 0 {
                        return;
                    }
                }
                22 => {
                    self.mode = PpuMode::HBlank;
                    self.mode_for_interrupt = 0;
                    self.oam_read_blocked = false;
                    self.vram_read_blocked = false;
                    self.oam_write_blocked = false;
                    self.vram_write_blocked = false;
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                    self.cycles_for_line += 2;
                    self.display_state = 33;
                    self.state_wait = 2;
                    return;
                }
                33 => {
                    self.cgb_palettes_blocked = !self.double_speed;
                    self.cycles_for_line += 2;
                    self.display_state = 36;
                    self.state_wait = 2;
                    return;
                }
                36 => {
                    self.cgb_palettes_blocked = false;
                    if self.cycles_for_line > DOTS_PER_LINE - 2 {
                        let rem = DOTS_PER_LINE.saturating_sub(self.cycles_for_line);
                        self.cycles_for_line = 0;
                        self.display_state = 43;
                        self.state_wait = rem;
                        if rem > 0 {
                            return;
                        }
                    } else {
                        let cfl = self.cycles_for_line;
                        self.cycles_for_line = 0;
                        self.display_state = 11;
                        self.state_wait = DOTS_PER_LINE - cfl - 2;
                        if self.state_wait > 0 {
                            return;
                        }
                    }
                }
                43 => {
                    self.display_state = 9;
                }
                9 => {
                    if self.current_line < VISIBLE_LINES {
                        let color_rgb = 0x7FFFu16;
                        while (self.lcd_x as usize) < SCREEN_WIDTH {
                            let idx = (self.current_line as usize) * SCREEN_WIDTH
                                + self.lcd_x as usize;
                            self.framebuffer[idx] = 0;
                            self.framebuffer_rgb[idx] = color_rgb;
                            self.lcd_x += 1;
                        }
                    }
                    self.n_visible_objs = self.orig_n_visible_objs;
                    self.current_line += 1;
                    self.wy_check();
                    self.cycles_for_line = 0;
                    if self.current_line != VISIBLE_LINES {
                        self.cycles_for_line = 2;
                        self.display_state = 28;
                        self.state_wait = 2;
                        return;
                    } else {
                        if self.position_in_line >= 156 && self.position_in_line < 240 {
                            self.delayed_glitch_hblank_interrupt = true;
                        }
                        self.position_in_line = 0xF0;
                        self.line_has_fractional_scrolling = false;
                        self.enter_vblank_line(res);
                        return;
                    }
                }
                28 => {
                    self.ly = self.current_line;
                    if self.position_in_line >= 156 && self.position_in_line < 240 {
                        self.delayed_glitch_hblank_interrupt = true;
                    }
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                    self.position_in_line = 0xF1;
                    self.enter_mode3_start(vram, oam, dma_dest);
                    if self.state_wait > 0 {
                        return;
                    }
                }
                11 => {
                    self.cycles_for_line = 0;
                    self.display_state = 31;
                    self.state_wait = 2;
                    return;
                }
                31 => {
                    if self.current_line != VISIBLE_LINES - 1 {
                        self.mode_for_interrupt = 2;
                    }
                    self.current_line += 1;
                    if self.current_line < VISIBLE_LINES {
                        self.begin_visible_line(res);
                        return;
                    } else {
                        self.enter_vblank_line(res);
                        return;
                    }
                }
                26 => {
                    self.ly = self.current_line;
                    if self.current_line == VISIBLE_LINES
                        && !self.stat_interrupt_line
                        && (self.stat & 0x20 != 0)
                    {
                        res.stat_irq = true;
                    }
                    self.display_state = 12;
                    self.state_wait = 2;
                    return;
                }
                12 => {
                    if self.delayed_glitch_hblank_interrupt {
                        self.delayed_glitch_hblank_interrupt = false;
                        self.mode_for_interrupt = 0;
                    }
                    self.ly_for_comparison = self.current_line as i16;
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                    self.display_state = 24;
                    self.state_wait = 1;
                    return;
                }
                24 => {
                    if self.current_line == VISIBLE_LINES {
                        self.mode = PpuMode::VBlank;
                        res.vblank_irq = true;
                        if !self.stat_interrupt_line && (self.stat & 0x20 != 0) {
                            res.stat_irq = true;
                        }
                        self.mode_for_interrupt = 1;
                        if self.stat_update() {
                            res.stat_irq = true;
                        }
                        if self.first_frame_after_lcd_on {
                            self.first_frame_after_lcd_on = false;
                            res.frame_ready = true;
                        } else {
                            res.frame_ready = true;
                        }
                    }
                    self.display_state = 13;
                    self.state_wait = DOTS_PER_LINE - 5;
                    return;
                }
                13 => {
                    self.current_line += 1;
                    if self.current_line < TOTAL_LINES - 1 {
                        self.enter_vblank_line(res);
                        return;
                    }
                    self.ly_for_comparison = -1;
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                    self.display_state = 19;
                    self.state_wait = 2;
                    return;
                }
                19 => {
                    self.ly = 153;
                    self.display_state = 14;
                    self.state_wait = if !self.cgb0 && self.cgb_console { 2 } else { 4 };
                    return;
                }
                14 => {
                    if (!self.cgb_console || self.cgb0) && !self.double_speed {
                        self.ly = 0;
                    }
                    self.ly_for_comparison = 153;
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                    self.display_state = 15;
                    self.state_wait = if !self.cgb0 && self.cgb_console { 4 } else { 2 };
                    return;
                }
                15 => {
                    self.ly = 0;
                    self.ly_for_comparison = if (!self.cgb0 && self.cgb_console) || self.double_speed
                    {
                        153
                    } else {
                        -1
                    };
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                    self.display_state = 16;
                    self.state_wait = 4;
                    return;
                }
                16 => {
                    self.ly_for_comparison = 0;
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                    self.display_state = 29;
                    self.state_wait = 12;
                    return;
                }
                29 => {
                    self.display_state = 17;
                    self.state_wait = DOTS_PER_LINE - 24;
                    return;
                }
                17 => {
                    self.current_line = 0;
                    self.wy_triggered = false;
                    self.begin_visible_line(res);
                    return;
                }
                _ => {
                    self.display_state = 0;
                    self.state_wait = 1;
                    return;
                }
            }
        }
    }

    fn enter_first_line0(&mut self, res: &mut PpuTickResult) {
        self.current_line = 0;
        self.window_y = -1;
        self.wy_triggered = false;
        self.position_in_line = 0xF0;
        self.line_has_fractional_scrolling = false;
        self.ly_for_comparison = 0;
        self.mode = PpuMode::HBlank;
        self.mode_for_interrupt = -1;
        self.oam_read_blocked = false;
        self.vram_read_blocked = false;
        self.oam_write_blocked = false;
        self.vram_write_blocked = false;
        self.cgb_palettes_blocked = false;
        self.cycles_for_line = MODE2_LENGTH - 4;
        if self.stat_update() {
            res.stat_irq = true;
        }
        self.display_state = 2;
        self.state_wait = MODE2_LENGTH - 4;
    }

    fn begin_visible_line(&mut self, res: &mut PpuTickResult) {
        self.wy_check();
        self.oam_write_blocked = self.cgb_console && !self.double_speed;
        self.accessed_oam_row = 0;
        self.display_state = 35;
        self.state_wait = 2;
        let _ = res;
    }

    fn enter_vblank_line(&mut self, res: &mut PpuTickResult) {
        self.ly_for_comparison = -1;
        if self.stat_update() {
            res.stat_irq = true;
        }
        self.display_state = 26;
        self.state_wait = 2;
    }

    fn enter_mode3_start(
        &mut self,
        vram: &[u8; 0x4000],
        oam: &[u8; 0xA0],
        dma_dest: Option<u16>,
    ) {
        self.disable_window_pixel_insertion_glitch = false;
        self.bg_fifo.clear();
        self.oam_fifo.clear();
        for _ in 0..8 {
            self.bg_fifo.push(BgPixel::default());
        }
        self.lcd_x = 0;
        self.fetcher_state = FetcherState::GetTileT1;
        self.obj_fetch_state = ObjFetchState::Idle;
        self.during_object_fetch = false;
        self.object_fetch_aborted = false;
        self.display_state = 21;
        self.state_wait = 0;
        self.start_mode3_iteration(vram, oam, dma_dest);
    }

    fn start_mode3_iteration(
        &mut self,
        vram: &[u8; 0x4000],
        oam: &[u8; 0xA0],
        dma_dest: Option<u16>,
    ) {
        self.wx_166_interrupt_glitch = false;
        if self.wy_just_checked {
            self.wy_just_checked = false;
        } else if !self.wx_triggered && self.wy_triggered && (self.lcdc & 0x20 != 0) {
            let mut should_activate_window = false;
            if self.wx == 0 {
                if self.position_in_line == 0xF9 {
                    should_activate_window = true;
                } else if self.position_in_line == 0xF0 && (self.scx & 7) != 0 {
                    should_activate_window = true;
                } else if (0xF1..=0xF8).contains(&self.position_in_line) {
                    should_activate_window = true;
                }
            } else if self.wx < 166 + u8::from(self.cgb_console) {
                if self.wx == self.position_in_line.wrapping_add(7) {
                    should_activate_window = true;
                } else if !self.cgb_console
                    && self.wx == self.position_in_line.wrapping_add(6)
                    && !self.wx_just_changed
                {
                    should_activate_window = true;
                    if self.lcd_x > 0 {
                        self.lcd_x -= 1;
                    }
                }
            }
            if should_activate_window {
                self.window_y += 1;
                self.window_tile_x = 0;
                self.bg_fifo.clear();
                if self.wx == 0 && (self.scx & 7) != 0 && !self.cgb_console {
                    self.cycles_for_line += 1;
                    self.wx_triggered = true;
                    self.fetcher_state = FetcherState::GetTileT1;
                    self.window_is_being_fetched = true;
                    self.display_state = 42;
                    self.state_wait = 1;
                    return;
                } else if self.wx == 166 {
                    self.wx_166_interrupt_glitch = true;
                }
                self.wx_triggered = true;
                self.fetcher_state = FetcherState::GetTileT1;
                self.window_is_being_fetched = true;
            } else if !self.cgb_console
                && self.wx == 166
                && self.wx == self.position_in_line.wrapping_add(7)
            {
                self.window_y += 1;
            }
        }

        if self.wx == self.position_in_line.wrapping_add(7)
            && (!self.cgb_console || self.wx == 0)
            && self.wx_triggered
            && !self.window_is_being_fetched
            && self.fetcher_state == FetcherState::GetTileT1
            && self.bg_fifo.len() == 8
        {
            self.insert_bg_pixel = true;
        }

        let match_x = self.x_for_object_match();
        while self.n_visible_objs != 0 && self.visible_objs[self.n_visible_objs - 1].x < match_x {
            self.n_visible_objs -= 1;
        }

        self.during_object_fetch = true;
        self.obj_fetch_state = ObjFetchState::WaitFetcher;
        self.continue_object_or_render(vram, oam, dma_dest);
    }

    fn continue_object_or_render(
        &mut self,
        vram: &[u8; 0x4000],
        oam: &[u8; 0xA0],
        dma_dest: Option<u16>,
    ) {
        if !self.object_fetch_aborted
            && self.n_visible_objs != 0
            && (self.lcdc & 0x02 != 0 || self.cgb_console)
            && self.visible_objs[self.n_visible_objs - 1].x == self.x_for_object_match()
        {
            if (self.fetcher_state as u8) < (FetcherState::GetTileDataHighT2 as u8)
                || self.bg_fifo.len() == 0
            {
                self.advance_fetcher_state_machine(vram);
                self.cycles_for_line += 1;
                self.display_state = 27;
                self.state_wait = 1;
                return;
            }
            self.advance_fetcher_state_machine(vram);
            self.cycles_for_line += 1;
            self.display_state = 41;
            self.state_wait = 1;
            return;
        }

        self.object_fetch_aborted = false;
        self.during_object_fetch = false;
        self.obj_fetch_state = ObjFetchState::Idle;

        self.render_pixel_if_possible();
        self.advance_fetcher_state_machine(vram);
        if self.position_in_line == 160 {
            self.finish_mode3();
            return;
        }
        self.cycles_for_line += 1;
        self.display_state = 21;
        self.state_wait = 1;
        let _ = (oam, dma_dest);
    }

    fn step_mode3_loop(
        &mut self,
        vram: &[u8; 0x4000],
        oam: &[u8; 0xA0],
        res: &mut PpuTickResult,
        dma_dest: Option<u16>,
    ) {
        match self.display_state {
            42 => {
                if self.wx == self.position_in_line.wrapping_add(7)
                    && (!self.cgb_console || self.wx == 0)
                    && self.wx_triggered
                    && !self.window_is_being_fetched
                    && self.fetcher_state == FetcherState::GetTileT1
                    && self.bg_fifo.len() == 8
                {
                    self.insert_bg_pixel = true;
                }
                let match_x = self.x_for_object_match();
                while self.n_visible_objs != 0
                    && self.visible_objs[self.n_visible_objs - 1].x < match_x
                {
                    self.n_visible_objs -= 1;
                }
                self.during_object_fetch = true;
                self.continue_object_or_render(vram, oam, dma_dest);
            }
            27 => {
                if self.object_fetch_aborted {
                    self.object_fetch_aborted = false;
                    self.during_object_fetch = false;
                    self.obj_fetch_state = ObjFetchState::Idle;
                    self.render_pixel_if_possible();
                    self.advance_fetcher_state_machine(vram);
                    if self.position_in_line == 160 {
                        self.finish_mode3();
                        return;
                    }
                    self.cycles_for_line += 1;
                    self.display_state = 21;
                    self.state_wait = 1;
                    return;
                }
                self.continue_object_or_render(vram, oam, dma_dest);
            }
            41 => {
                if self.object_fetch_aborted {
                    self.object_fetch_aborted = false;
                    self.during_object_fetch = false;
                    self.obj_fetch_state = ObjFetchState::Idle;
                    self.render_pixel_if_possible();
                    self.advance_fetcher_state_machine(vram);
                    if self.position_in_line == 160 {
                        self.finish_mode3();
                        return;
                    }
                    self.cycles_for_line += 1;
                    self.display_state = 21;
                    self.state_wait = 1;
                    return;
                }
                self.advance_fetcher_state_machine(vram);
                let obj = self.visible_objs[self.n_visible_objs - 1];
                let (tile, flags) = if let Some(dest) = dma_dest {
                    let base = (dest & !1) as usize;
                    (oam[base], oam[base + 1])
                } else {
                    let base = obj.oam_index as usize * 4;
                    let pair = (oam[base + 2], oam[base + 3]);
                    self.held_pair = pair;
                    pair
                };
                self.mode2_y_bus = tile;
                self.object_flags = flags;
                self.cycles_for_line += 2;
                self.display_state = 20;
                self.state_wait = 2;
            }
            20 => {
                if self.object_fetch_aborted {
                    self.object_fetch_aborted = false;
                    self.during_object_fetch = false;
                    self.obj_fetch_state = ObjFetchState::Idle;
                    self.render_pixel_if_possible();
                    self.advance_fetcher_state_machine(vram);
                    if self.position_in_line == 160 {
                        self.finish_mode3();
                        return;
                    }
                    self.cycles_for_line += 1;
                    self.display_state = 21;
                    self.state_wait = 1;
                    return;
                }
                let obj = self.visible_objs[self.n_visible_objs - 1];
                self.object_low_line_address =
                    self.get_object_line_address(obj.y, self.mode2_y_bus, self.object_flags);
                self.object_tile_data[0] = self.fetch_vram(vram, self.object_low_line_address);
                self.cycles_for_line += 2;
                self.display_state = 39;
                self.state_wait = 2;
            }
            39 => {
                if self.object_fetch_aborted {
                    self.object_fetch_aborted = false;
                    self.during_object_fetch = false;
                    self.obj_fetch_state = ObjFetchState::Idle;
                    self.render_pixel_if_possible();
                    self.advance_fetcher_state_machine(vram);
                    if self.position_in_line == 160 {
                        self.finish_mode3();
                        return;
                    }
                    self.cycles_for_line += 1;
                    self.display_state = 21;
                    self.state_wait = 1;
                    return;
                }
                self.during_object_fetch = false;
                self.cycles_for_line += 1;
                let obj = self.visible_objs[self.n_visible_objs - 1];
                self.object_low_line_address =
                    self.get_object_line_address(obj.y, self.mode2_y_bus, self.object_flags);
                self.object_tile_data[1] = self.fetch_vram(vram, self.object_low_line_address + 1);
                self.display_state = 40;
                self.state_wait = 1;
            }
            40 => {
                let obj = self.visible_objs[self.n_visible_objs - 1];
                let palette = if self.cgb {
                    self.object_flags & 0x07
                } else if self.object_flags & 0x10 != 0 {
                    1
                } else {
                    0
                };
                let priority = if self.dmg_obj_priority() {
                    0
                } else {
                    obj.oam_index
                };
                self.fifo_overlay_object_row(
                    self.object_tile_data[0],
                    self.object_tile_data[1],
                    palette,
                    self.object_flags & 0x80 != 0,
                    priority,
                    self.object_flags & 0x20 != 0,
                );
                self.data_for_sel_glitch = self.fetch_vram(vram, self.object_low_line_address + 1);
                self.n_visible_objs -= 1;
                self.during_object_fetch = true;
                self.continue_object_or_render(vram, oam, dma_dest);
            }
            21 => {
                if self.wx_166_interrupt_glitch {
                    self.mode_for_interrupt = 0;
                    if self.stat_update() {
                        res.stat_irq = true;
                    }
                }
                self.start_mode3_iteration(vram, oam, dma_dest);
            }
            _ => {}
        }
    }

    fn finish_mode3(&mut self) {
        self.position_in_line = 0xF0;
        self.line_has_fractional_scrolling = false;

        if self.fetcher_state == FetcherState::GetTileDataHighT1
            || self.fetcher_state == FetcherState::GetTileDataHighT2
        {
            self.current_tile_data[1] = self.current_tile_data[0];
        }

        while self.lcd_x < 160 {
            let idx = (self.current_line as usize) * SCREEN_WIDTH + self.lcd_x as usize;
            if self.lcd_x == 0 {
                self.framebuffer[idx] = apply_palette(self.bgp, 0);
                self.framebuffer_rgb[idx] =
                    u16::from_le_bytes([self.bg_palettes[0], self.bg_palettes[1]]);
            } else {
                let prev = idx - 1;
                self.framebuffer[idx] = self.framebuffer[prev];
                self.framebuffer_rgb[idx] = self.framebuffer_rgb[prev];
            }
            self.lcd_x += 1;
        }

        if self.current_line == VISIBLE_LINES - 1 {
            self.window_y = -1;
        }
        if !self.cgb_console
            && self.wy_triggered
            && (self.lcdc & 0x20 != 0)
            && self.wx == 166
        {
            self.wx_triggered = true;
            self.window_tile_x = 1;
            self.window_y += 1;
        } else {
            self.wx_triggered = false;
        }

        if !self.double_speed {
            self.mode = PpuMode::HBlank;
            self.mode_for_interrupt = 0;
            self.oam_read_blocked = self.cgb_console && !self.cgb0;
            self.vram_read_blocked = false;
            self.oam_write_blocked = false;
            self.vram_write_blocked = false;
        }

        self.cycles_for_line += 1;
        self.display_state = 22;
        self.state_wait = 1;
    }

    fn x_for_object_match(&self) -> u8 {
        let ret = self.position_in_line.wrapping_add(8);
        if ret > 240 {
            0
        } else {
            ret
        }
    }

    fn add_object_from_index(&mut self, index: u8, oam: &[u8; 0xA0], dma_dest: Option<u16>) {
        if !self.dma_active {
            let (y_bus, x_bus) = if let Some(dest) = dma_dest {
                if dest != 0xA0 {
                    let base = (dest & !1) as usize;
                    (oam[base], oam[base + 1])
                } else {
                    let base = index as usize * 4;
                    (oam[base], oam[base + 1])
                }
            } else {
                let base = index as usize * 4;
                (oam[base], oam[base + 1])
            };
            self.mode2_y_bus = y_bus;
            self.mode2_x_bus = x_bus;
            self.held_pair = (y_bus, x_bus);
        }

        if self.n_visible_objs == 10 {
            return;
        }
        if self.dma_active && self.cgb_console {
            return;
        }
        let height_16 = (self.lcdc & 0x04) != 0;
        let y = (self.mode2_y_bus as i16) - 16;
        let cur = self.current_line as i16;
        if y <= cur && y + (if height_16 { 16 } else { 8 }) > cur {
            let mut j = 0;
            while j < self.n_visible_objs {
                if self.visible_objs[j].x <= self.mode2_x_bus {
                    break;
                }
                j += 1;
            }
            for k in (j..self.n_visible_objs).rev() {
                self.visible_objs[k + 1] = self.visible_objs[k];
            }
            self.visible_objs[j] = VisibleObj {
                oam_index: index,
                x: self.mode2_x_bus,
                y: self.mode2_y_bus,
            };
            self.n_visible_objs += 1;
        }
    }

    fn get_object_line_address(&self, y: u8, tile: u8, flags: u8) -> u16 {
        let height_16 = (self.lcdc & 0x04) != 0;
        let mut tile_y = (self.current_line.wrapping_sub(y)) & if height_16 { 0x0F } else { 0x07 };
        if flags & 0x40 != 0 {
            tile_y ^= if height_16 { 0x0F } else { 0x07 };
        }
        let mut addr = if height_16 {
            (tile & 0xFE) as u16
        } else {
            tile as u16
        } * 0x10
            + (tile_y as u16) * 2;
        if self.cgb && (flags & 0x08 != 0) {
            addr += 0x2000;
        }
        addr
    }

    fn fifo_overlay_object_row(
        &mut self,
        mut lower: u8,
        mut upper: u8,
        palette: u8,
        bg_priority: bool,
        priority: u8,
        flip_x: bool,
    ) {
        while self.oam_fifo.len() < 8 {
            self.oam_fifo.push(ObjPixel::default());
        }
        let flip_xor = if flip_x { 0 } else { 7 };
        let use_obp1 = palette != 0;
        for i in (0..8usize).rev() {
            let pixel = (lower >> 7) | ((upper >> 7) << 1);
            let idx = i ^ flip_xor;
            if let Some(target) = self.oam_fifo.get_mut(idx) {
                if pixel != 0 && (target.color_id == 0 || target.priority > priority) {
                    target.color_id = pixel;
                    target.palette = palette;
                    target.bg_priority = bg_priority;
                    target.priority = priority;
                    target.use_obp1 = use_obp1;
                }
            }
            lower <<= 1;
            upper <<= 1;
        }
    }

    fn update_wx_glitch(&mut self) {
        if !self.cgb_console {
            return;
        }
        if (self.lcdc & 0x20 == 0) || !self.wy_triggered {
            self.cgb_wx_glitch = false;
            return;
        }
        if self.wx == 0 {
            self.cgb_wx_glitch = self.position_in_line.wrapping_add(16) <= 8
                || (self.position_in_line == 0xF9 && self.line_has_fractional_scrolling);
            return;
        }
        self.cgb_wx_glitch =
            self.position_in_line.wrapping_add(7 + u8::from(self.window_is_being_fetched)) == self.wx;
    }

    fn fetcher_y_now(&self) -> u8 {
        if self.wx_triggered {
            self.window_y as u8
        } else {
            self.current_line.wrapping_add(self.scy)
        }
    }

    fn data_for_tile_sel_glitch(&mut self, vram: &[u8; 0x4000]) -> (u8, bool, bool) {
        if self.last_tileset {
            let should_use = (self.current_tile & 0x80) == 0;
            return (self.current_tile, should_use, false);
        }
        let _ = vram;
        (self.data_for_sel_glitch, true, false)
    }

    fn advance_fetcher_state_machine(&mut self, vram: &[u8; 0x4000]) {
        match self.fetcher_state {
            FetcherState::GetTileT1 => {
                self.update_wx_glitch();
                let mut map = 0x1800u16;
                if (self.lcdc & 0x20) == 0 {
                    self.wx_triggered = false;
                }
                if (self.lcdc & 0x08 != 0) && !self.wx_triggered {
                    map = 0x1C00;
                } else if (self.lcdc & 0x40 != 0) && self.wx_triggered {
                    map = 0x1C00;
                }
                let y = self.fetcher_y_now();
                let x = if self.wx_triggered {
                    self.window_tile_x
                } else if self.position_in_line.wrapping_add(16) < 8 {
                    self.scx >> 3
                } else {
                    let cgb_edge = u8::from(self.cgb_console && !self.during_object_fetch);
                    (self
                        .scx
                        .wrapping_add(self.position_in_line)
                        .wrapping_add(8)
                        .wrapping_sub(cgb_edge)
                        / 8)
                        & 0x1F
                };
                if self.cgb_console && !self.cgb0 {
                    self.fetcher_y = y;
                }
                self.last_tile_index_address = map + (x as u16) + ((y / 8) as u16) * 32;
                self.fetcher_state = FetcherState::GetTileT2;
            }
            FetcherState::GetTileT2 => {
                if self.cgb_wx_glitch {
                    self.fetcher_state = FetcherState::GetTileDataLowerT1;
                    return;
                }
                self.current_tile = self.fetch_vram(vram, self.last_tile_index_address);
                if self.cgb_console {
                    self.current_tile_attributes =
                        self.fetch_vram(vram, self.last_tile_index_address + 0x2000);
                }
                self.fetcher_state = FetcherState::GetTileDataLowerT1;
            }
            FetcherState::GetTileDataLowerT1 => {
                self.update_wx_glitch();
                let y = if self.cgb_console && !self.cgb0 {
                    self.fetcher_y
                } else {
                    self.fetcher_y_now()
                };
                self.last_tileset = (self.lcdc & 0x10) != 0;
                let mut tile_address = if self.last_tileset {
                    (self.current_tile as u16) * 0x10
                } else {
                    ((self.current_tile as i8 as i16) * 0x10 + 0x1000) as u16
                };
                if self.cgb_console && (self.current_tile_attributes & 8 != 0) {
                    tile_address += 0x2000;
                }
                let y_flip = if self.cgb_console && (self.current_tile_attributes & 0x40 != 0) {
                    7
                } else {
                    0
                };
                self.last_tile_data_address = tile_address + (((y & 7) ^ y_flip) as u16) * 2;
                self.fetcher_state = FetcherState::GetTileDataLowerT2;
            }
            FetcherState::GetTileDataLowerT2 => {
                if self.cgb_wx_glitch {
                    self.current_tile_data[0] = self.current_tile_data[1];
                    self.fetcher_state = FetcherState::GetTileDataHighT1;
                    return;
                }
                let mut use_glitched = false;
                let mut cgb_d_glitch = false;
                if self.tile_sel_glitch {
                    let (b, u, d) = self.data_for_tile_sel_glitch(vram);
                    self.current_tile_data[0] = b;
                    use_glitched = u;
                    cgb_d_glitch = d;
                }
                if !use_glitched {
                    self.current_tile_data[0] = self.fetch_vram(vram, self.last_tile_data_address);
                }
                if self.last_tileset && self.tile_sel_glitch {
                    self.data_for_sel_glitch = self.fetch_vram(vram, self.last_tile_data_address);
                } else if cgb_d_glitch {
                    self.data_for_sel_glitch =
                        self.fetch_vram(vram, self.last_tile_data_address & !0x1000);
                }
                self.fetcher_state = FetcherState::GetTileDataHighT1;
            }
            FetcherState::GetTileDataHighT1 => {
                self.update_wx_glitch();
                let y = if self.cgb_console && !self.cgb0 {
                    self.fetcher_y
                } else {
                    self.fetcher_y_now()
                };
                self.last_tileset = (self.lcdc & 0x10) != 0;
                let mut tile_address = if self.last_tileset {
                    (self.current_tile as u16) * 0x10
                } else {
                    ((self.current_tile as i8 as i16) * 0x10 + 0x1000) as u16
                };
                if self.cgb_console && (self.current_tile_attributes & 8 != 0) {
                    tile_address += 0x2000;
                }
                let y_flip = if self.cgb_console && (self.current_tile_attributes & 0x40 != 0) {
                    7
                } else {
                    0
                };
                self.last_tile_data_address = tile_address + (((y & 7) ^ y_flip) as u16) * 2 + 1;
                self.fetcher_state = FetcherState::GetTileDataHighT2;
            }
            FetcherState::GetTileDataHighT2 => {
                if self.cgb_wx_glitch {
                    self.current_tile_data[1] = self.current_tile_data[0];
                    self.fetcher_state = FetcherState::Push;
                    if self.wx_triggered {
                        self.window_tile_x = (self.window_tile_x + 1) & 0x1F;
                    }
                    return;
                }
                let mut use_glitched = false;
                let mut cgb_d_glitch = false;
                if self.tile_sel_glitch {
                    let (b, u, d) = self.data_for_tile_sel_glitch(vram);
                    self.current_tile_data[1] = b;
                    use_glitched = u;
                    cgb_d_glitch = d;
                    if cgb_d_glitch {
                        self.last_tile_data_address = self.last_tile_data_address.wrapping_sub(1);
                    }
                }
                if !use_glitched {
                    let d = self.fetch_vram(vram, self.last_tile_data_address);
                    self.current_tile_data[1] = d;
                    self.data_for_sel_glitch = d;
                }
                if self.last_tileset && self.tile_sel_glitch {
                    self.data_for_sel_glitch = self.fetch_vram(vram, self.last_tile_data_address);
                } else if cgb_d_glitch {
                    self.data_for_sel_glitch =
                        self.fetch_vram(vram, (self.last_tile_data_address & !0x1000) + 1);
                }
                if self.wx_triggered {
                    self.window_tile_x = (self.window_tile_x + 1) & 0x1F;
                }
                self.push_bg_row();
            }
            FetcherState::Push => {
                self.push_bg_row();
            }
        }
    }

    fn push_bg_row(&mut self) {
        self.fetcher_state = FetcherState::Push;
        if self.bg_fifo.len() > 0 {
            return;
        }
        if self.wy_triggered
            && (self.lcdc & 0x20 == 0)
            && !self.cgb_console
            && !self.disable_window_pixel_insertion_glitch
        {
            let mut logical = self.position_in_line.wrapping_add(7);
            if logical > 167 {
                logical = 0;
            }
            if self.wx == logical {
                self.bg_fifo.push(BgPixel::default());
                return;
            }
        }
        let flip_x = self.cgb && (self.current_tile_attributes & 0x20 != 0);
        let mut lower = self.current_tile_data[0];
        let mut upper = self.current_tile_data[1];
        let palette = if self.cgb {
            self.current_tile_attributes & 0x07
        } else {
            0
        };
        let bg_priority = self.cgb && (self.current_tile_attributes & 0x80 != 0);
        for _ in 0..8 {
            let color_id = if !flip_x {
                let c = (lower >> 7) | ((upper >> 7) << 1);
                lower <<= 1;
                upper <<= 1;
                c
            } else {
                let c = (lower & 1) | ((upper & 1) << 1);
                lower >>= 1;
                upper >>= 1;
                c
            };
            self.bg_fifo.push(BgPixel {
                color_id,
                palette,
                bg_priority,
            });
        }
        self.fetcher_state = FetcherState::GetTileT1;
    }

    // pixel output!
    fn render_pixel_if_possible(&mut self) {
        if self.n_visible_objs != 0
            && ((self.lcdc & 0x02 != 0) || self.cgb_console)
            && self.visible_objs[self.n_visible_objs - 1].x == 0
        {
            return;
        }
        if self.bg_fifo.len() == 0 {
            return;
        }
        let fifo_item = if self.insert_bg_pixel {
            self.insert_bg_pixel = false;
            BgPixel::default()
        } else {
            self.bg_fifo.pop().unwrap_or_default()
        };

        let mut bg_priority = fifo_item.bg_priority;
        let mut draw_oam = false;
        let oam_fifo_item = if self.oam_fifo.len() > 0 {
            let item = self.oam_fifo.pop().unwrap_or_default();
            if item.color_id != 0 && (self.lcdc & 0x02 != 0) && !self.debug_disable_obj {
                draw_oam = true;
                bg_priority |= item.bg_priority;
            }
            item
        } else {
            ObjPixel::default()
        };

        if self.position_in_line.wrapping_add(16) < 8 {
            if self.position_in_line == 0xEF {
                self.position_in_line = 0xF0;
            } else if (self.position_in_line & 7) == (self.scx & 7) {
                self.position_in_line = 0xF8;
            } else if self.window_is_being_fetched
                && (self.position_in_line & 7) == 6
                && (self.scx & 7) == 7
            {
                self.position_in_line = 0xF8;
            } else if self.position_in_line == 0xF7 {
                self.position_in_line = 0xF0;
                return;
            } else {
                self.line_has_fractional_scrolling = true;
            }
        }

        self.window_is_being_fetched = false;

        if self.position_in_line >= 160 {
            self.position_in_line = self.position_in_line.wrapping_add(1);
            return;
        }

        let mut bg_enabled = true;
        if self.debug_disable_bg {
            bg_enabled = false;
        }
        if (self.lcdc & 0x01) == 0 {
            if self.cgb {
                bg_priority = false;
            } else {
                bg_enabled = false;
            }
        }

        let idx = (self.current_line as usize) * SCREEN_WIDTH + (self.lcd_x as usize);
        if self.cgb {
            let bg_color_id = if bg_enabled { fifo_item.color_id } else { 0 };
            if bg_color_id != 0 && bg_priority {
                draw_oam = false;
            }
            if draw_oam {
                let base = oam_fifo_item.palette as usize * 8 + oam_fifo_item.color_id as usize * 2;
                self.framebuffer_rgb[idx] = u16::from_le_bytes([
                    self.obj_palettes[base],
                    self.obj_palettes[base + 1],
                ]);
                self.framebuffer[idx] = apply_palette(
                    if oam_fifo_item.use_obp1 {
                        self.obp1
                    } else {
                        self.obp0
                    },
                    oam_fifo_item.color_id,
                );
            } else {
                let base = fifo_item.palette as usize * 8 + bg_color_id as usize * 2;
                self.framebuffer_rgb[idx] = u16::from_le_bytes([
                    self.bg_palettes[base],
                    self.bg_palettes[base + 1],
                ]);
                self.framebuffer[idx] = apply_palette(self.bgp, bg_color_id);
            }
        } else if self.compat {
            let bg_color_id = if bg_enabled { fifo_item.color_id } else { 0 };
            if bg_color_id != 0 && bg_priority {
                draw_oam = false;
            }
            if draw_oam {
                let shade = apply_palette(
                    if oam_fifo_item.use_obp1 {
                        self.obp1
                    } else {
                        self.obp0
                    },
                    oam_fifo_item.color_id,
                );
                let base = (oam_fifo_item.use_obp1 as usize) * 8 + (shade as usize) * 2;
                self.framebuffer_rgb[idx] = u16::from_le_bytes([
                    self.obj_palettes[base],
                    self.obj_palettes[base + 1],
                ]);
                self.framebuffer[idx] = shade;
            } else {
                let shade = apply_palette(self.bgp, bg_color_id);
                let base = (shade as usize) * 2;
                self.framebuffer_rgb[idx] = u16::from_le_bytes([
                    self.bg_palettes[base],
                    self.bg_palettes[base + 1],
                ]);
                self.framebuffer[idx] = shade;
            }
        } else {
            let bg_color_id = if bg_enabled { fifo_item.color_id } else { 0 };
            if bg_color_id != 0 && bg_priority {
                draw_oam = false;
            }
            let shade = if draw_oam {
                apply_palette(
                    if oam_fifo_item.use_obp1 {
                        self.obp1
                    } else {
                        self.obp0
                    },
                    oam_fifo_item.color_id,
                )
            } else {
                apply_palette(self.bgp, bg_color_id)
            };
            self.framebuffer[idx] = shade;
        }

        self.position_in_line = self.position_in_line.wrapping_add(1);
        self.lcd_x += 1;
    }
}

fn apply_palette(palette: u8, color_id: u8) -> u8 {
    (palette >> (color_id * 2)) & 0x03
}
