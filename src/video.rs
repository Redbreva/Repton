//! Authentic BBC Micro MODE 5 (32-column) framebuffer & renderer.
//!
//! Repton configures the 6845 CRTC for 32 characters per row × 32 rows in MODE 5:
//! - Screen RAM: 8192 bytes (`$6000..$7FFF`), 256 bytes per character row, 8 bytes per character cell.
//! - Native pixels: 128 × 256 (4 pixels per byte, 2 bits per pixel).
//! - BBC Micro CRT aspect ratio: MODE 5 pixels are 2:1 wide, so 128×256 renders as 256×256 square
//!   centered inside a 320×256 4:3 CRT frame.
//! - At integer 3× scale: 768×768 centered inside 960×768 (with 96px black CRT side borders),
//!   plus a 64px function key strip at the bottom -> total window 960×832.

use crate::assets::{CHAR_LOOKUP, FINISHED_GFX, REPTON_LOGO, SPRITE_RAM};

pub const WIN_W: usize = 960;
pub const GAME_H: usize = 768;
pub const STRIP_H: usize = 64;
pub const WIN_H: usize = GAME_H + STRIP_H;

/// Horizontal border on each side to center the 768×768 Repton viewport in the 960×768 4:3 frame.
const VIEWPORT_X0: usize = (WIN_W - 768) / 2; // 96

/// BBC Micro 8 physical RGB colours.
pub const BBC_RGB: [u32; 8] = [
    0x0000_0000, // 0: Black
    0x00FF_0000, // 1: Red
    0x0000_FF00, // 2: Green
    0x00FF_FF00, // 3: Yellow
    0x0000_00FF, // 4: Blue
    0x00FF_00FF, // 5: Magenta
    0x0000_FFFF, // 6: Cyan
    0x00FF_FFFF, // 7: White
];

/// Colour masks corresponding to text control codes $80..$83 (`data_screen_colour_masks`).
pub const COLOUR_MASKS: [u8; 4] = [0x00, 0x0F, 0xF0, 0xFF];

/// Authentic 8 KB BBC Micro MODE 5 screen memory + 6845 hardware scroll start + 4-entry palette.
pub struct BbcScreen {
    /// 8192 bytes representing `$6000..$7FFF` (offset 0 = `$6000`).
    pub vram: [u8; 8192],
    /// Hardware scroll start offset within `vram` (0..8192, multiple of 8).
    pub start_offset: usize,
    /// Logical colour (0..4) -> physical BBC colour (0..8).
    pub palette: [u8; 4],
    /// Current text cursor (0..32, 0..32) and colour mask (`0x00/0x0F/0xF0/0xFF`).
    pub cursor_x: usize,
    pub cursor_y: usize,
    pub colour_mask: u8,
}

impl Default for BbcScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl BbcScreen {
    pub fn new() -> Self {
        Self {
            vram: [0; 8192],
            start_offset: 0,
            palette: [0, 1, 3, 2], // Default Repton palette: Black, Red, Yellow, Green
            cursor_x: 0,
            cursor_y: 0,
            colour_mask: 0xFF,
        }
    }

    pub fn clear(&mut self) {
        self.vram.fill(0);
        self.start_offset = 0;
        self.cursor_x = 0;
        self.cursor_y = 0;
        self.colour_mask = 0xFF;
    }

    /// Reset to Repton's default game palette: Black, Red, Yellow, Green.
    pub fn reset_default_palette(&mut self) {
        self.palette = [0, 1, 3, 2];
    }

    /// Set logical colour 1 to the level-specific physical colour (`SCREEN_COLOURS[level]`).
    pub fn set_level_palette(&mut self, physical_col1: u8) {
        self.palette = [0, physical_col1 & 7, 3, 2];
    }

    /// Set full 4-colour BBC palette (used by Repton 3 levels).
    pub fn set_r3_palette(&mut self, pal: [u8; 4]) {
        self.palette = [pal[0] & 7, pal[1] & 7, pal[2] & 7, pal[3] & 7];
    }

    /// Set mini-map palette: Black, Red, Yellow, Cyan (`fn_default_palette_with_cyan`).
    pub fn set_minimap_palette(&mut self) {
        self.palette = [0, 1, 3, 6];
    }

    /// Compute byte offset in `vram` for screen character cell `(x, y)` (0..32, 0..32).
    #[inline]
    pub fn cell_offset(&self, x: usize, y: usize) -> usize {
        (self.start_offset + (y & 31) * 256 + (x & 31) * 8) & 0x1FFF
    }

    /// Scroll hardware start address by `delta_bytes` (wrapping within 8192 bytes).
    pub fn scroll(&mut self, delta_bytes: isize) {
        self.start_offset = ((self.start_offset as isize + delta_bytes).rem_euclid(8192)) as usize;
    }

    /// Write an 8-byte tile from `SPRITE_RAM` (tile index `tile_id`) to screen cell `(x, y)` with `mask`.
    pub fn draw_tile_masked(&mut self, x: usize, y: usize, tile_id: u8, mask: u8) {
        let src = (tile_id as usize) * 8;
        if src + 8 > SPRITE_RAM.len() {
            return;
        }
        let dst = self.cell_offset(x, y);
        for i in 0..8 {
            self.vram[(dst + i) & 0x1FFF] = SPRITE_RAM[src + i] & mask;
        }
    }

    /// Write an 8-byte tile from `SPRITE_RAM` directly (unmasked) to screen cell `(x, y)`.
    #[inline]
    pub fn draw_tile(&mut self, x: usize, y: usize, tile_id: u8) {
        self.draw_tile_masked(x, y, tile_id, 0xFF);
    }

    /// Blank (zero) a single 8-byte screen cell `(x, y)`.
    #[inline]
    pub fn blank_cell(&mut self, x: usize, y: usize) {
        let dst = self.cell_offset(x, y);
        for i in 0..8 {
            self.vram[(dst + i) & 0x1FFF] = 0;
        }
    }

    /// Draw a crisp MODE 5 right-pointing Play triangle (`▶`) at cell `(x, y)` with `colour_mask`.
    pub fn draw_play_arrow(&mut self, x: usize, y: usize, colour_mask: u8) {
        // 4 pixels wide × 8 scanlines tall triangle (bits 3..0 = pixels 0..3; duplicated in high/low nibbles)
        const ROWS: [u8; 8] = [0x88, 0xCC, 0xEE, 0xFF, 0xFF, 0xEE, 0xCC, 0x88];
        let dst = self.cell_offset(x, y);
        for (i, &b) in ROWS.iter().enumerate() {
            self.vram[(dst + i) & 0x1FFF] = b & colour_mask;
        }
    }

    /// Draw a crisp MODE 5 left-pointing triangle (`◀`) at cell `(x, y)` with `colour_mask`.
    pub fn draw_left_arrow(&mut self, x: usize, y: usize, colour_mask: u8) {
        const ROWS: [u8; 8] = [0x11, 0x33, 0x77, 0xFF, 0xFF, 0x77, 0x33, 0x11];
        let dst = self.cell_offset(x, y);
        for (i, &b) in ROWS.iter().enumerate() {
            self.vram[(dst + i) & 0x1FFF] = b & colour_mask;
        }
    }

    /// Write an arbitrary 8-byte MODE 5 cell directly to screen cell `(cx, cy)`.
    #[inline]
    pub fn draw_raw_cell(&mut self, cx: usize, cy: usize, cell: &[u8; 8]) {
        let dst = self.cell_offset(cx, cy);
        for (i, &b) in cell.iter().enumerate() {
            self.vram[(dst + i) & 0x1FFF] = b;
        }
    }

    /// Write a single 8-byte character cell `(px, py)` (each `0..4`) from a 128-byte BBC Repton 3 sprite
    /// to screen cell `(cx, cy)`.
    #[inline]
    pub fn draw_r3_cell(&mut self, cx: usize, cy: usize, sprite: &[u8; 128], px: usize, py: usize) {
        let src = (py * 4 + px) * 8;
        let dst = self.cell_offset(cx, cy);
        for i in 0..8 {
            self.vram[(dst + i) & 0x1FFF] = sprite[src + i];
        }
    }

    /// Draw a full 4×4 (128-byte) BBC Repton 3 MODE 5 sprite at screen cell `(sx, sy)`, clipped to 32×32.
    pub fn draw_r3_sprite_4x4(&mut self, sx: isize, sy: isize, sprite: &[u8; 128]) {
        for py in 0..4isize {
            let cy = sy + py;
            if !(0..32).contains(&cy) {
                continue;
            }
            for px in 0..4isize {
                let cx = sx + px;
                if !(0..32).contains(&cx) {
                    continue;
                }
                self.draw_r3_cell(cx as usize, cy as usize, sprite, px as usize, py as usize);
            }
        }
    }

    /// Draw a bright MODE 5 player position marker (cyan/yellow diamond) at cell `(x, y)`.
    pub fn draw_minimap_marker(&mut self, x: usize, y: usize, bright: bool) {
        // MODE 5 pixel encoding: high nibble = bit 1, low nibble = bit 0 of 4 pixels per byte.
        // 0xFF = all 4 pixels colour 3 (Cyan); 0xF0 = colour 2 (Yellow).
        const BRIGHT_ROWS: [u8; 8] = [0x66, 0xFF, 0xFF, 0xF0, 0xF0, 0xFF, 0xFF, 0x66];
        const DIM_ROWS: [u8; 8] = [0x60, 0xF0, 0x99, 0x00, 0x00, 0x99, 0xF0, 0x60];
        let pattern = if bright { &BRIGHT_ROWS } else { &DIM_ROWS };
        let dst = self.cell_offset(x, y);
        for (i, &b) in pattern.iter().enumerate() {
            self.vram[(dst + i) & 0x1FFF] = b;
        }
    }

    /// Draw a 4×4 sprite from `SPRITE_RAM` starting at `sprite_offset` (rows separated by `0x140`)
    /// at screen cell coordinates `(sx, sy)`, clipped to the 32×32 visible screen.
    pub fn draw_sprite_4x4(&mut self, sx: isize, sy: isize, sprite_offset: usize) {
        for row in 0..4isize {
            let cy = sy + row;
            if !(0..32).contains(&cy) {
                continue;
            }
            let row_src = sprite_offset + (row as usize) * 0x140;
            for col in 0..4isize {
                let cx = sx + col;
                if !(0..32).contains(&cx) {
                    continue;
                }
                let src = row_src + (col as usize) * 8;
                if src + 8 > SPRITE_RAM.len() {
                    continue;
                }
                let dst = self.cell_offset(cx as usize, cy as usize);
                for i in 0..8 {
                    self.vram[(dst + i) & 0x1FFF] = SPRITE_RAM[src + i];
                }
            }
        }
    }

    /// Blank a 4×4 sprite region at screen cell coordinates `(sx, sy)`, clipped to 32×32.
    pub fn blank_sprite_4x4(&mut self, sx: isize, sy: isize) {
        for row in 0..4isize {
            let cy = sy + row;
            if !(0..32).contains(&cy) {
                continue;
            }
            for col in 0..4isize {
                let cx = sx + col;
                if !(0..32).contains(&cx) {
                    continue;
                }
                self.blank_cell(cx as usize, cy as usize);
            }
        }
    }

    /// Draw the 32×6 tile REPTON logo starting at row `start_y` (`1` on status/HS, `3` on name entry).
    pub fn draw_repton_logo(&mut self, start_y: usize) {
        self.draw_repton_logo_shifted(start_y, 0);
    }

    /// Draw the 32×6 tile REPTON logo shifted left by `shift_left` columns so cols `30..=31`
    /// stay completely free for a non-overlapping `+` or `2` badge.
    pub fn draw_repton_logo_shifted(&mut self, start_y: usize, shift_left: usize) {
        self.colour_mask = 0x0F; // Red on Black
        for row in 0..6usize {
            for col in shift_left..32usize {
                let tile = REPTON_LOGO[row * 32 + col];
                self.draw_tile_masked(col - shift_left, start_y + row, tile, self.colour_mask);
            }
            for col in (32 - shift_left)..32usize {
                self.blank_cell(col, start_y + row);
            }
        }
    }

    /// Copy the 768-byte "REPTON has been FINISHED" graphic to rows 5..8 (`$6500..$67FF`).
    pub fn draw_finished_banner(&mut self) {
        self.vram[0x0500..0x0800].copy_from_slice(&FINISHED_GFX);
    }

    fn advance_cursor(&mut self) {
        self.cursor_x += 1;
        if self.cursor_x >= 32 {
            self.cursor_x = 0;
            self.cursor_y = (self.cursor_y + 1) & 31;
        }
    }

    /// Print a single Repton character/control byte (`fn_print_character_to_screen`).
    /// - `0x0D`: newline
    /// - `0x80..=0x83`: set colour mask (`0x00, 0x0F, 0xF0, 0xFF`)
    /// - `0x20..=0x7E`: lookup in `CHAR_LOOKUP` and draw tile with `colour_mask`
    pub fn print_byte(&mut self, ch: u8) {
        if ch == 0x0D {
            self.cursor_x = 0;
            self.cursor_y = (self.cursor_y + 1) & 31;
            return;
        }
        if ch >= 0x80 {
            self.colour_mask = COLOUR_MASKS[(ch & 3) as usize];
            return;
        }
        if (0x20..=0x7E).contains(&ch) {
            let tile = CHAR_LOOKUP[(ch - 0x20) as usize];
            self.draw_tile_masked(self.cursor_x, self.cursor_y, tile, self.colour_mask);
            self.advance_cursor();
        }
    }

    /// Write a slice of Repton text bytes (may contain `$80..$83` colour codes) at `(x, y)`.
    pub fn write_bytes(&mut self, x: usize, y: usize, bytes: &[u8]) {
        self.cursor_x = x;
        self.cursor_y = y;
        for &b in bytes {
            if b == 0x0D {
                break;
            }
            self.print_byte(b);
        }
    }

    /// Write an ASCII string at `(x, y)` using current `colour_mask`.
    pub fn write_str(&mut self, x: usize, y: usize, s: &str) {
        self.cursor_x = x;
        self.cursor_y = y;
        for b in s.bytes() {
            self.print_byte(b);
        }
    }

    /// Write a 6-digit decimal number with leading zeros suppressed (except last digit),
    /// matching `fn_write_3_byte_display_value_to_screen`.
    pub fn write_number(&mut self, x: usize, y: usize, value: u32) {
        let s = format!("{:06}", value.min(999_999));
        let bytes = s.as_bytes();
        self.cursor_x = x;
        self.cursor_y = y;
        let mut started = false;
        for (i, &b) in bytes.iter().enumerate() {
            if b != b'0' || i == 5 {
                started = true;
            }
            if started {
                self.print_byte(b);
            }
        }
    }

    /// Perform one pass of Repton's authentic pixel-dissolve effect (`fn_dissolve_screen`),
    /// ANDing every byte in screen RAM with pseudo-random bytes.
    pub fn dissolve_pass(&mut self, rng: &mut u32) {
        for byte in self.vram.iter_mut() {
            *rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            let mask = (*rng >> 16) as u8;
            *byte &= mask;
        }
    }

    /// Render the 32×32 MODE 5 screen into the top `WIN_W × GAME_H` area of `fb`.
    pub fn present(&self, fb: &mut [u32]) {
        // Fill CRT side borders with black (logical colour 0? On real BBC, border is always black)
        for y in 0..GAME_H {
            let row = &mut fb[y * WIN_W..y * WIN_W + WIN_W];
            row[..VIEWPORT_X0].fill(0);
            row[VIEWPORT_X0 + 768..WIN_W].fill(0);
        }

        let pal: [u32; 4] = [
            BBC_RGB[(self.palette[0] & 7) as usize],
            BBC_RGB[(self.palette[1] & 7) as usize],
            BBC_RGB[(self.palette[2] & 7) as usize],
            BBC_RGB[(self.palette[3] & 7) as usize],
        ];

        // 32 character rows × 8 scanlines = 256 native scanlines, each scaled 3× vertically -> 768px
        for char_row in 0..32usize {
            let row_base = (self.start_offset + char_row * 256) & 0x1FFF;
            for scan in 0..8usize {
                let native_y = char_row * 8 + scan;
                let dst_y0 = native_y * 3;

                // Decode 128 native pixels across 32 character columns, each scaled 6× horizontally -> 768px
                let mut line_buf = [0u32; 768];
                for char_col in 0..32usize {
                    let b = self.vram[(row_base + char_col * 8 + scan) & 0x1FFF];
                    let p0 = pal[(((b >> 6) & 2) | ((b >> 3) & 1)) as usize];
                    let p1 = pal[(((b >> 5) & 2) | ((b >> 2) & 1)) as usize];
                    let p2 = pal[(((b >> 4) & 2) | ((b >> 1) & 1)) as usize];
                    let p3 = pal[(((b >> 3) & 2) | (b & 1)) as usize];
                    let x0 = char_col * 24;
                    line_buf[x0..x0 + 6].fill(p0);
                    line_buf[x0 + 6..x0 + 12].fill(p1);
                    line_buf[x0 + 12..x0 + 18].fill(p2);
                    line_buf[x0 + 18..x0 + 24].fill(p3);
                }

                for dy in 0..3usize {
                    let dst_row = (dst_y0 + dy) * WIN_W + VIEWPORT_X0;
                    fb[dst_row..dst_row + 768].copy_from_slice(&line_buf);
                }
            }
        }
    }
}
