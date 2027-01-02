//! M4a.6 user-space terminal service and visual shell host.
//!
//! The terminal receives the display surface capability and a private damage
//! endpoint from the display service, receives raw input events and shell
//! output on one endpoint, maps evdev key codes to text, renders an 80x30 grid
//! with embedded 8x16 glyphs, and commits dirty rectangles to the display.

#![no_std]
#![no_main]

mod font8x16;
use capax_runtime as rt;

static START: &[u8] = b"capax-terminal: start\n";
static SURFACE_PREFIX: &[u8] = b"capax-terminal: surface ";
static READY: &[u8] = b"capax-terminal: ready\n";
static FAILED: &[u8] = b"capax-terminal: failed\n";
static OUT_PREFIX: &[u8] = b"capax-terminal: out ";
static PROMPT_MARK: &[u8] = b"capax-terminal: prompt\n";
static PROMPT: &[u8] = b"capax> ";
static SCROLL_UP: &[u8] = b"capax-terminal: scrollback up\n";
static SCROLL_DOWN: &[u8] = b"capax-terminal: scrollback down\n";

const WIDTH: u32 = 640;
const HEIGHT: u32 = 480;
#[cfg(feature = "desktop")]
const COLS: usize = 64;
#[cfg(not(feature = "desktop"))]
const COLS: usize = 80;
#[cfg(feature = "desktop")]
const ROWS: usize = 20;
#[cfg(not(feature = "desktop"))]
const ROWS: usize = 30;
#[cfg(feature = "desktop")]
const ORIGIN_X: u32 = 96;
#[cfg(feature = "desktop")]
const ORIGIN_Y: u32 = 60;
#[cfg(not(feature = "desktop"))]
const ORIGIN_X: u32 = 0;
#[cfg(not(feature = "desktop"))]
const ORIGIN_Y: u32 = 0;
const LINE_BYTES: usize = 256;
const HISTORY_ROWS: usize = ROWS * 8;

// The terminal process is single-threaded and has a small fixed user stack, so
// the multi-screen scrollback buffer lives in BSS rather than on the stack.
static mut HISTORY: [u8; COLS * HISTORY_ROWS] = [0u8; COLS * HISTORY_ROWS];

const PIXEL_BLACK: u32 = 0xFF00_0000;
const PIXEL_WHITE: u32 = 0xFFFF_FFFF;
const PIXEL_CURSOR: u32 = 0xFF00_FF00;

#[cfg(feature = "desktop")]
const POINTER_W: i32 = 16;
#[cfg(feature = "desktop")]
const POINTER_H: i32 = 16;
#[cfg(feature = "desktop")]
const POINTER_BITS: [u16; 16] = [
    0x8000, 0xC000, 0xE000, 0xF000, 0xF800, 0xFC00, 0xFE00, 0xFF00, 0xFF80, 0xFFC0, 0xFFE0, 0xFFF0,
    0xFB80, 0xE3C0, 0xC1E0, 0x00F0,
];
#[cfg(not(feature = "desktop"))]
const BLACK_PAIR: u64 = 0xFF00_0000_FF00_0000;

fn send_bytes(bytes: &[u8]) {
    let _ = rt::write(bytes);
}

fn print_u32(mut value: u32) {
    let mut digits = [0u8; 10];
    let mut index = digits.len();
    loop {
        index -= 1;
        digits[index] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    send_bytes(&digits[index..]);
}

fn fail() -> ! {
    send_bytes(FAILED);
    rt::exit(1)
}

#[cfg(target_arch = "aarch64")]
fn dsb() {
    // SAFETY: orders surface stores before the damage endpoint syscall.
    unsafe {
        core::arch::asm!("dsb sy", options(nostack, preserves_flags));
    }
}

#[cfg(target_arch = "x86_64")]
fn dsb() {
    // SAFETY: orders surface stores before the damage endpoint syscall.
    unsafe {
        core::arch::asm!("mfence", options(nostack, preserves_flags));
    }
}

fn glyph_index(ch: u8) -> usize {
    if ch >= 0x20 && ch <= 0x7e {
        (ch - 0x20) as usize
    } else {
        0
    }
}

fn key_to_ascii(code: u16, shift: bool) -> Option<u8> {
    let letter = match code {
        30 => b'a',
        48 => b'b',
        46 => b'c',
        32 => b'd',
        18 => b'e',
        33 => b'f',
        34 => b'g',
        35 => b'h',
        23 => b'i',
        36 => b'j',
        37 => b'k',
        38 => b'l',
        50 => b'm',
        49 => b'n',
        24 => b'o',
        25 => b'p',
        16 => b'q',
        19 => b'r',
        31 => b's',
        20 => b't',
        22 => b'u',
        47 => b'v',
        17 => b'w',
        45 => b'x',
        21 => b'y',
        44 => b'z',
        _ => 0,
    };
    if letter != 0 {
        return Some(if shift { letter - 32 } else { letter });
    }
    let digit = match code {
        2 => b'1',
        3 => b'2',
        4 => b'3',
        5 => b'4',
        6 => b'5',
        7 => b'6',
        8 => b'7',
        9 => b'8',
        10 => b'9',
        11 => b'0',
        _ => 0,
    };
    if digit != 0 {
        if !shift {
            return Some(digit);
        }
        return Some(match digit {
            b'1' => b'!',
            b'2' => b'@',
            b'3' => b'#',
            b'4' => b'$',
            b'5' => b'%',
            b'6' => b'^',
            b'7' => b'&',
            b'8' => b'*',
            b'9' => b'(',
            b'0' => b')',
            _ => return None,
        });
    }
    if shift {
        if let Some(shifted) = match code {
            12 => Some(b'_'),
            13 => Some(b'+'),
            51 => Some(b'<'),
            52 => Some(b'>'),
            53 => Some(b'?'),
            39 => Some(b':'),
            40 => Some(b'"'),
            26 => Some(b'{'),
            27 => Some(b'}'),
            43 => Some(b'|'),
            41 => Some(b'~'),
            _ => None,
        } {
            return Some(shifted);
        }
    }
    match code {
        57 => Some(b' '),
        28 => Some(b'\n'),
        14 => Some(0x7f),
        12 => Some(b'-'),
        13 => Some(b'='),
        51 => Some(b','),
        52 => Some(b'.'),
        53 => Some(b'/'),
        39 => Some(b';'),
        40 => Some(b'\''),
        26 => Some(b'['),
        27 => Some(b']'),
        43 => Some(b'\\'),
        41 => Some(b'`'),
        _ => None,
    }
}

#[cfg(feature = "desktop")]
#[derive(Clone, Copy)]
struct CatalogApp {
    name: [u8; 32],
    name_len: usize,
    path: [u8; 160],
    path_len: usize,
    glyph: u8,
}

#[cfg(feature = "desktop")]
const EMPTY_CATALOG_APP: CatalogApp = CatalogApp {
    name: [0; 32],
    name_len: 0,
    path: [0; 160],
    path_len: 0,
    glyph: b'?',
};

#[cfg(feature = "desktop")]
const MAX_CATALOG_APPS: usize = 6;
#[cfg(feature = "desktop")]
const LAUNCHPAD_X: u32 = 55;
#[cfg(feature = "desktop")]
const LAUNCHPAD_Y: u32 = 92;
#[cfg(feature = "desktop")]
const LAUNCHPAD_TILE_W: u32 = 150;
#[cfg(feature = "desktop")]
const LAUNCHPAD_TILE_H: u32 = 120;
#[cfg(feature = "desktop")]
const LAUNCHPAD_STRIDE_X: u32 = 180;
#[cfg(feature = "desktop")]
const LAUNCHPAD_STRIDE_Y: u32 = 145;

#[cfg(feature = "desktop")]
fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.len() > haystack.len() {
        return false;
    }
    let mut index = 0usize;
    while index + needle.len() <= haystack.len() {
        let mut same = true;
        let mut offset = 0usize;
        while offset < needle.len() {
            if haystack[index + offset] != needle[offset] {
                same = false;
                break;
            }
            offset += 1;
        }
        if same {
            return true;
        }
        index += 1;
    }
    false
}

struct Terminal {
    surface: u64,
    width: u32,
    height: u32,
    grid: [u8; COLS * ROWS],
    cursor_x: usize,
    cursor_y: usize,
    line: [u8; LINE_BYTES],
    line_len: usize,
    prompt_announced: bool,
    dirty: bool,
    dirty_x0: u32,
    dirty_y0: u32,
    dirty_x1: u32,
    dirty_y1: u32,
    shift: bool,
    history: &'static mut [u8; COLS * HISTORY_ROWS],
    history_start: usize,
    history_count: usize,
    scroll_offset: usize,
    #[cfg(feature = "desktop")]
    window_visible: bool,
    #[cfg(feature = "desktop")]
    pointer_x: i32,
    #[cfg(feature = "desktop")]
    pointer_y: i32,
    #[cfg(feature = "desktop")]
    pointer_hidden: bool,
    #[cfg(feature = "desktop")]
    pointer_under: [u32; 256],
    #[cfg(feature = "desktop")]
    catalog_capture: bool,
    #[cfg(feature = "desktop")]
    catalog_phase: u8,
    #[cfg(feature = "desktop")]
    catalog_line: [u8; 256],
    #[cfg(feature = "desktop")]
    catalog_line_len: usize,
    #[cfg(feature = "desktop")]
    catalog_post: [u8; 32],
    #[cfg(feature = "desktop")]
    catalog_post_len: usize,
    #[cfg(feature = "desktop")]
    catalog_apps: [CatalogApp; MAX_CATALOG_APPS],
    #[cfg(feature = "desktop")]
    catalog_app_count: usize,
    #[cfg(feature = "desktop")]
    catalog_loaded: bool,
    #[cfg(feature = "desktop")]
    launchpad_visible: bool,
}

impl Terminal {
    fn new(surface: u64) -> Terminal {
        // SAFETY: the terminal service is single-threaded and owns HISTORY for
        // its entire lifetime.
        let history = unsafe { &mut *core::ptr::addr_of_mut!(HISTORY) };
        Terminal {
            surface,
            width: WIDTH,
            height: HEIGHT,
            grid: [b' '; COLS * ROWS],
            cursor_x: 0,
            cursor_y: 0,
            line: [0; LINE_BYTES],
            line_len: 0,
            prompt_announced: false,
            dirty: false,
            dirty_x0: 0,
            dirty_y0: 0,
            dirty_x1: 0,
            dirty_y1: 0,
            shift: false,
            history,
            history_start: 0,
            history_count: 0,
            scroll_offset: 0,
            #[cfg(feature = "desktop")]
            window_visible: true,
            #[cfg(feature = "desktop")]
            pointer_x: 400,
            #[cfg(feature = "desktop")]
            pointer_y: 300,
            #[cfg(feature = "desktop")]
            pointer_hidden: true,
            #[cfg(feature = "desktop")]
            pointer_under: [0; 256],
            #[cfg(feature = "desktop")]
            catalog_capture: false,
            #[cfg(feature = "desktop")]
            catalog_phase: 0,
            #[cfg(feature = "desktop")]
            catalog_line: [0; 256],
            #[cfg(feature = "desktop")]
            catalog_line_len: 0,
            #[cfg(feature = "desktop")]
            catalog_post: [0; 32],
            #[cfg(feature = "desktop")]
            catalog_post_len: 0,
            #[cfg(feature = "desktop")]
            catalog_apps: [EMPTY_CATALOG_APP; MAX_CATALOG_APPS],
            #[cfg(feature = "desktop")]
            catalog_app_count: 0,
            #[cfg(feature = "desktop")]
            catalog_loaded: false,
            #[cfg(feature = "desktop")]
            launchpad_visible: false,
        }
    }

    fn mark_rect(&mut self, x: u32, y: u32, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        let x1 = x + width;
        let y1 = y + height;
        if !self.dirty {
            self.dirty = true;
            self.dirty_x0 = x;
            self.dirty_y0 = y;
            self.dirty_x1 = x1;
            self.dirty_y1 = y1;
        } else {
            if x < self.dirty_x0 {
                self.dirty_x0 = x;
            }
            if y < self.dirty_y0 {
                self.dirty_y0 = y;
            }
            if x1 > self.dirty_x1 {
                self.dirty_x1 = x1;
            }
            if y1 > self.dirty_y1 {
                self.dirty_y1 = y1;
            }
        }
    }

    fn mark_cell(&mut self, x: usize, y: usize) {
        self.mark_rect(ORIGIN_X + (x as u32) * 8, ORIGIN_Y + (y as u32) * 16, 8, 16);
    }

    fn write_pixel(&self, x: u32, y: u32, color: u32) {
        let offset = ((y as u64) * (self.width as u64) + x as u64) * 4;
        // SAFETY: surface pixels are normal user memory owned by this terminal.
        unsafe { ((self.surface + offset) as *mut u32).write(color) }
    }

    fn clear_surface(&mut self) {
        #[cfg(feature = "desktop")]
        if !self.window_visible {
            return;
        }
        #[cfg(feature = "desktop")]
        {
            let width = (COLS as u32) * 8;
            let height = (ROWS as u32) * 16;
            let mut y = 0u32;
            while y < height {
                let mut x = 0u32;
                while x < width {
                    self.write_pixel(ORIGIN_X + x, ORIGIN_Y + y, PIXEL_BLACK);
                    x += 1;
                }
                y += 1;
            }
            self.mark_rect(ORIGIN_X, ORIGIN_Y, width, height);
        }
        #[cfg(not(feature = "desktop"))]
        {
            let pairs = ((self.width as u64) * (self.height as u64)) / 2;
            let mut index = 0u64;
            while index < pairs {
                // SAFETY: the surface mapping is a contiguous, pixel-aligned
                // normal-memory region; two BGRA pixels fit in each 64-bit store.
                unsafe { ((self.surface + index * 8) as *mut u64).write(BLACK_PAIR) }
                index += 1;
            }
            self.mark_rect(0, 0, self.width, self.height);
        }
    }

    fn draw_cell_char(&mut self, x: usize, y: usize, character: u8) {
        #[cfg(feature = "desktop")]
        if !self.window_visible {
            return;
        }
        let glyph = &font8x16::FONT8X16[glyph_index(character)];
        let base_x = ORIGIN_X + (x as u32) * 8;
        let base_y = ORIGIN_Y + (y as u32) * 16;
        let mut row = 0usize;
        while row < 16 {
            let bits = glyph[row];
            let mut column = 0usize;
            while column < 8 {
                let color = if bits & (1u8 << column) != 0 {
                    PIXEL_WHITE
                } else {
                    PIXEL_BLACK
                };
                self.write_pixel(base_x + column as u32, base_y + row as u32, color);
                column += 1;
            }
            row += 1;
        }
        self.mark_cell(x, y);
    }

    fn draw_cell_plain(&mut self, x: usize, y: usize) {
        let character = self.grid[y * COLS + x];
        self.draw_cell_char(x, y, character);
    }

    fn draw_cursor_bar(&mut self) {
        #[cfg(feature = "desktop")]
        if !self.window_visible {
            return;
        }
        let x = ORIGIN_X + (self.cursor_x as u32) * 8;
        let y = ORIGIN_Y + (self.cursor_y as u32) * 16 + 14;
        let mut row = 0u32;
        while row < 2 {
            let mut column = 0u32;
            while column < 8 {
                self.write_pixel(x + column, y + row, PIXEL_CURSOR);
                column += 1;
            }
            row += 1;
        }
        self.mark_cell(self.cursor_x, self.cursor_y);
    }

    fn erase_cursor_bar(&mut self) {
        let x = self.cursor_x;
        let y = self.cursor_y;
        self.draw_cell_plain(x, y);
    }

    #[cfg(feature = "desktop")]
    fn fill_rect(&mut self, x: u32, y: u32, width: u32, height: u32, color: u32) {
        let mut row = 0u32;
        while row < height {
            let mut column = 0u32;
            while column < width {
                if x + column < self.width && y + row < self.height {
                    self.write_pixel(x + column, y + row, color);
                }
                column += 1;
            }
            row += 1;
        }
        self.mark_rect(x, y, width, height);
    }

    #[cfg(feature = "desktop")]
    fn draw_text(&mut self, x: u32, y: u32, text: &[u8], color: u32) {
        let mut index = 0usize;
        while index < text.len() {
            let glyph = &font8x16::FONT8X16[glyph_index(text[index])];
            let mut row = 0usize;
            while row < 16 {
                let bits = glyph[row];
                let mut column = 0usize;
                while column < 8 {
                    if bits & (1u8 << column) != 0 {
                        let px = x + (index as u32) * 8 + column as u32;
                        let py = y + row as u32;
                        if px < self.width && py < self.height {
                            self.write_pixel(px, py, color);
                        }
                    }
                    column += 1;
                }
                row += 1;
            }
            index += 1;
        }
        self.mark_rect(x, y, (text.len() as u32) * 8, 16);
    }

    #[cfg(feature = "desktop")]
    fn draw_glyph_scaled(&mut self, x: u32, y: u32, character: u8, scale: u32, color: u32) {
        let glyph = &font8x16::FONT8X16[glyph_index(character)];
        let mut row = 0usize;
        while row < 16 {
            let bits = glyph[row];
            let mut column = 0usize;
            while column < 8 {
                if bits & (1u8 << column) != 0 {
                    let mut dy = 0u32;
                    while dy < scale {
                        let mut dx = 0u32;
                        while dx < scale {
                            let px = x + (column as u32) * scale + dx;
                            let py = y + (row as u32) * scale + dy;
                            if px < self.width && py < self.height {
                                self.write_pixel(px, py, color);
                            }
                            dx += 1;
                        }
                        dy += 1;
                    }
                }
                column += 1;
            }
            row += 1;
        }
        self.mark_rect(x, y, 8 * scale, 16 * scale);
    }

    #[cfg(feature = "desktop")]
    fn launchpad_app_at(&self, x: i32, y: i32) -> Option<usize> {
        if self.catalog_app_count == 0 || self.catalog_capture {
            return None;
        }
        let mut index = 0usize;
        while index < self.catalog_app_count {
            let column = (index % 3) as u32;
            let row = (index / 3) as u32;
            let left = (LAUNCHPAD_X + column * LAUNCHPAD_STRIDE_X) as i32;
            let top = (LAUNCHPAD_Y + row * LAUNCHPAD_STRIDE_Y) as i32;
            if self.in_rect(
                x,
                y,
                left,
                top,
                LAUNCHPAD_TILE_W as i32,
                LAUNCHPAD_TILE_H as i32,
            ) {
                return Some(index);
            }
            index += 1;
        }
        None
    }

    #[cfg(feature = "desktop")]
    fn draw_launchpad(&mut self) {
        self.fill_rect(0, 0, self.width, self.height, 0xFF0B1118);
        let mut y = 0u32;
        while y < 52 {
            let level = 10 + (y * 14) / 52;
            let color = 0xFF00_0000 | (level << 16) | ((level + 6) << 8) | (level + 18);
            self.fill_rect(0, y, self.width, 1, color);
            y += 1;
        }
        self.fill_rect(0, 52, self.width, 1, 0xFF3B_A7FF);
        self.draw_text(24, 18, b"Applications", 0xFFE6_EDF3);
        self.draw_text(430, 18, b"Capax Apps", 0xFF3B_A7FF);
        self.fill_rect(532, 10, 92, 32, 0xFF2B4A6B);
        self.fill_rect(533, 11, 90, 30, 0xFF132235);
        self.draw_text(548, 18, b"Refresh", 0xFFE6_EDF3);
        if self.catalog_capture && self.catalog_app_count == 0 {
            self.draw_text(230, 190, b"Loading applications...", 0xFF9F_B2C8);
        } else if self.catalog_app_count == 0 {
            self.draw_text(190, 176, b"No applications installed", 0xFFE6_EDF3);
            self.draw_text(138, 204, b"Add bundles under /Applications", 0xFF8A_98A8);
        } else {
            let mut index = 0usize;
            while index < self.catalog_app_count {
                let column = (index % 3) as u32;
                let row = (index / 3) as u32;
                let x = LAUNCHPAD_X + column * LAUNCHPAD_STRIDE_X;
                let y = LAUNCHPAD_Y + row * LAUNCHPAD_STRIDE_Y;
                self.fill_rect(x, y, LAUNCHPAD_TILE_W, LAUNCHPAD_TILE_H, 0xFF2B4A6B);
                self.fill_rect(
                    x + 1,
                    y + 1,
                    LAUNCHPAD_TILE_W - 2,
                    LAUNCHPAD_TILE_H - 2,
                    0xFF132235,
                );
                self.fill_rect(x + 47, y + 12, 56, 56, 0xFF1E4F7A);
                self.fill_rect(x + 48, y + 13, 54, 54, 0xFF16436B);
                let app = self.catalog_apps[index];
                let glyph = if app.glyph >= 0x20 && app.glyph <= 0x7e {
                    app.glyph
                } else {
                    b'?'
                };
                self.draw_glyph_scaled(x + 63, y + 16, glyph, 3, 0xFFFF_FFFF);
                let name_len = if app.name_len > 16 { 16 } else { app.name_len };
                if name_len > 0 {
                    let text_width = (name_len as u32) * 8;
                    let text_x = x + (LAUNCHPAD_TILE_W - text_width) / 2;
                    self.draw_text(text_x, y + 80, &app.name[..name_len], 0xFFE6_EDF3);
                }
                index += 1;
            }
        }
        self.draw_text(24, 448, b"Click an app; click outside or Esc to close", 0xFF8A_98A8);
    }

    #[cfg(feature = "desktop")]
    fn open_launchpad(&mut self, shell_input: u32) {
        let start_query = !self.catalog_loaded && !self.catalog_capture;
        if start_query {
            self.catalog_capture = true;
            self.catalog_phase = 0;
            self.catalog_line_len = 0;
            self.catalog_post_len = 0;
            self.catalog_app_count = 0;
        }
        self.launchpad_visible = true;
        self.window_visible = false;
        self.pointer_hide();
        self.draw_desktop();
        self.pointer_show();
        send_bytes(b"capax-terminal: launchpad open\n");
        if start_query {
            self.send_command(shell_input, b"apps --catalog\n");
        }
    }

    #[cfg(feature = "desktop")]
    fn close_launchpad(&mut self) {
        if !self.launchpad_visible {
            return;
        }
        self.launchpad_visible = false;
        self.window_visible = true;
        self.pointer_hide();
        self.draw_desktop();
        self.render_screen();
        self.pointer_show();
    }

    #[cfg(feature = "desktop")]
    fn refresh_launchpad(&mut self, shell_input: u32) {
        if self.catalog_capture {
            return;
        }
        self.catalog_loaded = false;
        self.catalog_capture = true;
        self.catalog_phase = 0;
        self.catalog_line_len = 0;
        self.catalog_post_len = 0;
        self.catalog_app_count = 0;
        self.pointer_hide();
        self.draw_desktop();
        self.pointer_show();
        send_bytes(b"capax-terminal: launchpad refresh\n");
        self.send_command(shell_input, b"apps --catalog\n");
    }

    #[cfg(feature = "desktop")]
    fn launch_catalog_app(&mut self, index: usize, shell_input: u32) {
        if index >= self.catalog_app_count {
            return;
        }
        let app = self.catalog_apps[index];
        if app.path_len == 0 || app.path_len > 240 {
            return;
        }
        let mut command = [0u8; 256];
        let prefix = b"open ";
        command[..prefix.len()].copy_from_slice(prefix);
        command[prefix.len()..prefix.len() + app.path_len]
            .copy_from_slice(&app.path[..app.path_len]);
        let end = prefix.len() + app.path_len;
        command[end] = b'\n';
        let length = end + 1;
        self.close_launchpad();
        send_bytes(b"capax-terminal: launchpad launch ");
        send_bytes(&app.name[..app.name_len]);
        send_bytes(b"\n");
        self.pointer_hide();
        let mut position = 0usize;
        while position < length {
            let byte = command[position];
            self.echo_input(byte);
            let _ = rt::endpoint_send_blocking(shell_input, &rt::input_message(byte));
            position += 1;
        }
        self.pointer_show();
    }

    #[cfg(feature = "desktop")]
    fn launchpad_key(&mut self, code: u16, value: u32, shell_input: u32) {
        if value == 0 {
            return;
        }
        if code == 1 {
            self.close_launchpad();
            return;
        }
        if code >= 2 && code <= 7 {
            let index = (code - 2) as usize;
            if index < self.catalog_app_count {
                self.launch_catalog_app(index, shell_input);
            }
        }
    }

    #[cfg(feature = "desktop")]
    fn catalog_add_line(&mut self, line: &[u8]) {
        if line.len() < 5 || &line[..5] != b"@APP|" {
            return;
        }
        let mut fields = line[5..].split(|byte| *byte == b'|');
        let name = match fields.next() {
            Some(value) => value,
            None => return,
        };
        let path = match fields.next() {
            Some(value) => value,
            None => return,
        };
        let glyph = fields.next().unwrap_or(b"");
        if name.is_empty() || path.is_empty() || self.catalog_app_count >= MAX_CATALOG_APPS {
            return;
        }
        let mut app = EMPTY_CATALOG_APP;
        app.name_len = if name.len() > 31 { 31 } else { name.len() };
        app.name[..app.name_len].copy_from_slice(&name[..app.name_len]);
        app.path_len = if path.len() > 159 { 159 } else { path.len() };
        app.path[..app.path_len].copy_from_slice(&path[..app.path_len]);
        app.glyph = if glyph.is_empty() {
            app.name[0]
        } else {
            glyph[0]
        };
        self.catalog_apps[self.catalog_app_count] = app;
        self.catalog_app_count += 1;
    }

    #[cfg(feature = "desktop")]
    fn catalog_finish(&mut self) {
        self.catalog_capture = false;
        self.catalog_phase = 0;
        self.catalog_line_len = 0;
        self.catalog_post_len = 0;
        self.catalog_loaded = true;
        send_bytes(b"capax-terminal: catalog apps=");
        print_u32(self.catalog_app_count as u32);
        send_bytes(b"\n");
        if self.launchpad_visible {
            self.draw_desktop();
        }
    }

    #[cfg(feature = "desktop")]
    fn catalog_byte(&mut self, byte: u8) {
        if self.catalog_phase == 2 {
            if self.catalog_post_len < self.catalog_post.len() {
                self.catalog_post[self.catalog_post_len] = byte;
                self.catalog_post_len += 1;
            } else {
                let mut index = 1usize;
                while index < self.catalog_post.len() {
                    self.catalog_post[index - 1] = self.catalog_post[index];
                    index += 1;
                }
                self.catalog_post[self.catalog_post.len() - 1] = byte;
            }
            if self.catalog_post[..self.catalog_post_len].ends_with(b"capax-sh> ")
                || self.catalog_post[..self.catalog_post_len].ends_with(b"capax> ")
            {
                self.catalog_finish();
            }
            return;
        }
        if byte == b'\n' {
            let mut length = self.catalog_line_len;
            if length > 0 && self.catalog_line[length - 1] == b'\r' {
                length -= 1;
            }
            let mut line = [0u8; 256];
            line[..length].copy_from_slice(&self.catalog_line[..length]);
            self.catalog_line_len = 0;
            if self.catalog_phase == 0 {
                if line[..length].ends_with(b"@BEGIN") {
                    self.catalog_phase = 1;
                } else if line[..length].starts_with(b"capax-u:")
                    || contains_bytes(&line[..length], b"unknown utility")
                    || contains_bytes(&line[..length], b"unknown command")
                    || contains_bytes(&line[..length], b"not found")
                {
                    self.catalog_phase = 2;
                    self.catalog_post_len = 0;
                    self.catalog_app_count = 0;
                }
            } else if self.catalog_phase == 1 {
                if line[..length] == *b"@END" {
                    self.catalog_phase = 2;
                    self.catalog_post_len = 0;
                } else if line[..length].starts_with(b"@APP|") {
                    self.catalog_add_line(&line[..length]);
                }
            }
        } else if self.catalog_line_len < self.catalog_line.len() {
            self.catalog_line[self.catalog_line_len] = byte;
            self.catalog_line_len += 1;
        }
    }

    #[cfg(feature = "desktop")]
    fn draw_desktop(&mut self) {
        // Wallpaper: dark vertical gradient, deep blue at the top.
        let mut y = 0u32;
        while y < self.height {
            let level = 8 + (y * 18) / self.height;
            let color = 0xFF00_0000 | (level << 16) | ((level + 4) << 8) | (level + 14);
            self.fill_rect(0, y, self.width, 1, color);
            y += 1;
        }
        let panel = 0xFF16_212F;
        let panel_dark = 0xFF10_161F;
        let border = 0xFF33_4A66;
        let title = 0xFF22_364F;
        let text = 0xFFE6_EDF3;
        let dim = 0xFF8A_98A8;
        let accent = 0xFF3B_A7FF;

        // Top panel and bottom taskbar.
        self.fill_rect(0, 0, self.width, 28, panel);
        self.fill_rect(0, 28, self.width, 1, accent);
        self.fill_rect(0, 452, self.width, 28, panel_dark);
        self.fill_rect(0, 452, self.width, 1, border);
        self.draw_text(14, 6, b"capax", text);
        self.draw_text(70, 6, b"desktop", accent);
        self.draw_text(212, 6, b"QEMU arm64", dim);
        self.draw_text(548, 6, b"640x480", dim);
        self.draw_text(14, 460, b"capax desktop", text);
        self.draw_text(520, 460, b"QEMU virt", dim);

        // Desktop icons (decorative launcher).
        let icon_x = 18u32;
        let icon_w = 40u32;
        self.fill_rect(icon_x, 52, icon_w, 32, border);
        self.fill_rect(icon_x + 2, 54, icon_w - 4, 6, title);
        self.fill_rect(icon_x + 2, 60, icon_w - 4, 22, PIXEL_BLACK);
        self.draw_text(icon_x + 8, 64, b">_", 0xFF00_FF66);
        self.draw_text(10, 90, b"Terminal", text);
        self.fill_rect(10, 108, 64, 1, accent);

        self.fill_rect(icon_x + 2, 140, 20, 8, 0xFFD68A28);
        self.fill_rect(icon_x, 146, icon_w, 22, 0xFFE7A93A);
        self.draw_text(icon_x + 18, 150, b"F", 0xFF3A2600);
        self.draw_text(14, 174, b"Files", text);

        self.fill_rect(icon_x, 220, icon_w, 28, border);
        self.fill_rect(icon_x + 3, 223, icon_w - 6, 18, 0xFF0B2233);
        self.fill_rect(icon_x + 12, 248, 16, 6, border);
        self.draw_text(icon_x + 14, 225, b">", accent);
        self.draw_text(10, 264, b"System", text);

        // POSIX shell launcher: switches the terminal's native shell to the
        // C POSIX shell (the native shell owns the POSIX service endpoints).
        self.fill_rect(icon_x, 292, icon_w, 32, border);
        self.fill_rect(icon_x + 2, 294, icon_w - 4, 6, title);
        self.fill_rect(icon_x + 2, 300, icon_w - 4, 22, 0xFF103322);
        self.draw_text(icon_x + 13, 302, b"P", accent);
        self.draw_text(10, 330, b"POSIX", text);

        // Applications launcher: a small 3x3 app grid, like a Launchpad.
        self.fill_rect(icon_x, 368, icon_w, 32, border);
        let mut grid_row = 0u32;
        while grid_row < 3 {
            let mut grid_col = 0u32;
            while grid_col < 3 {
                self.fill_rect(
                    21 + grid_col * 11,
                    373 + grid_row * 8,
                    7,
                    5,
                    accent,
                );
                grid_col += 1;
            }
            grid_row += 1;
        }
        self.draw_text(10, 410, b"Apps", text);

        if self.launchpad_visible {
            self.draw_launchpad();
            return;
        }
        if self.window_visible {
            // Terminal window shadow, frame, title bar and black interior.
            self.fill_rect(94, 42, 528, 348, 0xFF05_070A);
            self.fill_rect(88, 36, 528, 348, border);
            self.fill_rect(92, 40, 520, 20, title);
            self.fill_rect(96, 60, 512, 320, PIXEL_BLACK);
            self.draw_text(102, 42, b"Terminal - capax shell", text);
            self.fill_rect(564, 44, 10, 10, 0xFF4CAF50);
            self.fill_rect(580, 44, 10, 10, 0xFFFFC107);
            self.fill_rect(596, 44, 10, 10, 0xFFE53935);
        }
    }

    #[cfg(feature = "desktop")]
    fn read_pixel(&self, x: u32, y: u32) -> u32 {
        let offset = ((y as u64) * (self.width as u64) + x as u64) * 4;
        // SAFETY: the caller checks bounds and the surface is normal user memory.
        unsafe { ((self.surface + offset) as *const u32).read() }
    }

    #[cfg(feature = "desktop")]
    fn pointer_mark(&mut self) {
        let x0 = self.pointer_x.clamp(0, self.width as i32);
        let y0 = self.pointer_y.clamp(0, self.height as i32);
        let x1 = (self.pointer_x + POINTER_W).clamp(0, self.width as i32);
        let y1 = (self.pointer_y + POINTER_H).clamp(0, self.height as i32);
        if x1 > x0 && y1 > y0 {
            self.mark_rect(x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32);
        }
    }

    #[cfg(feature = "desktop")]
    fn pointer_hide(&mut self) {
        if self.pointer_hidden {
            return;
        }
        let origin_x = self.pointer_x;
        let origin_y = self.pointer_y;
        let mut py = 0i32;
        while py < POINTER_H {
            let mut px = 0i32;
            while px < POINTER_W {
                let x = origin_x + px;
                let y = origin_y + py;
                if x >= 0 && y >= 0 && x < self.width as i32 && y < self.height as i32 {
                    let color = self.pointer_under[(py * POINTER_W + px) as usize];
                    self.write_pixel(x as u32, y as u32, color);
                }
                px += 1;
            }
            py += 1;
        }
        self.pointer_hidden = true;
        self.pointer_mark();
    }

    #[cfg(feature = "desktop")]
    fn pointer_show(&mut self) {
        if !self.pointer_hidden {
            return;
        }
        let origin_x = self.pointer_x;
        let origin_y = self.pointer_y;
        let mut py = 0i32;
        while py < POINTER_H {
            let mut px = 0i32;
            while px < POINTER_W {
                let x = origin_x + px;
                let y = origin_y + py;
                if x >= 0 && y >= 0 && x < self.width as i32 && y < self.height as i32 {
                    self.pointer_under[(py * POINTER_W + px) as usize] =
                        self.read_pixel(x as u32, y as u32);
                    if POINTER_BITS[py as usize] & (1u16 << (POINTER_W as u16 - 1 - px as u16)) != 0
                    {
                        self.write_pixel(x as u32, y as u32, PIXEL_WHITE);
                    }
                }
                px += 1;
            }
            py += 1;
        }
        self.pointer_hidden = false;
        self.pointer_mark();
    }

    #[cfg(feature = "desktop")]
    fn pointer_move(&mut self, dx: i32, dy: i32) {
        let max_x = self.width as i32 - POINTER_W;
        let max_y = self.height as i32 - POINTER_H;
        let next_x = (self.pointer_x + dx).clamp(0, max_x);
        let next_y = (self.pointer_y + dy).clamp(0, max_y);
        if next_x == self.pointer_x && next_y == self.pointer_y && !self.pointer_hidden {
            return;
        }
        self.pointer_hide();
        self.pointer_x = next_x;
        self.pointer_y = next_y;
        self.pointer_show();
    }

    #[cfg(feature = "desktop")]
    fn in_rect(&self, x: i32, y: i32, left: i32, top: i32, width: i32, height: i32) -> bool {
        x >= left && y >= top && x < left + width && y < top + height
    }

    #[cfg(feature = "desktop")]
    fn hide_window(&mut self) {
        if !self.window_visible {
            return;
        }
        self.window_visible = false;
        self.pointer_hide();
        self.draw_desktop();
        self.pointer_show();
    }

    #[cfg(feature = "desktop")]
    fn show_window(&mut self) {
        if self.window_visible {
            return;
        }
        self.window_visible = true;
        self.pointer_hide();
        self.draw_desktop();
        self.render_screen();
        self.pointer_show();
    }

    #[cfg(feature = "desktop")]
    fn send_command(&self, shell_input: u32, bytes: &[u8]) {
        let mut index = 0usize;
        while index < bytes.len() {
            let _ = rt::endpoint_send_blocking(shell_input, &rt::input_message(bytes[index]));
            index += 1;
        }
    }

    #[cfg(feature = "desktop")]
    fn pointer_click(&mut self, code: u16, value: u32, shell_input: u32) {
        if code != 0x110 || value != 1 {
            return;
        }
        let x = self.pointer_x;
        let y = self.pointer_y;
        if self.launchpad_visible {
            if self.in_rect(x, y, 532, 10, 92, 32) {
                self.refresh_launchpad(shell_input);
            } else if let Some(index) = self.launchpad_app_at(x, y) {
                self.launch_catalog_app(index, shell_input);
            } else {
                self.close_launchpad();
            }
            return;
        }
        if self.window_visible
            && (self.in_rect(x, y, 596, 44, 10, 10) || self.in_rect(x, y, 580, 44, 10, 10))
        {
            self.hide_window();
            return;
        }
        if self.in_rect(x, y, 8, 48, 72, 60) {
            self.show_window();
            return;
        }
        if self.in_rect(x, y, 8, 128, 72, 64) {
            self.show_window();
            self.send_command(shell_input, b"ls\n");
            return;
        }
        if self.in_rect(x, y, 8, 208, 72, 68) {
            self.show_window();
            self.send_command(shell_input, b"help\n");
        }
        if self.in_rect(x, y, 8, 288, 72, 64) {
            self.show_window();
            self.send_command(shell_input, b"run sh\n");
        }
        if self.in_rect(x, y, 8, 360, 72, 70) {
            self.open_launchpad(shell_input);
        }
    }

    #[cfg(not(feature = "desktop"))]
    fn pointer_hide(&mut self) {}

    #[cfg(not(feature = "desktop"))]
    fn pointer_show(&mut self) {}

    fn push_history_row(&mut self) {
        let slot = (self.history_start + self.history_count) % HISTORY_ROWS;
        let destination = slot * COLS;
        let mut column = 0usize;
        while column < COLS {
            self.history[destination + column] = self.grid[column];
            column += 1;
        }
        if self.history_count < HISTORY_ROWS {
            self.history_count += 1;
        } else {
            self.history_start = (self.history_start + 1) % HISTORY_ROWS;
        }
    }

    fn history_char(&self, index: usize, column: usize) -> u8 {
        if index >= self.history_count {
            return b' ';
        }
        let slot = (self.history_start + index) % HISTORY_ROWS;
        self.history[slot * COLS + column]
    }

    /// Render either the live screen (offset 0) or a scrollback view built from
    /// the saved rows plus the live grid. Used for paging and after returning
    /// from a history view; normal live output remains incremental.
    fn render_screen(&mut self) {
        #[cfg(feature = "desktop")]
        if !self.window_visible {
            return;
        }
        self.clear_surface();
        let start = self.history_count.saturating_sub(self.scroll_offset);
        let mut y = 0usize;
        while y < ROWS {
            let global = start + y;
            let mut x = 0usize;
            while x < COLS {
                let character = if global < self.history_count {
                    self.history_char(global, x)
                } else {
                    let live = global - self.history_count;
                    if live < ROWS {
                        self.grid[live * COLS + x]
                    } else {
                        b' '
                    }
                };
                self.draw_cell_char(x, y, character);
                x += 1;
            }
            y += 1;
        }
        if self.scroll_offset == 0 {
            self.draw_cursor_bar();
        }
    }

    fn snap_to_live(&mut self) {
        if self.scroll_offset != 0 {
            self.scroll_offset = 0;
            self.render_screen();
        }
    }

    fn page_up(&mut self) {
        let next = if self.scroll_offset + ROWS < self.history_count {
            self.scroll_offset + ROWS
        } else {
            self.history_count
        };
        if next != self.scroll_offset {
            self.scroll_offset = next;
            self.render_screen();
            send_bytes(SCROLL_UP);
        }
    }

    fn page_down(&mut self) {
        let next = self.scroll_offset.saturating_sub(ROWS);
        if next != self.scroll_offset {
            self.scroll_offset = next;
            self.render_screen();
            send_bytes(SCROLL_DOWN);
        }
    }

    fn scroll(&mut self) {
        self.push_history_row();
        let mut row = 1usize;
        while row < ROWS {
            let source = row * COLS;
            let destination = (row - 1) * COLS;
            let mut column = 0usize;
            while column < COLS {
                self.grid[destination + column] = self.grid[source + column];
                column += 1;
            }
            row += 1;
        }
        let last = (ROWS - 1) * COLS;
        let mut column = 0usize;
        while column < COLS {
            self.grid[last + column] = b' ';
            column += 1;
        }
        self.cursor_y = ROWS - 1;
        self.render_screen();
    }

    fn advance_cursor(&mut self) {
        self.cursor_x += 1;
        if self.cursor_x >= COLS {
            self.cursor_x = 0;
            self.cursor_y += 1;
            if self.cursor_y >= ROWS {
                self.scroll();
            }
        }
    }

    fn append_line(&mut self, byte: u8) {
        if self.line_len < LINE_BYTES {
            self.line[self.line_len] = byte;
            self.line_len += 1;
        }
    }

    fn check_prompt(&mut self) {
        if !self.prompt_announced
            && self.line_len == PROMPT.len()
            && &self.line[..self.line_len] == PROMPT
        {
            self.prompt_announced = true;
            send_bytes(PROMPT_MARK);
        }
    }

    fn flush_line(&mut self) {
        if self.line_len > 0 {
            send_bytes(OUT_PREFIX);
            send_bytes(&self.line[..self.line_len]);
            send_bytes(b"\n");
        }
        self.line_len = 0;
        self.prompt_announced = false;
    }

    fn output_byte(&mut self, byte: u8) {
        self.snap_to_live();
        match byte {
            b'\n' => {
                self.erase_cursor_bar();
                self.flush_line();
                self.cursor_x = 0;
                self.cursor_y += 1;
                if self.cursor_y >= ROWS {
                    self.scroll();
                }
                self.draw_cursor_bar();
            }
            b'\r' => {
                self.erase_cursor_bar();
                self.cursor_x = 0;
                self.draw_cursor_bar();
            }
            0x08 => {
                self.erase_cursor_bar();
                if self.cursor_x > 0 {
                    self.cursor_x -= 1;
                }
                if self.line_len > 0 {
                    self.line_len -= 1;
                }
                self.draw_cursor_bar();
            }
            0x20..=0x7e => {
                self.erase_cursor_bar();
                self.grid[self.cursor_y * COLS + self.cursor_x] = byte;
                self.draw_cell_plain(self.cursor_x, self.cursor_y);
                self.append_line(byte);
                self.check_prompt();
                self.advance_cursor();
                self.draw_cursor_bar();
            }
            _ => {}
        }
    }

    fn commit(&mut self, damage: u32) {
        if !self.dirty {
            return;
        }
        let x = self.dirty_x0;
        let y = self.dirty_y0;
        let width = self.dirty_x1 - x;
        let height = self.dirty_y1 - y;
        self.dirty = false;
        if width == 0 || height == 0 {
            return;
        }
        dsb();
        let message = rt::display_damage_message(x, y, width, height);
        let _ = rt::endpoint_send_blocking(damage, &message);
    }

    fn echo_input(&mut self, byte: u8) {
        self.snap_to_live();
        match byte {
            b'\n' => {
                self.erase_cursor_bar();
                self.cursor_x = 0;
                self.cursor_y += 1;
                if self.cursor_y >= ROWS {
                    self.scroll();
                }
                self.draw_cursor_bar();
            }
            b'\r' => {
                self.erase_cursor_bar();
                self.cursor_x = 0;
                self.draw_cursor_bar();
            }
            0x08 => {
                self.erase_cursor_bar();
                if self.cursor_x > 0 {
                    self.cursor_x -= 1;
                }
                self.draw_cursor_bar();
            }
            0x20..=0x7e => {
                self.erase_cursor_bar();
                self.grid[self.cursor_y * COLS + self.cursor_x] = byte;
                self.draw_cell_plain(self.cursor_x, self.cursor_y);
                self.advance_cursor();
                self.draw_cursor_bar();
            }
            _ => {}
        }
    }

    fn key(&mut self, code: u16, value: u32, shell_input: u32) {
        if value != 0 {
            if code == 104 {
                self.page_up();
                return;
            }
            if code == 109 {
                self.page_down();
                return;
            }
        }
        if code == 42 || code == 54 {
            self.shift = value != 0;
            return;
        }
        if value == 0 {
            return;
        }
        self.snap_to_live();
        if let Some(byte) = key_to_ascii(code, self.shift) {
            self.echo_input(byte);
            let _ = rt::endpoint_send_blocking(shell_input, &rt::input_message(byte));
        }
    }
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    send_bytes(START);
    let input_events = rt::BOOTSTRAP_CAP0;
    let control = rt::BOOTSTRAP_CAP1;
    let mut filesystem_request = match rt::cap_dup(rt::BOOTSTRAP_CAP2, rt::RIGHTS_SEND) {
        Ok(duplicate) => {
            let _ = rt::cap_revoke(duplicate);
            rt::BOOTSTRAP_CAP2
        }
        Err(_) => 0,
    };
    let mut filesystem_reply = match rt::cap_dup(rt::BOOTSTRAP_CAP3, rt::RIGHTS_RECV) {
        Ok(duplicate) => {
            let _ = rt::cap_revoke(duplicate);
            rt::BOOTSTRAP_CAP3
        }
        Err(_) => 0,
    };
    if filesystem_request == 0 || filesystem_reply == 0 {
        filesystem_request = 0;
        filesystem_reply = 0;
    }
    let net_request = match rt::cap_dup(rt::BOOTSTRAP_CAP4, rt::RIGHTS_SEND) {
        Ok(duplicate) => {
            let _ = rt::cap_revoke(duplicate);
            rt::BOOTSTRAP_CAP4
        }
        Err(_) => 0,
    };
    let net_reply = match rt::cap_dup(rt::BOOTSTRAP_CAP5, rt::RIGHTS_RECV) {
        Ok(duplicate) => {
            let _ = rt::cap_revoke(duplicate);
            rt::BOOTSTRAP_CAP5
        }
        Err(_) => 0,
    };

    let surface_message = match rt::endpoint_recv_cap_blocking(control) {
        Ok(received) => received,
        Err(_) => fail(),
    };
    let (width, height) = match rt::display_surface(&surface_message.message) {
        Some(dimensions) => dimensions,
        None => fail(),
    };
    if width != WIDTH || height != HEIGHT || surface_message.capability == 0 {
        fail();
    }
    let surface_handle = surface_message.capability;
    let surface = match rt::dma_map(surface_handle) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    let damage_message = match rt::endpoint_recv_cap_blocking(control) {
        Ok(received) => received,
        Err(_) => fail(),
    };
    if damage_message.message.tag != rt::MSG_DISPLAY_DAMAGE_ENDPOINT
        || damage_message.capability == 0
    {
        fail();
    }
    let damage = damage_message.capability;
    send_bytes(SURFACE_PREFIX);
    print_u32(width);
    send_bytes(b"x");
    print_u32(height);
    send_bytes(b"\n");

    let mut terminal = Terminal::new(surface);
    #[cfg(feature = "desktop")]
    terminal.draw_desktop();
    terminal.clear_surface();
    terminal.draw_cursor_bar();
    terminal.pointer_show();
    terminal.commit(damage);

    let shell_input = match rt::endpoint_create() {
        Ok(handle) => handle,
        Err(_) => fail(),
    };
    // The shell gets a send-only terminal output handle. It can write to the
    // terminal's output stream but cannot receive the raw key events that share
    // this endpoint.
    let shell_output = match rt::cap_dup(input_events, rt::RIGHTS_SEND | rt::RIGHTS_DUPLICATE) {
        Ok(handle) => handle,
        Err(_) => fail(),
    };
    #[cfg(feature = "posix-shell")]
    let shell_image: &[u8] = b"poshell";
    #[cfg(not(feature = "posix-shell"))]
    let shell_image: &[u8] = b"shell";
    let shell_caps = [
        shell_output,
        shell_input,
        filesystem_request,
        filesystem_reply,
        net_request,
        net_reply,
    ];
    let _shell = match rt::spawn_caps(shell_image, &shell_caps) {
        Ok(handle) => handle,
        Err(_) => match rt::spawn_caps(b"shell", &shell_caps) {
            Ok(handle) => handle,
            Err(_) => fail(),
        },
    };
    send_bytes(READY);

    loop {
        let message = match rt::endpoint_recv_blocking(input_events) {
            Ok(message) => message,
            Err(_) => fail(),
        };
        if message.tag == rt::MSG_OUTPUT {
            terminal.pointer_hide();
            let mut buffer = [0u8; 52];
            let count = rt::output_bytes(&message, &mut buffer);
            let mut index = 0usize;
            while index < count {
                #[cfg(feature = "desktop")]
                if terminal.catalog_capture {
                    terminal.catalog_byte(buffer[index]);
                    index += 1;
                    continue;
                }
                terminal.output_byte(buffer[index]);
                index += 1;
            }
            terminal.pointer_show();
            terminal.commit(damage);
        } else if message.tag == rt::MSG_INPUT_EVENT {
            if let Some((kind, code, value)) = rt::input_event(&message) {
                #[cfg(feature = "desktop")]
                {
                    if kind == 2 && (code == 0 || code == 1) {
                        let delta = value as i32;
                        terminal.pointer_move(
                            if code == 0 { delta } else { 0 },
                            if code == 1 { delta } else { 0 },
                        );
                        terminal.commit(damage);
                    } else if kind == 1 && code >= 0x110 {
                        terminal.pointer_click(code, value, shell_input);
                        terminal.commit(damage);
                    } else if kind == 1 {
                        if terminal.launchpad_visible {
                            terminal.pointer_hide();
                            terminal.launchpad_key(code, value, shell_input);
                            terminal.pointer_show();
                        } else if terminal.window_visible {
                            terminal.pointer_hide();
                            terminal.key(code, value, shell_input);
                            terminal.pointer_show();
                        }
                        terminal.commit(damage);
                    }
                }
                #[cfg(not(feature = "desktop"))]
                {
                    if kind == 1 {
                        terminal.key(code, value, shell_input);
                        terminal.commit(damage);
                    }
                }
            }
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
