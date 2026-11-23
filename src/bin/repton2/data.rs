//! Authentic BBC Micro Repton 2 (1985, Tim Tyler / Superior Software) binary asset decoder.
//!
//! Decodes all 16 interconnected 32×32 screens (A–P), 64 cross-screen transporters,
//! 42 jigsaw puzzle pieces, per-screen palettes, rock-rolling curvedness table,
//! authentic 4×8 MODE 5 subtile graphics (including all 42 puzzle piece tiles),
//! playing sprites (Repton, Monsters, Spirits, Meteors, Death explosions), and
//! 2-channel in-game music directly from `assets/repton2/repton2.bin`.
//!
//! Binary layout reference: Gerald J. Holdsworth's *Decoding Repton* &
//! `gfoot/repton2disassembly` (load address `$0D00`).

pub const NUM_SCREENS: usize = 16;
pub const NUM_TRANSPORTERS: usize = 64;
pub const NUM_PUZZLE_PIECES: usize = 42;
pub const START_X: usize = 16;
pub const START_Y: usize = 7;

const LOAD_ADDR: usize = 0x0D00;
const REPTON2_BIN: &[u8] = include_bytes!("../../../assets/repton2/repton2.bin");

#[inline]
fn at(addr: usize) -> u8 {
    REPTON2_BIN[addr - LOAD_ADDR]
}

/// Repton 2 object IDs (`0..=31`, plus `32..=73` for the 42 jigsaw puzzle pieces).
#[allow(dead_code)]
pub mod r2_obj {
    pub const EMPTY_0: u8 = 0;
    pub const EMPTY_1: u8 = 1;
    pub const EMPTY: u8 = 2;
    pub const EARTH_1: u8 = 3;
    pub const EARTH_2: u8 = 4;
    pub const EARTH_3: u8 = 5;
    pub const DIAMOND: u8 = 6;
    pub const KEY: u8 = 7;
    pub const SKULL: u8 = 8;
    /// On Screen A (`screen == 0`), tile 9 is the Finish / Starport goal; on Screens B–P it spawns a Spirit.
    pub const SPIRIT_OR_FINISH: u8 = 9;
    pub const STATUS_TRIGGER: u8 = 10;
    pub const TRANSPORTER: u8 = 11;
    pub const CAGE: u8 = 12;
    pub const SAFE: u8 = 13;
    pub const ROCK: u8 = 14;
    pub const EGG: u8 = 15;
    pub const WALL_FIRST: u8 = 16;
    pub const FIRST_PUZZLE: u8 = 32;
    pub const REPTON_MARKER: u8 = 0xFF;

    #[inline]
    pub fn is_empty(obj: u8) -> bool {
        obj <= EMPTY
    }

    #[inline]
    pub fn is_earth(obj: u8) -> bool {
        (EARTH_1..=EARTH_3).contains(&obj)
    }

    #[inline]
    pub fn is_wall(obj: u8) -> bool {
        (WALL_FIRST..FIRST_PUZZLE).contains(&obj)
    }

    #[inline]
    pub fn is_puzzle(obj: u8) -> bool {
        (FIRST_PUZZLE..FIRST_PUZZLE + 42).contains(&obj)
    }

    #[inline]
    pub fn is_passable_by_spirit(obj: u8) -> bool {
        is_empty(obj) || is_earth(obj)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct R2Transporter {
    pub src_screen: u8,
    pub src_x: u8,
    pub src_y: u8,
    pub dst_screen: u8,
    pub dst_x: u8,
    pub dst_y: u8,
    pub used: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct R2PuzzlePiece {
    pub screen: u8,
    pub x: u8,
    pub y: u8,
    /// Destination coordinate on Screen A (`10 + dx`, `24 + dy`) where this piece assembles.
    pub dst_x: u8,
    pub dst_y: u8,
    pub collected: bool,
}

/// Decode one 32×8 map strip (`offset_byte` from `0x1B00`).
fn decode_strip(offset_byte: u8) -> [u8; 256] {
    let mut out = [r2_obj::EMPTY; 256];
    if offset_byte >= 0x80 {
        out.fill(offset_byte & 0x1F);
        return out;
    }
    let base = 0x3500 + (offset_byte as usize) * 160;
    let mut dst = 0usize;
    for i in (0..160).step_by(5) {
        let b0 = REPTON2_BIN[base + i];
        let b1 = REPTON2_BIN[base + i + 1];
        let b2 = REPTON2_BIN[base + i + 2];
        let b3 = REPTON2_BIN[base + i + 3];
        let b4 = REPTON2_BIN[base + i + 4];
        out[dst] = b0 & 0x1F;
        out[dst + 1] = ((b1 & 0x03) << 3) | (b0 >> 5);
        out[dst + 2] = (b1 >> 2) & 0x1F;
        out[dst + 3] = ((b2 & 0x0F) << 1) | (b1 >> 7);
        out[dst + 4] = ((b3 & 0x01) << 4) | (b2 >> 4);
        out[dst + 5] = (b3 >> 1) & 0x1F;
        out[dst + 6] = ((b4 & 0x07) << 2) | (b3 >> 6);
        out[dst + 7] = (b4 >> 3) & 0x1F;
        dst += 8;
    }
    out
}

/// Decode all 16 raw 32×32 Repton 2 screens (before placing transporters & puzzle pieces).
pub fn decode_all_screens() -> [[u8; 1024]; NUM_SCREENS] {
    let mut screens = [[r2_obj::EMPTY; 1024]; NUM_SCREENS];
    for (lvl, grid) in screens.iter_mut().enumerate() {
        for strip in 0..4usize {
            let ob = REPTON2_BIN[0x1B00 + lvl * 4 + strip];
            let rows = decode_strip(ob);
            grid[strip * 256..(strip + 1) * 256].copy_from_slice(&rows);
        }
    }
    screens
}

/// Decode all 64 cross-screen transporters from file offset `0x1B40`.
pub fn decode_transporters() -> [R2Transporter; NUM_TRANSPORTERS] {
    let mut out = [R2Transporter {
        src_screen: 0,
        src_x: 0,
        src_y: 0,
        dst_screen: 0,
        dst_x: 0,
        dst_y: 0,
        used: false,
    }; NUM_TRANSPORTERS];
    for (i, tr) in out.iter_mut().enumerate() {
        let p = 0x1B40 + i * 6;
        tr.src_screen = REPTON2_BIN[p] & 0x0F;
        tr.src_x = REPTON2_BIN[p + 1] & 0x1F;
        tr.src_y = REPTON2_BIN[p + 2] & 0x1F;
        tr.dst_screen = REPTON2_BIN[p + 3] & 0x0F;
        tr.dst_x = REPTON2_BIN[p + 4] & 0x1F;
        tr.dst_y = REPTON2_BIN[p + 5] & 0x1F;
    }
    out
}

/// Decode all 42 jigsaw puzzle piece definitions from file offset `0x1CF8`.
pub fn decode_puzzle_pieces() -> [R2PuzzlePiece; NUM_PUZZLE_PIECES] {
    let mut out = [R2PuzzlePiece {
        screen: 0,
        x: 0,
        y: 0,
        dst_x: 10,
        dst_y: 24,
        collected: false,
    }; NUM_PUZZLE_PIECES];
    for (i, pz) in out.iter_mut().enumerate() {
        let p = 0x1CF8 + i * 4;
        let loc = REPTON2_BIN[p + 3];
        pz.screen = REPTON2_BIN[p] & 0x0F;
        pz.x = REPTON2_BIN[p + 1] & 0x1F;
        pz.y = REPTON2_BIN[p + 2] & 0x1F;
        pz.dst_x = 10 + (loc & 0x0F);
        pz.dst_y = 24 + (loc >> 4);
    }
    out
}

/// Authentic BBC Micro 4-colour palette for Repton 2 screen `0..16` (Screens A–P).
pub fn screen_palette(screen: usize) -> [u8; 4] {
    // Base palette: 0=Black, 1=Red, 2=Yellow, 3=Green
    let mut pal = [0u8, 1, 3, 2];
    match screen {
        0 => {
            // Screen A: Blue walls (logical 1 -> 4), Yellow, Green
            let b = at(0x3380);
            pal[(b >> 4) as usize & 3] = b & 7;
        }
        1 => {
            let b = at(0x3381);
            pal[(b >> 4) as usize & 3] = b & 7;
        }
        15 => {
            let b2 = at(0x0EC5 + 2);
            let b3 = at(0x0EC5 + 3);
            pal[(b2 >> 4) as usize & 3] = b2 & 7;
            pal[(b3 >> 4) as usize & 3] = b3 & 7;
        }
        s => {
            let b = at(0x0EC5 + (s & 3));
            pal[(b >> 4) as usize & 3] = b & 7;
        }
    }
    pal
}

/// Authentic rock/egg curvedness lookup (`$0E2E`):
/// `3` = rolls left or right, `2` = rolls left only, `0` = rolls right only, `1` = flat.
#[inline]
pub fn curvedness(obj: u8) -> u8 {
    if (obj as usize) < 28 {
        at(0x0E2E + obj as usize)
    } else {
        1
    }
}

/// Look up the exact 8-byte BBC MODE 5 subtile bitmap for map object `obj` (`0..74`,
/// including all 42 jigsaw puzzle pieces!) at subtile `(px, py)` (`0..4, 0..4`).
pub fn lookup_subtile_bytes(obj: u8, px: usize, py: usize) -> [u8; 8] {
    if obj as usize >= 0x4A {
        return [0u8; 8];
    }
    let idx_addr = 0x2AA0 + (obj as usize) * 16 + (py & 3) * 4 + (px & 3);
    let tile_idx = at(idx_addr) as usize;
    let tile_addr = 0x2F40 + tile_idx * 8;
    let file_off = tile_addr.saturating_sub(LOAD_ADDR);
    if file_off + 8 <= REPTON2_BIN.len() {
        let mut cell = [0u8; 8];
        cell.copy_from_slice(&REPTON2_BIN[file_off..file_off + 8]);
        cell
    } else {
        [0u8; 8]
    }
}

/// Playing sprite descriptors `(mem_addr, size_in_cells)` matching `lut_spriteaddr` / `lut_spritesize`.
pub const PLAYING_SPRITES: [(usize, usize); 31] = [
    (0x38C0, 4), // 00: death5
    (0x38E0, 4), // 01: death4
    (0x3900, 4), // 02: death3
    (0x3920, 2), // 03: death2
    (0x3930, 2), // 04: death1
    (0x3BA0, 2), // 05: death0
    (0x3500, 1), // 06: empty0
    (0x3500, 1), // 07: empty1
    (0x3500, 1), // 08: empty2
    (0x3060, 4), // 09: cracked egg
    (0x2F40, 2), // 0a: spirit0
    (0x2F50, 2), // 0b: spirit1
    (0x2F60, 2), // 0c: spirit2
    (0x2F70, 2), // 0d: spirit3
    (0x3BB0, 2), // 0e: meteor
    (0x3860, 4), // 0f: monster newborn
    (0x3880, 4), // 10: monster0
    (0x38A0, 4), // 11: monster1
    (0x3800, 4), // 12: repton look left
    (0x3820, 4), // 13: repton standing
    (0x3840, 4), // 14: repton look right
    (0x3D00, 4), // 15: repton up/down 0
    (0x3D20, 4), // 16: repton up/down 1
    (0x3D40, 4), // 17: repton right 3
    (0x3D60, 4), // 18: repton right 2
    (0x3D80, 4), // 19: repton right 1
    (0x3DA0, 4), // 1a: repton right 0
    (0x3DC0, 4), // 1b: repton left 0
    (0x3DE0, 4), // 1c: repton left 1
    (0x3E00, 4), // 1d: repton left 2
    (0x3E20, 4), // 1e: repton left 3
];

/// Read an 8-byte MODE 5 cell `(px, py)` of playing sprite `sprite_idx` (`0..31`).
pub fn playing_sprite_cell(sprite_idx: usize, px: usize, py: usize) -> [u8; 8] {
    if sprite_idx >= PLAYING_SPRITES.len() {
        return [0u8; 8];
    }
    let (base_addr, size) = PLAYING_SPRITES[sprite_idx];
    if px >= size || py >= size {
        return [0u8; 8];
    }
    let addr = base_addr + py * 0x140 + px * 8;
    let off = addr.saturating_sub(LOAD_ADDR);
    if off + 8 <= REPTON2_BIN.len() {
        let mut cell = [0u8; 8];
        cell.copy_from_slice(&REPTON2_BIN[off..off + 8]);
        cell
    } else {
        [0u8; 8]
    }
}

/// Authentic BBC Repton 2 in-game music channel 2 (`$0D80`, 128 notes).
pub fn music_ch2(idx: usize) -> u8 {
    at(0x0D80 + (idx & 127))
}

/// Authentic BBC Repton 2 in-game music channel 3 (`$0ED8`, 128 notes).
pub fn music_ch3(idx: usize) -> u8 {
    at(0x0ED8 + (idx & 127))
}
