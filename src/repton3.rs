//! BBC Micro Repton 3 binary pack loader & pack registry.
//!
//! Supports authentic 9,760-byte (`0x2620`) BBC Micro Repton 3 pack files (8 screens of
//! 28×24 tiles, passwords, time limits, up to 4 transporters per screen, per-screen 4-colour
//! palettes, and 48 custom 16×32 MODE 5 sprites).
//!
//! Built-in packs:
//! - Repton 1 (classic 12-screen A–L game, handled directly by the Repton 1 engine path)
//! - Prelude (Repton 3 Easy, 8 screens A–H)
//! - Toccata (Repton 3 Medium, 8 screens A–H)
//! - Finale (Repton 3 Hard, 8 screens A–H)
//!
//! Plus automatic discovery of any external 9,760-byte BBC Repton 3 pack files placed in
//! `~/Library/Application Support/BBC Repton/packs/`.

use std::fs;
use std::path::PathBuf;

pub const R3_FILE_SIZE: usize = 0x2620; // 9,760 bytes
pub const R3_NUM_MAPS: usize = 8;
pub const R3_MAP_W: usize = 28;
pub const R3_MAP_H: usize = 24;
pub const R3_NUM_SPRITES: usize = 48;

/// Repton 3 object / sprite IDs (0..=47), matching the exact BBC Repton 3 table.
#[allow(dead_code)]
pub mod r3_obj {
    pub const ROCK: u8 = 0;
    pub const DIAMOND: u8 = 1;
    pub const GROUND1: u8 = 2;
    pub const GROUND2: u8 = 3;
    pub const TIME_CAPSULE: u8 = 4;
    pub const SKULL: u8 = 5;
    pub const EMPTY: u8 = 6;
    pub const WALL: u8 = 7;
    pub const WALL_WEST: u8 = 8;
    pub const WALL_EAST: u8 = 9;
    pub const WALL_NORTH: u8 = 10;
    pub const WALL_SOUTH: u8 = 11;
    pub const WALL_NW: u8 = 12;
    pub const WALL_NE: u8 = 13;
    pub const WALL_SW: u8 = 14;
    pub const WALL_SE: u8 = 15;
    pub const FILLED_WALL: u8 = 16;
    pub const FILLED_NW: u8 = 17;
    pub const FILLED_NE: u8 = 18;
    pub const FILLED_SW: u8 = 19;
    pub const FILLED_SE: u8 = 20;
    pub const WALL_MIRROR: u8 = 21;
    pub const SAFE: u8 = 22;
    pub const CAGE: u8 = 23;
    pub const EGG: u8 = 24;
    pub const KEY: u8 = 25;
    pub const FUNGUS: u8 = 26;
    pub const TIMEBOMB: u8 = 27;
    pub const TRANSPORTER: u8 = 28;
    pub const CROWN: u8 = 29;
    pub const REPTON: u8 = 30;
    pub const SPIRIT: u8 = 31;

    // Dynamic animation sprites (32..=47)
    pub const SPIRIT2: u8 = 32;
    pub const MONSTER: u8 = 33;
    pub const MONSTER2: u8 = 34;
    pub const REPTON_LOOK_LEFT: u8 = 35;
    pub const REPTON_LOOK_RIGHT: u8 = 36;
    pub const REPTON_RIGHT_1: u8 = 37;
    pub const REPTON_RIGHT_2: u8 = 38;
    pub const REPTON_RIGHT_3: u8 = 39;
    pub const REPTON_RIGHT_4: u8 = 40;
    pub const REPTON_LEFT_1: u8 = 41;
    pub const REPTON_LEFT_2: u8 = 42;
    pub const REPTON_LEFT_3: u8 = 43;
    pub const REPTON_LEFT_4: u8 = 44;
    pub const REPTON_UP_1: u8 = 45;
    pub const REPTON_UP_2: u8 = 46;
    pub const BROKEN_EGG: u8 = 47;

    #[inline]
    pub fn is_wall(id: u8) -> bool {
        (WALL..=WALL_MIRROR).contains(&id)
    }

    #[inline]
    pub fn is_earth(id: u8) -> bool {
        id == GROUND1 || id == GROUND2
    }

    #[inline]
    pub fn is_passable_by_spirit(id: u8) -> bool {
        id == EMPTY || id == GROUND1 || id == GROUND2
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transporter {
    pub src_x: u8,
    pub src_y: u8,
    pub dst_x: u8,
    pub dst_y: u8,
}

#[derive(Clone, Debug)]
pub struct Repton3Level {
    pub password: String,
    pub time_limit: u32,
    pub palette: [u8; 4],
    pub transporters: Vec<Transporter>,
    pub tiles: [u8; R3_MAP_W * R3_MAP_H],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackCollection {
    Repton1,
    Repton3,
    AroundTheWorld,
    LifeOfRepton,
    ThruTime,
    Custom,
}

impl PackCollection {
    pub fn short_label(self) -> &'static str {
        match self {
            PackCollection::Repton1 => "Repton 1",
            PackCollection::Repton3 => "Repton 3",
            PackCollection::AroundTheWorld => "Around World",
            PackCollection::LifeOfRepton => "Life of Repton",
            PackCollection::ThruTime => "Thru' Time",
            PackCollection::Custom => "Custom",
        }
    }

    pub fn full_name(self) -> &'static str {
        match self {
            PackCollection::Repton1 => "Repton 1",
            PackCollection::Repton3 => "Repton 3",
            PackCollection::AroundTheWorld => "Around the World",
            PackCollection::LifeOfRepton => "The Life of Repton",
            PackCollection::ThruTime => "Repton Thru' Time",
            PackCollection::Custom => "Custom Pack",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Repton3Pack {
    /// Stable lowercase slug used for progress persistence (e.g. `"prelude"`).
    pub id: String,
    /// Display name shown in the UI (e.g. `"Prelude"`).
    pub name: String,
    /// Parent game collection (Repton 3, Around the World, Life of Repton, Thru' Time, Custom).
    pub collection: PackCollection,
    /// 8 screens (A–H).
    pub levels: Vec<Repton3Level>,
    /// 48 authentic BBC MODE 5 sprites, 128 bytes each (4×4 character cells, 8 bytes/cell).
    pub sprites: Vec<[u8; 128]>,
}

/// Top-level game pack entry: either the original 12-screen Repton 1 or a Repton 3 pack.
#[derive(Clone, Debug)]
pub enum GamePack {
    Repton1,
    Repton3(Box<Repton3Pack>),
}

impl GamePack {
    pub fn id(&self) -> &str {
        match self {
            GamePack::Repton1 => "repton1",
            GamePack::Repton3(p) => &p.id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            GamePack::Repton1 => "Repton 1",
            GamePack::Repton3(p) => &p.name,
        }
    }

    pub fn collection(&self) -> PackCollection {
        match self {
            GamePack::Repton1 => PackCollection::Repton1,
            GamePack::Repton3(p) => p.collection,
        }
    }

    pub fn subtitle(&self) -> &str {
        match self {
            GamePack::Repton1 => "Original 12 Screens (A-L)",
            GamePack::Repton3(p) => match p.id.as_str() {
                "prelude" => "Repton 3 Easy (A-H)",
                "toccata" => "Repton 3 Medium (A-H)",
                "finale" => "Repton 3 Hard (A-H)",
                _ => match p.collection {
                    PackCollection::AroundTheWorld => "Around the World in 40 Screens (A-H)",
                    PackCollection::LifeOfRepton => "The Life of Repton (A-H)",
                    PackCollection::ThruTime => "Repton Thru' Time (A-H)",
                    _ => "Repton 3 Pack (A-H)",
                },
            },
        }
    }

    pub fn num_levels(&self) -> usize {
        match self {
            GamePack::Repton1 => 12,
            GamePack::Repton3(p) => p.levels.len(),
        }
    }

    pub fn as_repton3(&self) -> Option<&Repton3Pack> {
        match self {
            GamePack::Repton3(p) => Some(p),
            GamePack::Repton1 => None,
        }
    }
}

/// Extract `len` bits starting at bit `shift` from byte `v`.
#[inline]
fn bit_field(v: u8, shift: u8, len: u8) -> u8 {
    (v >> shift) & ((1u8 << len) - 1)
}

impl Repton3Pack {
    /// Parse a standard 9,760-byte (`0x2620`) BBC Micro Repton 3 binary pack file.
    pub fn from_bbc_bytes(
        id: String,
        name: String,
        collection: PackCollection,
        data: &[u8],
    ) -> Result<Self, String> {
        if data.len() != R3_FILE_SIZE {
            return Err(format!(
                "Invalid BBC Repton 3 pack size: expected {} bytes, got {}",
                R3_FILE_SIZE,
                data.len()
            ));
        }

        let mut levels = Vec::with_capacity(R3_NUM_MAPS);

        for i in 0..R3_NUM_MAPS {
            // Password at 0x0000 + i*8 (XORed with 63 - ptr, terminated by '\r')
            let mut pw_bytes = Vec::with_capacity(8);
            for ptr in (i * 8..).take(8) {
                let b = data[ptr] ^ ((63 - ptr) as u8);
                if b == b'\r' || b == 0 {
                    break;
                }
                if (0x20..=0x7E).contains(&b) {
                    pw_bytes.push(b);
                }
            }
            let password = if pw_bytes.is_empty() {
                ((b'A' + i as u8) as char).to_string()
            } else {
                String::from_utf8_lossy(&pw_bytes).into_owned()
            };

            // Time limit at 0x0040 + i*2 (u16 LE)
            let tm_ptr = 0x0040 + i * 2;
            let time_limit = u16::from_le_bytes([data[tm_ptr], data[tm_ptr + 1]]) as u32;

            // Transporters at 0x0060 + i*16 (up to 4 entries, 0xFF = unused)
            let tr_ptr = 0x0060 + i * 16;
            let mut transporters = Vec::new();
            for t in 0..4 {
                let sx = data[tr_ptr + t * 4];
                if sx == 0xFF {
                    continue;
                }
                let sy = data[tr_ptr + t * 4 + 1];
                let dx = data[tr_ptr + t * 4 + 2];
                let dy = data[tr_ptr + t * 4 + 3];
                if (sx as usize) < R3_MAP_W
                    && (sy as usize) < R3_MAP_H
                    && (dx as usize) < R3_MAP_W
                    && (dy as usize) < R3_MAP_H
                {
                    transporters.push(Transporter {
                        src_x: sx,
                        src_y: sy,
                        dst_x: dx,
                        dst_y: dy,
                    });
                }
            }

            // 4-colour BBC palette at 0x00E0 + i*4
            let pal_ptr = 0x00E0 + i * 4;
            let palette = [
                data[pal_ptr] & 7,
                data[pal_ptr + 1] & 7,
                data[pal_ptr + 2] & 7,
                data[pal_ptr + 3] & 7,
            ];

            // 5-bit packed 28×24 map at 0x0100 + i*420 (8 cells per 5 bytes)
            let mut map_ptr = 0x0100 + i * 420;
            let mut tiles = [r3_obj::EMPTY; R3_MAP_W * R3_MAP_H];
            for l in (0..(R3_MAP_W * R3_MAP_H)).step_by(8) {
                let raw = [
                    data[map_ptr],
                    data[map_ptr + 1],
                    data[map_ptr + 2],
                    data[map_ptr + 3],
                    data[map_ptr + 4],
                ];
                map_ptr += 5;

                tiles[l] = bit_field(raw[0], 0, 5);
                tiles[l + 1] = (bit_field(raw[1], 0, 2) << 3) | bit_field(raw[0], 5, 3);
                tiles[l + 2] = bit_field(raw[1], 2, 5);
                tiles[l + 3] = (bit_field(raw[2], 0, 4) << 1) | bit_field(raw[1], 7, 1);
                tiles[l + 4] = (bit_field(raw[3], 0, 1) << 4) | bit_field(raw[2], 4, 4);
                tiles[l + 5] = bit_field(raw[3], 1, 5);
                tiles[l + 6] = (bit_field(raw[4], 0, 3) << 2) | bit_field(raw[3], 6, 2);
                tiles[l + 7] = bit_field(raw[4], 3, 5);
            }

            levels.push(Repton3Level {
                password,
                time_limit,
                palette,
                transporters,
                tiles,
            });
        }

        // 48 MODE 5 sprites at 0x0E20 (128 bytes each)
        let mut sprites = Vec::with_capacity(R3_NUM_SPRITES);
        let mut sp_ptr = 0x0E20;
        for _ in 0..R3_NUM_SPRITES {
            let mut sp = [0u8; 128];
            sp.copy_from_slice(&data[sp_ptr..sp_ptr + 128]);
            sp_ptr += 128;
            sprites.push(sp);
        }

        Ok(Self {
            id,
            name,
            collection,
            levels,
            sprites,
        })
    }
}

/// Directory where users can drop additional 9,760-byte BBC Repton 3 pack files.
pub fn user_packs_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("BBC Repton")
            .join("packs"),
    )
}

/// Load all built-in packs (Repton 1, Repton 3, Around the World in 40 Screens,
/// The Life of Repton, Repton Thru' Time) plus any valid 9,760-byte BBC Repton 3
/// pack files found in `~/Library/Application Support/BBC Repton/packs/`.
pub fn load_all_packs() -> Vec<GamePack> {
    let mut packs = vec![GamePack::Repton1];

    let builtins: [(&str, &str, PackCollection, &[u8]); 18] = [
        // Repton 3 (Original — 24 screens)
        ("prelude", "Prelude", PackCollection::Repton3, include_bytes!("../assets/repton3/prelude.bbc")),
        ("toccata", "Toccata", PackCollection::Repton3, include_bytes!("../assets/repton3/toccata.bbc")),
        ("finale", "Finale", PackCollection::Repton3, include_bytes!("../assets/repton3/finale.bbc")),
        // Around the World in 40 Screens (40 screens)
        ("america", "America", PackCollection::AroundTheWorld, include_bytes!("../assets/repton3/america.bbc")),
        ("arctic", "Arctic", PackCollection::AroundTheWorld, include_bytes!("../assets/repton3/arctic.bbc")),
        ("orient", "Orient", PackCollection::AroundTheWorld, include_bytes!("../assets/repton3/orient.bbc")),
        ("oceans", "Oceans", PackCollection::AroundTheWorld, include_bytes!("../assets/repton3/oceans.bbc")),
        ("africa", "Africa", PackCollection::AroundTheWorld, include_bytes!("../assets/repton3/africa.bbc")),
        // The Life of Repton (40 screens)
        ("baby", "Baby", PackCollection::LifeOfRepton, include_bytes!("../assets/repton3/baby.bbc")),
        ("school", "School", PackCollection::LifeOfRepton, include_bytes!("../assets/repton3/school.bbc")),
        ("teens", "Teens", PackCollection::LifeOfRepton, include_bytes!("../assets/repton3/teens.bbc")),
        ("work", "Work", PackCollection::LifeOfRepton, include_bytes!("../assets/repton3/work.bbc")),
        ("oap", "OAP", PackCollection::LifeOfRepton, include_bytes!("../assets/repton3/oap.bbc")),
        // Repton Thru' Time (40 screens)
        ("prehistory", "Prehistory", PackCollection::ThruTime, include_bytes!("../assets/repton3/prehistory.bbc")),
        ("egypt", "Egypt", PackCollection::ThruTime, include_bytes!("../assets/repton3/egypt.bbc")),
        ("victoria", "Victoria", PackCollection::ThruTime, include_bytes!("../assets/repton3/victoria.bbc")),
        ("now", "Now", PackCollection::ThruTime, include_bytes!("../assets/repton3/now.bbc")),
        ("future", "Future", PackCollection::ThruTime, include_bytes!("../assets/repton3/future.bbc")),
    ];

    for (id, name, col, bytes) in builtins {
        if let Ok(pack) = Repton3Pack::from_bbc_bytes(id.to_string(), name.to_string(), col, bytes) {
            packs.push(GamePack::Repton3(Box::new(pack)));
        }
    }

    // Discover external BBC Repton 3 pack files
    if let Some(dir) = user_packs_dir() {
        if let Ok(entries) = fs::read_dir(&dir) {
            let mut files: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_file())
                .collect();
            files.sort();

            for path in files {
                let Ok(meta) = fs::metadata(&path) else {
                    continue;
                };
                if meta.len() as usize != R3_FILE_SIZE {
                    continue;
                }
                let Ok(bytes) = fs::read(&path) else {
                    continue;
                };
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("custom");
                let id: String = stem
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() {
                            c.to_ascii_lowercase()
                        } else {
                            '_'
                        }
                    })
                    .collect();
                if id.is_empty() || packs.iter().any(|p| p.id() == id) {
                    continue;
                }
                let display_name = title_case(stem);
                if let Ok(pack) =
                    Repton3Pack::from_bbc_bytes(id, display_name, PackCollection::Custom, &bytes)
                {
                    packs.push(GamePack::Repton3(Box::new(pack)));
                }
            }
        }
    }

    packs
}

fn title_case(raw: &str) -> String {
    let mut out = String::new();
    let mut cap_next = true;
    for ch in raw.chars() {
        if ch == '_' || ch == '-' {
            out.push(' ');
            cap_next = true;
        } else if cap_next {
            out.push(ch.to_ascii_uppercase());
            cap_next = false;
        } else {
            out.push(ch);
        }
    }
    if out.is_empty() {
        "Custom Pack".to_string()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_repton3_packs_decode_cleanly() {
        let packs = load_all_packs();
        assert!(packs.len() >= 19, "Expected 19 built-in packs (156 screens)");
        assert_eq!(packs[0].id(), "repton1");
        assert_eq!(packs[1].id(), "prelude");
        assert_eq!(packs[4].id(), "america");
        assert_eq!(packs[9].id(), "baby");
        assert_eq!(packs[14].id(), "prehistory");

        let prelude = packs[1].as_repton3().expect("prelude is Repton 3");
        assert_eq!(prelude.levels.len(), 8);
        assert_eq!(prelude.sprites.len(), 48);
        assert_eq!(prelude.levels[0].password, "PRELUDE");
        assert_eq!(prelude.levels[0].time_limit, 9500);
        assert_eq!(prelude.levels[2].password, "MORNING");
        assert_eq!(prelude.levels[2].transporters.len(), 4);
        assert_eq!(prelude.levels[7].password, "TOBACCO");

        // Verify every level across all 18 built-in Repton 3 packs (144 screens) has a Repton start
        for pack in &packs[1..19] {
            let r3 = pack.as_repton3().unwrap();
            assert_eq!(r3.levels.len(), 8);
            for (idx, lvl) in r3.levels.iter().enumerate() {
                let repton_count = lvl
                    .tiles
                    .iter()
                    .filter(|&&t| t == r3_obj::REPTON)
                    .count();
                assert_eq!(
                    repton_count, 1,
                    "Pack {} level {} should have exactly 1 Repton start",
                    r3.name, idx
                );
            }
        }
    }
}
