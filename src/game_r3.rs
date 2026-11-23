//! Repton 3 gameplay engine & authentic BBC MODE 5 renderer for `ReptonGame`.
//!
//! Implements all Repton 3 mechanics on top of the shared 32×32 map (28×24 playable grid
//! centered at `(1..=28, 1..=24)` with a 1-tile solid wall border):
//! - Timebomb win condition (all diamonds/safes/cages collected, then touch Timebomb)
//! - Spirits (left-hand wall-following AI, glide over empty/earth) & Cages (Spirit + Cage -> Diamond)
//! - Fungus (periodic cellular-automaton growth into empty/earth, lethal to Repton & Monsters)
//! - Transporters (paired `(src_x, src_y) -> (dst_x, dst_y)` from level header, updates respawn point)
//! - Skulls (stationary lethal hazard), Crowns (+500 bonus), Time Capsules (reset level timer)
//! - Rocks & Eggs falling/rolling physics with curved tiles & hatched chasing Monsters
//! - Authentic BBC MODE 5 rendering using each pack's own 48 × 128-byte sprites & 4-colour palette

use crate::audio::BbcAudio;
use crate::game::{DissolveTarget, GameMode, InputState, ReptonGame};
use crate::repton3::{r3_obj, Repton3Pack, Transporter, R3_MAP_H, R3_MAP_W};

/// Compass heading for a Spirit (left-hand wall follower).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpiritDir {
    North,
    East,
    South,
    West,
}

impl SpiritDir {
    #[inline]
    pub fn delta(self) -> (i8, i8) {
        match self {
            SpiritDir::North => (0, -1),
            SpiritDir::East => (1, 0),
            SpiritDir::South => (0, 1),
            SpiritDir::West => (-1, 0),
        }
    }

    #[inline]
    pub fn left(self) -> Self {
        match self {
            SpiritDir::North => SpiritDir::West,
            SpiritDir::East => SpiritDir::North,
            SpiritDir::South => SpiritDir::East,
            SpiritDir::West => SpiritDir::South,
        }
    }

    #[inline]
    pub fn right(self) -> Self {
        match self {
            SpiritDir::North => SpiritDir::East,
            SpiritDir::East => SpiritDir::South,
            SpiritDir::South => SpiritDir::West,
            SpiritDir::West => SpiritDir::North,
        }
    }
}

/// Active Spirit entity (128×128 tile coordinates for smooth 4-step movement).
#[derive(Clone, Copy, Debug)]
pub struct Spirit {
    pub active: bool,
    pub xpos: u8,
    pub ypos: u8,
    pub dx: i8,
    pub dy: i8,
    pub dir: SpiritDir,
    pub frame: u8,
}

/// Hatched Egg Monster in Repton 3 (up to 16 active simultaneously).
#[derive(Clone, Copy, Debug, Default)]
pub struct R3Monster {
    pub active: bool,
    pub xpos: u8,
    pub ypos: u8,
    pub dx: i8,
    pub dy: i8,
    pub wait_counter: u8, // 0..64 cracked egg, 64..100 hatching grace, >=100 chasing
}

/// Per-level Repton 3 runtime state held by `ReptonGame`.
#[derive(Clone, Debug)]
pub struct R3State {
    pub start_x: usize,
    pub start_y: usize,
    pub time_limit: u32,
    pub has_timebomb: bool,
    pub level_won: bool,
    pub crowns_collected: u32,
    pub total_crowns: u32,
    pub transporters: Vec<Transporter>,
    pub spirits: Vec<Spirit>,
    pub monsters: Vec<R3Monster>,
    /// Tracks which cells currently hold a falling/rolling egg so it cracks when landing.
    pub falling_egg: [bool; 1024],
    /// Counts ticks until next fungus growth check.
    pub fungus_tick: u16,
    /// Grace ticks at level start before fungus starts spreading.
    pub fungus_grace: u16,
}

impl Default for R3State {
    fn default() -> Self {
        Self {
            start_x: 1,
            start_y: 1,
            time_limit: 5000,
            has_timebomb: false,
            level_won: false,
            crowns_collected: 0,
            total_crowns: 0,
            transporters: Vec::new(),
            spirits: Vec::new(),
            monsters: Vec::new(),
            falling_egg: [false; 1024],
            fungus_tick: 0,
            fungus_grace: 120,
        }
    }
}

/// Map `ReptonGame::repton_pose` (0..15) to the corresponding Repton 3 sprite ID (0..47).
pub fn r3_repton_sprite_id(pose: usize) -> usize {
    match pose {
        0 => r3_obj::REPTON_UP_1 as usize,
        1 => r3_obj::REPTON_UP_2 as usize,
        2 => r3_obj::REPTON_RIGHT_1 as usize,
        3 => r3_obj::REPTON_RIGHT_2 as usize,
        4 => r3_obj::REPTON_RIGHT_3 as usize,
        5 => r3_obj::REPTON_RIGHT_4 as usize,
        6 => r3_obj::REPTON_LEFT_1 as usize,
        7 => r3_obj::REPTON_LEFT_2 as usize,
        8 => r3_obj::REPTON_LEFT_3 as usize,
        9 => r3_obj::REPTON_LEFT_4 as usize,
        11 => r3_obj::REPTON_LOOK_RIGHT as usize,
        12 => r3_obj::REPTON_LOOK_LEFT as usize,
        _ => r3_obj::REPTON as usize,
    }
}

impl ReptonGame {
    pub fn current_r3_pack(&self) -> Option<&Repton3Pack> {
        self.packs.get(self.pack_idx).and_then(|p| p.as_repton3())
    }

    pub fn is_repton3(&self) -> bool {
        self.current_r3_pack().is_some()
    }

    /// Returns active Repton 3 spirits as `(xpos, ypos, frame)`.
    pub fn active_spirits(&self) -> Vec<(u8, u8, u8)> {
        self.r3
            .spirits
            .iter()
            .filter(|s| s.active)
            .map(|s| (s.xpos, s.ypos, s.frame))
            .collect()
    }

    /// Load Repton 3 level `lvl` from the active pack into `self.map` and `self.r3`.
    pub(crate) fn load_r3_level(&mut self, level: usize) {
        let Some(pack) = self.current_r3_pack().cloned() else {
            return;
        };
        let lvl_idx = level % pack.levels.len();
        self.level = lvl_idx;
        let lvl = &pack.levels[lvl_idx];

        // Fill entire 32×32 map with solid Repton 3 Wall as border
        self.map.fill(r3_obj::WALL);
        self.r3 = R3State {
            time_limit: lvl.time_limit.max(200),
            transporters: lvl
                .transporters
                .iter()
                .map(|t| Transporter {
                    src_x: t.src_x + 1,
                    src_y: t.src_y + 1,
                    dst_x: t.dst_x + 1,
                    dst_y: t.dst_y + 1,
                })
                .collect(),
            fungus_tick: 0,
            fungus_grace: 100, // ~4 seconds grace at start of level
            ..R3State::default()
        };

        self.diamonds_left = 0;
        let mut start_x = 1usize;
        let mut start_y = 1usize;

        for y in 0..R3_MAP_H {
            for x in 0..R3_MAP_W {
                let mut obj = lvl.tiles[y * R3_MAP_W + x];
                let mx = x + 1;
                let my = y + 1;
                match obj {
                    r3_obj::REPTON => {
                        start_x = mx;
                        start_y = my;
                        obj = r3_obj::EMPTY;
                    }
                    r3_obj::SPIRIT => {
                        obj = r3_obj::EMPTY;
                        self.r3.spirits.push(Spirit {
                            active: true,
                            xpos: (mx * 4) as u8,
                            ypos: (my * 4) as u8,
                            dx: 0,
                            dy: 0,
                            dir: SpiritDir::North,
                            frame: 0,
                        });
                    }
                    r3_obj::DIAMOND | r3_obj::SAFE | r3_obj::CAGE => {
                        self.diamonds_left += 1;
                    }
                    r3_obj::TIMEBOMB => {
                        self.r3.has_timebomb = true;
                    }
                    r3_obj::CROWN => {
                        self.r3.total_crowns += 1;
                    }
                    _ => {}
                }
                self.map[my * 32 + mx] = obj;
            }
        }

        self.r3.start_x = start_x;
        self.r3.start_y = start_y;

        // Compute authentic initial wall-following direction for every Spirit
        for idx in 0..self.r3.spirits.len() {
            let sx = (self.r3.spirits[idx].xpos >> 2) as usize;
            let sy = (self.r3.spirits[idx].ypos >> 2) as usize;
            self.r3.spirits[idx].dir = self.r3_spirit_initial_dir(sx, sy);
        }

        self.monsters = Default::default();
    }

    pub(crate) fn reset_r3_life_state(&mut self) {
        self.repton_pose = 10; // Standing
        self.main_loop_counter = 0;
        self.idle_counter = 0;
        self.time_left = self.r3.time_limit;
        self.view_x = ((self.r3.start_x * 4) as u8).wrapping_sub(14);
        self.view_y = ((self.r3.start_y * 4) as u8).wrapping_sub(14);
        self.vert_dir = 0;
        self.horiz_dir = 0;
        self.music_enabled = false;
    }

    /// Set `BbcScreen::palette` for the current Repton 3 level.
    pub(crate) fn apply_r3_level_palette(&mut self) {
        if let Some(pack) = self.current_r3_pack() {
            let pal = pack.levels[self.level % pack.levels.len()].palette;
            self.screen.set_r3_palette(pal);
        }
    }

    /// Draw a single 8-byte MODE 5 cell at screen `(col, row)` for world tile `(tx, ty)`.
    pub(crate) fn draw_r3_screen_cell(&mut self, col: usize, row: usize, tx: u8, ty: u8) {
        let Some(pack) = self.packs.get(self.pack_idx).and_then(|p| p.as_repton3()) else {
            return;
        };
        let obj = if tx >= 128 || ty >= 128 {
            r3_obj::WALL
        } else {
            let ox = (tx >> 2) as usize;
            let oy = (ty >> 2) as usize;
            let raw = self.map[oy * 32 + ox];
            if raw >= 48 {
                r3_obj::EMPTY
            } else {
                raw
            }
        };
        let px = (tx & 3) as usize;
        let py = (ty & 3) as usize;
        let sprite = &pack.sprites[obj as usize];
        self.screen.draw_r3_cell(col, row, sprite, px, py);
    }

    /// Draw Repton (or death explosion) at center `(14, 14)` in Repton 3 BBC MODE 5.
    pub(crate) fn draw_r3_repton(&mut self) {
        if self.repton_pose >= 13 {
            // Use classic BBC explosion sprites (poses 13..15)
            let offset = crate::assets::REPTON_POSE_OFFSETS[self.repton_pose & 15];
            self.screen.draw_sprite_4x4(14, 14, offset);
            return;
        }
        let Some(pack) = self.packs.get(self.pack_idx).and_then(|p| p.as_repton3()) else {
            return;
        };
        let sp_id = r3_repton_sprite_id(self.repton_pose);
        let sprite = pack.sprites[sp_id];
        self.screen.draw_r3_sprite_4x4(14, 14, &sprite);
    }

    fn draw_r3_world_sprite(&mut self, tx: u8, ty: u8, sprite_id: usize) {
        let Some(pack) = self.packs.get(self.pack_idx).and_then(|p| p.as_repton3()) else {
            return;
        };
        if sprite_id >= pack.sprites.len() {
            return;
        }
        let sprite = pack.sprites[sprite_id];
        let (sx, sy) = self.world_to_screen(tx, ty);
        self.screen.draw_r3_sprite_4x4(sx, sy, &sprite);
    }

    pub(crate) fn draw_r3_world_object_tiles(&mut self, ox: usize, oy: usize) {
        let tx0 = (ox * 4) as u8;
        let ty0 = (oy * 4) as u8;
        for dy in 0..4u8 {
            for dx in 0..4u8 {
                let tx = tx0.wrapping_add(dx);
                let ty = ty0.wrapping_add(dy);
                let (sx, sy) = self.world_to_screen(tx, ty);
                if (0..32).contains(&sx) && (0..32).contains(&sy) {
                    self.draw_r3_screen_cell(sx as usize, sy as usize, tx, ty);
                }
            }
        }
    }

    /// Redraw the entire 32×32 BBC viewport + entities (used after teleporting).
    fn redraw_r3_viewport(&mut self) {
        for row in 0..32usize {
            let ty = self.view_y.wrapping_add(row as u8);
            for col in 0..32usize {
                let tx = self.view_x.wrapping_add(col as u8);
                self.draw_r3_screen_cell(col, row, tx, ty);
            }
        }
        self.draw_r3_all_entities();
        self.draw_r3_repton();
    }

    pub(crate) fn draw_r3_all_entities(&mut self) {
        // Draw hatched monsters
        let m_sprite = if (self.main_loop_counter & 0x08) != 0 {
            r3_obj::MONSTER2 as usize
        } else {
            r3_obj::MONSTER as usize
        };
        let monsters = self.r3.monsters.clone();
        for m in monsters {
            if !m.active {
                continue;
            }
            let sp = if m.wait_counter < 64 {
                r3_obj::BROKEN_EGG as usize
            } else {
                m_sprite
            };
            self.draw_r3_world_sprite(m.xpos, m.ypos, sp);
        }

        // Draw spirits
        let spirits = self.r3.spirits.clone();
        for s in spirits {
            if !s.active {
                continue;
            }
            let sp = if (s.frame & 1) == 0 {
                r3_obj::SPIRIT as usize
            } else {
                r3_obj::SPIRIT2 as usize
            };
            self.draw_r3_world_sprite(s.xpos, s.ypos, sp);
        }
    }

    /// Render a Repton 3 Mini-Map into `self.screen` (BBC Mode 5).
    pub(crate) fn render_r3_minimap(&mut self) {
        self.screen.clear();
        self.screen.set_minimap_palette();
        for y in 0..32usize {
            for x in 0..32usize {
                let obj = self.map[y * 32 + x];
                let tile = match obj {
                    r3_obj::EMPTY => 0x73,
                    r3_obj::GROUND1 => 0x24,
                    r3_obj::GROUND2 => 0x25,
                    r3_obj::DIAMOND => 0xC3,
                    r3_obj::SAFE => 0xBD,
                    r3_obj::KEY => 0xBE,
                    r3_obj::EGG => 0xBF,
                    r3_obj::ROCK => 0xC0,
                    r3_obj::TIMEBOMB => 0x69,
                    r3_obj::TRANSPORTER => 0x66,
                    r3_obj::CROWN => 0x70,
                    r3_obj::TIME_CAPSULE => 0x72,
                    r3_obj::CAGE => 0x75,
                    r3_obj::FUNGUS => 0x76,
                    r3_obj::SKULL => 0x77,
                    _ if r3_obj::is_wall(obj) => 0x0C,
                    _ => 0x73,
                };
                self.screen.draw_tile(x, y, tile);
            }
        }
        let (rx, ry) = self.repton_map_pos();
        self.screen.draw_minimap_marker(rx, ry, true);
    }

    // -------------------------------------------------------------------------
    // Core Repton 3 Gameplay Step (~25 Hz)
    // -------------------------------------------------------------------------

    pub(crate) fn step_r3_gameplay(&mut self, input: &InputState, audio: &BbcAudio) {
        // 1. Read movement direction when aligned to a 4×4 object boundary
        if ((self.view_x.wrapping_add(2)) & 3) == 0 && ((self.view_y.wrapping_add(2)) & 3) == 0 {
            self.r3_check_movement_input(input);
        }

        // 2. Smooth 1-tile scroll movement
        if self.vert_dir > 0 {
            self.r3_move_up();
        } else if self.vert_dir < 0 {
            self.r3_move_down();
        }
        if self.horiz_dir < 0 {
            self.r3_move_left(audio);
        } else if self.horiz_dir > 0 {
            self.r3_move_right(audio);
        }

        // 3. Repton animation pose
        if self.vert_dir != 0 {
            self.repton_pose = ((self.view_y >> 2) & 1) as usize;
        }
        if self.horiz_dir != 0 {
            let idx = ((self.view_x >> 1) & 7) as usize;
            self.repton_pose = if self.horiz_dir < 0 {
                crate::assets::REPTON_MOVING_LEFT_SPRITES[idx]
            } else {
                crate::assets::REPTON_MOVING_RIGHT_SPRITES[idx]
            };
        }

        if self.vert_dir != 0 || self.horiz_dir != 0 {
            self.idle_counter = 0;
        } else if self.idle_counter >= 128 {
            let idx = ((self.main_loop_counter >> 4) & 3) as usize;
            self.repton_pose = crate::assets::REPTON_STANDING_IDLE_SPRITES[idx];
            self.draw_r3_repton();
        } else {
            self.idle_counter = self.idle_counter.wrapping_add(1);
        }

        // 4. Pickups, hazards (Skull/Fungus), Transporters, Timebomb, and mark Repton cell
        if self.r3_handle_repton_cell(audio) {
            return;
        }

        // 5. Rocks & Eggs gravity / rolling
        let (rx, ry) = self.repton_map_pos();
        let prev_repton_cell = self.map[ry * 32 + rx];
        self.map[ry * 32 + rx] = 0xFF; // Temporary Repton collision marker
        let died_rock = self.r3_update_rocks_and_eggs(audio);
        if self.map[ry * 32 + rx] == 0xFF {
            self.map[ry * 32 + rx] = prev_repton_cell;
        }
        if died_rock {
            return;
        }

        // 6. Check level completion:
        //    - If level has a Timebomb: win triggers when Repton touches Timebomb with 0 diamonds left
        //    - If level has no Timebomb: win triggers as soon as 0 diamonds left (when grid-aligned)
        let aligned =
            ((self.view_y.wrapping_add(2)) & 3) == 0 && ((self.view_x.wrapping_add(2)) & 3) == 0;
        if self.r3.level_won || (!self.r3.has_timebomb && self.diamonds_left == 0 && aligned) {
            self.complete_current_level(audio);
            return;
        }

        // 7. Update hatched Monsters
        if self.r3_update_monsters(audio) {
            return;
        }

        // 8. Update Spirits (left-hand wall-following AI + Cage->Diamond)
        if self.r3_update_spirits(audio) {
            return;
        }

        // 9. Update Fungus (periodic growth)
        if self.r3_update_fungus(audio) {
            return;
        }

        // 10. Countdown timer & <300 warning flash
        if self.time_left > 0 {
            self.time_left -= 1;
            if self.time_left == 0 {
                self.music_enabled = false;
                audio.flush_all();
                self.apply_r3_level_palette();
                self.screen.colour_mask = 0xF0;
                self.screen.write_str(9, 19, " Out of time. ");
                self.mode = GameMode::OutOfTime { wait_vsyncs: 80 };
                return;
            }
        }

        if self.time_left < 300 {
            if (self.music_note_idx & 3) == 0 {
                self.screen.palette[0] = 7;
                if self.sound_on {
                    audio.sound(0x10, -15, 10, 1);
                }
            } else {
                self.apply_r3_level_palette();
            }
        }

        self.main_loop_counter = self.main_loop_counter.wrapping_add(1);
    }

    fn r3_can_enter(&self, obj: u8) -> bool {
        match obj {
            r3_obj::EMPTY
            | r3_obj::GROUND1
            | r3_obj::GROUND2
            | r3_obj::DIAMOND
            | r3_obj::KEY
            | r3_obj::CROWN
            | r3_obj::TIME_CAPSULE
            | r3_obj::TRANSPORTER
            | r3_obj::SKULL
            | r3_obj::FUNGUS => true,
            r3_obj::TIMEBOMB => self.diamonds_left == 0,
            _ => false,
        }
    }

    fn r3_check_movement_input(&mut self, input: &InputState) {
        self.vert_dir = 0;
        self.horiz_dir = 0;

        let up_x = (self.view_x.wrapping_add(14) >> 2) as usize;
        let up_y = (self.view_y.wrapping_add(13) >> 2) as usize;
        if input.up && self.r3_can_enter(self.get_r3_obj(up_x, up_y)) {
            self.vert_dir += 1;
        }

        let dn_x = (self.view_x.wrapping_add(14) >> 2) as usize;
        let dn_y = (self.view_y.wrapping_add(18) >> 2) as usize;
        if input.down && self.r3_can_enter(self.get_r3_obj(dn_x, dn_y)) {
            self.vert_dir -= 1;
        }

        if input.left {
            self.horiz_dir -= 1;
        }
        if input.right {
            self.horiz_dir += 1;
        }
        if self.vert_dir != 0 {
            self.horiz_dir = 0;
        }
    }

    #[inline]
    fn get_r3_obj(&self, x: usize, y: usize) -> u8 {
        if x >= 32 || y >= 32 {
            r3_obj::WALL
        } else {
            self.map[y * 32 + x]
        }
    }

    fn r3_move_down(&mut self) {
        self.screen.blank_sprite_4x4(14, 14);
        self.view_y = self.view_y.wrapping_add(1);
        self.screen.scroll(256);
        self.draw_r3_repton();
        let bottom_ty = self.view_y.wrapping_add(31);
        for col in 0..32usize {
            let tx = self.view_x.wrapping_add(col as u8);
            self.draw_r3_screen_cell(col, 31, tx, bottom_ty);
        }
    }

    fn r3_move_up(&mut self) {
        self.screen.blank_sprite_4x4(14, 14);
        self.view_y = self.view_y.wrapping_sub(1);
        self.screen.scroll(-256);
        self.draw_r3_repton();
        let top_ty = self.view_y;
        for col in 0..32usize {
            let tx = self.view_x.wrapping_add(col as u8);
            self.draw_r3_screen_cell(col, 0, tx, top_ty);
        }
    }

    fn r3_move_left(&mut self, audio: &BbcAudio) {
        let p1_x = (self.view_x.wrapping_add(13) >> 2) as usize;
        let p1_y = (self.view_y.wrapping_add(14) >> 2) as usize;
        let p1_obj = self.get_r3_obj(p1_x, p1_y);

        if p1_obj == r3_obj::ROCK || p1_obj == r3_obj::EGG {
            let p2_x = (self.view_x.wrapping_add(9) >> 2) as usize;
            if self.get_r3_obj(p2_x, p1_y) != r3_obj::EMPTY {
                return;
            }
            self.r3_crush_monster_at(p2_x, p1_y, audio);
            self.map[p1_y * 32 + p2_x] = p1_obj;
            self.map[p1_y * 32 + p1_x] = r3_obj::EMPTY;
            self.r3.falling_egg[p1_y * 32 + p2_x] = self.r3.falling_egg[p1_y * 32 + p1_x];
            self.r3.falling_egg[p1_y * 32 + p1_x] = false;
            self.draw_r3_world_object_tiles(p1_x, p1_y);
            self.draw_r3_world_object_tiles(p2_x, p1_y);
        } else if !self.r3_can_enter(p1_obj) {
            return;
        }

        self.screen.blank_sprite_4x4(14, 14);
        self.view_x = self.view_x.wrapping_sub(1);
        self.screen.scroll(-8);
        self.draw_r3_repton();
        let left_tx = self.view_x;
        for row in 0..32usize {
            let ty = self.view_y.wrapping_add(row as u8);
            self.draw_r3_screen_cell(0, row, left_tx, ty);
        }
    }

    fn r3_move_right(&mut self, audio: &BbcAudio) {
        let p1_x = (self.view_x.wrapping_add(18) >> 2) as usize;
        let p1_y = (self.view_y.wrapping_add(14) >> 2) as usize;
        let p1_obj = self.get_r3_obj(p1_x, p1_y);

        if p1_obj == r3_obj::ROCK || p1_obj == r3_obj::EGG {
            let p2_x = (self.view_x.wrapping_add(22) >> 2) as usize;
            if self.get_r3_obj(p2_x, p1_y) != r3_obj::EMPTY {
                return;
            }
            self.r3_crush_monster_at(p2_x, p1_y, audio);
            self.map[p1_y * 32 + p2_x] = p1_obj;
            self.map[p1_y * 32 + p1_x] = r3_obj::EMPTY;
            self.r3.falling_egg[p1_y * 32 + p2_x] = self.r3.falling_egg[p1_y * 32 + p1_x];
            self.r3.falling_egg[p1_y * 32 + p1_x] = false;
            self.draw_r3_world_object_tiles(p1_x, p1_y);
            self.draw_r3_world_object_tiles(p2_x, p1_y);
        } else if !self.r3_can_enter(p1_obj) {
            return;
        }

        self.screen.blank_sprite_4x4(14, 14);
        self.view_x = self.view_x.wrapping_add(1);
        self.screen.scroll(8);
        self.draw_r3_repton();
        let right_tx = self.view_x.wrapping_add(31);
        for row in 0..32usize {
            let ty = self.view_y.wrapping_add(row as u8);
            self.draw_r3_screen_cell(31, row, right_tx, ty);
        }
    }

    /// Process pickups, hazards, Timebomb, and Transporters under Repton.
    /// Returns `true` if Repton died or teleported (ending the current tick early).
    fn r3_handle_repton_cell(&mut self, audio: &BbcAudio) -> bool {
        let corners = [
            (self.view_x.wrapping_add(14), self.view_y.wrapping_add(14)),
            (self.view_x.wrapping_add(14), self.view_y.wrapping_add(17)),
            (self.view_x.wrapping_add(17), self.view_y.wrapping_add(14)),
        ];
        for (tx, ty) in corners {
            let ox = (tx >> 2) as usize;
            let oy = (ty >> 2) as usize;
            if ox >= 32 || oy >= 32 {
                continue;
            }
            let obj = self.map[oy * 32 + ox];
            match obj {
                r3_obj::EMPTY => {}
                r3_obj::GROUND1 | r3_obj::GROUND2 => {
                    self.add_score(2);
                    self.map[oy * 32 + ox] = r3_obj::EMPTY;
                }
                r3_obj::DIAMOND => {
                    if self.diamonds_left > 0 {
                        self.diamonds_left -= 1;
                    }
                    self.add_score(50);
                    if self.sound_on {
                        audio.sound(0x13, 1, 200, 1);
                    }
                    self.map[oy * 32 + ox] = r3_obj::EMPTY;
                }
                r3_obj::KEY => {
                    self.add_score(30);
                    self.map[oy * 32 + ox] = r3_obj::EMPTY;
                    self.r3_unlock_all_safes(audio);
                }
                r3_obj::CROWN => {
                    self.add_score(500);
                    self.r3.crowns_collected += 1;
                    if self.sound_on {
                        audio.sound(0x12, 1, 160, 2);
                        audio.sound(0x13, 1, 210, 2);
                    }
                    self.map[oy * 32 + ox] = r3_obj::EMPTY;
                }
                r3_obj::TIME_CAPSULE => {
                    self.add_score(10);
                    self.time_left = self.r3.time_limit;
                    self.apply_r3_level_palette();
                    if self.sound_on {
                        audio.sound(0x13, 1, 180, 2);
                    }
                    self.map[oy * 32 + ox] = r3_obj::EMPTY;
                }
                r3_obj::TIMEBOMB => {
                    if self.diamonds_left == 0 {
                        self.map[oy * 32 + ox] = r3_obj::EMPTY;
                        self.r3.level_won = true;
                        if self.sound_on {
                            audio.sound(0x13, 1, 220, 3);
                        }
                    }
                }
                r3_obj::SKULL | r3_obj::FUNGUS => {
                    self.begin_kill_repton(audio);
                    return true;
                }
                r3_obj::TRANSPORTER => {
                    self.r3_use_transporter(ox, oy, audio, 0);
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    fn r3_unlock_all_safes(&mut self, audio: &BbcAudio) {
        if self.sound_on {
            audio.sound(0x12, 1, 140, 2);
        }
        for y in (0..32usize).rev() {
            for x in (0..32usize).rev() {
                if self.map[y * 32 + x] == r3_obj::SAFE {
                    self.map[y * 32 + x] = r3_obj::DIAMOND;
                    self.draw_r3_world_object_tiles(x, y);
                }
            }
        }
    }

    fn r3_use_transporter(&mut self, sx: usize, sy: usize, audio: &BbcAudio, depth: u8) {
        if depth > 8 {
            return;
        }
        let found = self
            .r3
            .transporters
            .iter()
            .find(|t| t.src_x as usize == sx && t.src_y as usize == sy)
            .copied();

        // Remove the used transporter pad
        self.map[sy * 32 + sx] = r3_obj::EMPTY;

        let Some(tr) = found else {
            return;
        };

        if self.sound_on {
            audio.sound(0x11, 1, 120, 2);
            audio.sound(0x12, 1, 180, 2);
        }

        let dx = tr.dst_x as usize;
        let dy = tr.dst_y as usize;
        self.r3.start_x = dx;
        self.r3.start_y = dy;
        self.view_x = ((dx * 4) as u8).wrapping_sub(14);
        self.view_y = ((dy * 4) as u8).wrapping_sub(14);
        self.vert_dir = 0;
        self.horiz_dir = 0;
        self.repton_pose = 10;

        // Check destination tile
        let dest_obj = self.get_r3_obj(dx, dy);
        match dest_obj {
            r3_obj::EMPTY => {
                if self.r3_has_hostile_at(dx, dy) {
                    self.redraw_r3_viewport();
                    self.begin_kill_repton(audio);
                    return;
                }
            }
            r3_obj::GROUND1 | r3_obj::GROUND2 => {
                self.add_score(2);
                self.map[dy * 32 + dx] = r3_obj::EMPTY;
            }
            r3_obj::DIAMOND => {
                if self.diamonds_left > 0 {
                    self.diamonds_left -= 1;
                }
                self.add_score(50);
                self.map[dy * 32 + dx] = r3_obj::EMPTY;
            }
            r3_obj::KEY => {
                self.add_score(30);
                self.map[dy * 32 + dx] = r3_obj::EMPTY;
                self.r3_unlock_all_safes(audio);
            }
            r3_obj::CROWN => {
                self.add_score(500);
                self.r3.crowns_collected += 1;
                self.map[dy * 32 + dx] = r3_obj::EMPTY;
            }
            r3_obj::TIME_CAPSULE => {
                self.add_score(10);
                self.time_left = self.r3.time_limit;
                self.map[dy * 32 + dx] = r3_obj::EMPTY;
            }
            r3_obj::TRANSPORTER => {
                self.r3_use_transporter(dx, dy, audio, depth + 1);
                return;
            }
            _ => {
                // Destination blocked by Rock, Egg, Wall, Skull, Fungus, etc.
                self.redraw_r3_viewport();
                self.begin_kill_repton(audio);
                return;
            }
        }

        self.redraw_r3_viewport();
    }

    fn r3_has_hostile_at(&self, ox: usize, oy: usize) -> bool {
        self.r3
            .monsters
            .iter()
            .any(|m| m.active && (m.xpos >> 2) as usize == ox && (m.ypos >> 2) as usize == oy)
            || self
                .r3
                .spirits
                .iter()
                .any(|s| s.active && (s.xpos >> 2) as usize == ox && (s.ypos >> 2) as usize == oy)
    }

    // -------------------------------------------------------------------------
    // Repton 3 Rocks & Eggs Physics
    // -------------------------------------------------------------------------

    fn r3_move_falling_object(
        &mut self,
        src_x: usize,
        src_y: usize,
        dst_x: usize,
        dst_y: usize,
        obj: u8,
        audio: &BbcAudio,
    ) -> bool {
        self.map[src_y * 32 + src_x] = r3_obj::EMPTY;
        self.r3.falling_egg[src_y * 32 + src_x] = false;
        self.r3_crush_monster_at(dst_x, dst_y, audio);

        self.map[dst_y * 32 + dst_x] = obj;
        if obj == r3_obj::EGG {
            self.r3.falling_egg[dst_y * 32 + dst_x] = true;
        }

        if self.sound_on {
            let amp = (src_y as i16 / 4) - 15;
            audio.sound(0x10, amp.clamp(-15, -1), 4, 2);
        }

        self.draw_r3_world_object_tiles(src_x, src_y);
        self.draw_r3_world_object_tiles(dst_x, dst_y);

        let under_dest = if dst_y + 1 < 32 {
            self.map[(dst_y + 1) * 32 + dst_x]
        } else {
            r3_obj::WALL
        };
        if under_dest == 0xFF {
            self.begin_kill_repton(audio);
            return true;
        }
        false
    }

    fn r3_update_rocks_and_eggs(&mut self, audio: &BbcAudio) -> bool {
        for y in (1..=25usize).rev() {
            for x in (1..=28usize).rev() {
                let obj = self.map[y * 32 + x];
                if obj != r3_obj::ROCK && obj != r3_obj::EGG {
                    continue;
                }
                let below = self.map[(y + 1) * 32 + x];
                if below == r3_obj::EMPTY {
                    if self.r3_move_falling_object(x, y, x, y + 1, obj, audio) {
                        return true;
                    }
                } else {
                    let (can_left, can_right) = match below {
                        r3_obj::ROCK
                        | r3_obj::SKULL
                        | r3_obj::DIAMOND
                        | r3_obj::EGG
                        | r3_obj::KEY
                        | r3_obj::TIMEBOMB => (true, true),
                        r3_obj::WALL_NW | r3_obj::FILLED_NW => (true, false),
                        r3_obj::WALL_NE | r3_obj::FILLED_NE => (false, true),
                        _ => (false, false),
                    };

                    if can_left
                        && self.map[y * 32 + (x - 1)] == r3_obj::EMPTY
                        && self.map[(y + 1) * 32 + (x - 1)] == r3_obj::EMPTY
                    {
                        if self.r3_move_falling_object(x, y, x - 1, y + 1, obj, audio) {
                            return true;
                        }
                    } else if can_right
                        && self.map[y * 32 + (x + 1)] == r3_obj::EMPTY
                        && self.map[(y + 1) * 32 + (x + 1)] == r3_obj::EMPTY
                    {
                        if self.r3_move_falling_object(x, y, x + 1, y + 1, obj, audio) {
                            return true;
                        }
                    } else if obj == r3_obj::EGG && self.r3.falling_egg[y * 32 + x] {
                        // Falling egg landed on a solid surface -> crack and hatch!
                        self.r3.falling_egg[y * 32 + x] = false;
                        self.r3_crack_egg(x, y, audio);
                    }
                }
            }
        }
        false
    }

    fn r3_crack_egg(&mut self, ox: usize, oy: usize, audio: &BbcAudio) {
        self.map[oy * 32 + ox] = r3_obj::EMPTY;
        self.draw_r3_world_object_tiles(ox, oy);
        if self.sound_on {
            audio.sound(0x10, -12, 8, 2);
        }
        if self.r3.monsters.len() < 16 {
            self.r3.monsters.push(R3Monster {
                active: true,
                xpos: (ox * 4) as u8,
                ypos: (oy * 4) as u8,
                dx: 0,
                dy: 0,
                wait_counter: 0,
            });
        } else if let Some(slot) = self.r3.monsters.iter_mut().find(|m| !m.active) {
            *slot = R3Monster {
                active: true,
                xpos: (ox * 4) as u8,
                ypos: (oy * 4) as u8,
                dx: 0,
                dy: 0,
                wait_counter: 0,
            };
        }
    }

    fn r3_crush_monster_at(&mut self, ox: usize, oy: usize, audio: &BbcAudio) {
        let mut crushed = 0u32;
        for m in self.r3.monsters.iter_mut() {
            if !m.active {
                continue;
            }
            let mx = (m.xpos >> 2) as usize;
            let my = (m.ypos >> 2) as usize;
            if mx == ox && my == oy {
                m.active = false;
                crushed += 1;
            }
        }
        if crushed > 0 {
            self.add_score(500 * crushed);
            if self.sound_on {
                audio.sound(0x10, 1, 1, 1);
            }
        }
    }

    // -------------------------------------------------------------------------
    // Repton 3 Hatched Monsters
    // -------------------------------------------------------------------------

    fn r3_update_monsters(&mut self, audio: &BbcAudio) -> bool {
        let rep_x = self.view_x.wrapping_add(15);
        let rep_y = self.view_y.wrapping_add(15);
        let m_sprite = if (self.main_loop_counter & 0x08) != 0 {
            r3_obj::MONSTER2 as usize
        } else {
            r3_obj::MONSTER as usize
        };

        for i in 0..self.r3.monsters.len() {
            if !self.r3.monsters[i].active {
                continue;
            }
            let mx = self.r3.monsters[i].xpos;
            let my = self.r3.monsters[i].ypos;

            // Check collision with Repton
            if (mx as i16 - rep_x as i16).abs() <= 3
                && (my as i16 - rep_y as i16).abs() <= 3
                && self.r3.monsters[i].wait_counter >= 96
            {
                self.begin_kill_repton(audio);
                return true;
            }

            // Cracked egg -> hatching countdown
            if self.r3.monsters[i].wait_counter < 96 {
                self.r3.monsters[i].wait_counter =
                    self.r3.monsters[i].wait_counter.saturating_add(3);
                let sp = if self.r3.monsters[i].wait_counter < 64 {
                    r3_obj::BROKEN_EGG as usize
                } else {
                    r3_obj::MONSTER as usize
                };
                self.draw_r3_world_sprite(mx, my, sp);
                continue;
            }

            if (mx & 3) == 0 && (my & 3) == 0 {
                self.r3_choose_monster_dir(i);
            }

            // Restore underlying map tile before moving
            let ox = (mx >> 2) as usize;
            let oy = (my >> 2) as usize;
            self.draw_r3_world_object_tiles(ox, oy);

            let nx = (mx as i16 + self.r3.monsters[i].dx as i16).clamp(4, 112) as u8;
            let ny = (my as i16 + self.r3.monsters[i].dy as i16).clamp(4, 96) as u8;
            self.r3.monsters[i].xpos = nx;
            self.r3.monsters[i].ypos = ny;

            // Check if crushed by Rock or Fungus
            let nox = (nx >> 2) as usize;
            let noy = (ny >> 2) as usize;
            let under = self.get_r3_obj(nox, noy);
            if under == r3_obj::ROCK || under == r3_obj::FUNGUS {
                self.r3.monsters[i].active = false;
                self.add_score(500);
                if self.sound_on {
                    audio.sound(0x10, 1, 1, 1);
                }
                self.draw_r3_world_object_tiles(nox, noy);
                continue;
            }

            self.draw_r3_world_sprite(nx, ny, m_sprite);
        }
        false
    }

    fn r3_choose_monster_dir(&mut self, i: usize) {
        let mx = (self.r3.monsters[i].xpos >> 2) as isize;
        let my = (self.r3.monsters[i].ypos >> 2) as isize;
        let (rx, ry) = self.repton_map_pos();
        let rx = rx as isize;
        let ry = ry as isize;

        let cur_dist = (mx - rx).pow(2) + (my - ry).pow(2);
        let mut best_dx = 0i8;
        let mut best_dy = 0i8;
        let mut best_dist = cur_dist;

        for (dx, dy) in [(0isize, -1isize), (0, 1), (1, 0), (-1, 0)] {
            let nx = (mx + dx) as usize;
            let ny = (my + dy) as usize;
            let obj = self.get_r3_obj(nx, ny);
            if r3_obj::is_passable_by_spirit(obj) {
                let d = (mx + dx - rx).pow(2) + (my + dy - ry).pow(2);
                if d < best_dist {
                    best_dist = d;
                    best_dx = dx as i8;
                    best_dy = dy as i8;
                }
            }
        }

        // Unstick monster if directly aligned with Repton behind an obstacle
        if best_dx == 0 && best_dy == 0 && self.next_rand().is_multiple_of(16) {
            if my == ry && r3_obj::is_passable_by_spirit(self.get_r3_obj(mx as usize, (my + 1) as usize)) {
                best_dy = 1;
            } else if mx == rx && r3_obj::is_passable_by_spirit(self.get_r3_obj((mx + 1) as usize, my as usize)) {
                best_dx = 1;
            }
        }

        self.r3.monsters[i].dx = best_dx;
        self.r3.monsters[i].dy = best_dy;
    }

    // -------------------------------------------------------------------------
    // Repton 3 Spirits (Left-Hand Wall Following) & Cages
    // -------------------------------------------------------------------------

    fn r3_spirit_can_enter(&self, x: usize, y: usize) -> bool {
        let obj = self.get_r3_obj(x, y);
        r3_obj::is_passable_by_spirit(obj) || obj == r3_obj::CAGE
    }

    fn r3_spirit_initial_dir(&self, x: usize, y: usize) -> SpiritDir {
        // Matches KRepton Map::blipInitialDirection (left-hand wall hugging)
        if !r3_obj::is_passable_by_spirit(self.get_r3_obj(x.saturating_sub(1), y))
            && self.r3_spirit_can_enter(x, y.saturating_sub(1))
        {
            SpiritDir::North
        } else if !r3_obj::is_passable_by_spirit(self.get_r3_obj(x, y + 1))
            && self.r3_spirit_can_enter(x.saturating_sub(1), y)
        {
            SpiritDir::West
        } else if !r3_obj::is_passable_by_spirit(self.get_r3_obj(x, y.saturating_sub(1)))
            && self.r3_spirit_can_enter(x + 1, y)
        {
            SpiritDir::East
        } else if !r3_obj::is_passable_by_spirit(self.get_r3_obj(x + 1, y))
            && self.r3_spirit_can_enter(x, y + 1)
        {
            SpiritDir::South
        } else {
            SpiritDir::North
        }
    }

    fn r3_choose_spirit_step(&self, sx: usize, sy: usize, dir: SpiritDir) -> Option<SpiritDir> {
        // If completely surrounded, stay put
        if !self.r3_spirit_can_enter(sx, sy.saturating_sub(1))
            && !self.r3_spirit_can_enter(sx + 1, sy)
            && !self.r3_spirit_can_enter(sx, sy + 1)
            && !self.r3_spirit_can_enter(sx.saturating_sub(1), sy)
        {
            return None;
        }

        // Standard left-hand wall-following priority: Left -> Straight -> Right -> Back
        let candidates = [dir.left(), dir, dir.right(), dir.right().right()];
        for cand in candidates {
            let (dx, dy) = cand.delta();
            let nx = (sx as isize + dx as isize) as usize;
            let ny = (sy as isize + dy as isize) as usize;
            if self.r3_spirit_can_enter(nx, ny) {
                return Some(cand);
            }
        }
        None
    }

    fn r3_update_spirits(&mut self, audio: &BbcAudio) -> bool {
        let rep_x = self.view_x.wrapping_add(15);
        let rep_y = self.view_y.wrapping_add(15);

        for i in 0..self.r3.spirits.len() {
            if !self.r3.spirits[i].active {
                continue;
            }
            let sx = self.r3.spirits[i].xpos;
            let sy = self.r3.spirits[i].ypos;

            // Check collision with Repton
            if (sx as i16 - rep_x as i16).abs() <= 3 && (sy as i16 - rep_y as i16).abs() <= 3 {
                self.begin_kill_repton(audio);
                return true;
            }

            // Decide next direction at 4×4 grid boundaries
            if (sx & 3) == 0 && (sy & 3) == 0 {
                let gx = (sx >> 2) as usize;
                let gy = (sy >> 2) as usize;
                // Did we just arrive on a Cage?
                if self.get_r3_obj(gx, gy) == r3_obj::CAGE {
                    self.map[gy * 32 + gx] = r3_obj::DIAMOND;
                    self.r3.spirits[i].active = false;
                    self.add_score(500);
                    if self.sound_on {
                        audio.sound(0x13, 1, 210, 2);
                    }
                    self.draw_r3_world_object_tiles(gx, gy);
                    continue;
                }

                let cur_dir = self.r3.spirits[i].dir;
                if let Some(next_dir) = self.r3_choose_spirit_step(gx, gy, cur_dir) {
                    let (dx, dy) = next_dir.delta();
                    self.r3.spirits[i].dir = next_dir;
                    self.r3.spirits[i].dx = dx;
                    self.r3.spirits[i].dy = dy;
                } else {
                    self.r3.spirits[i].dx = 0;
                    self.r3.spirits[i].dy = 0;
                }
            }

            // Restore underlying tile(s) (spirits pass harmlessly over earth/empty!)
            let ox0 = (sx >> 2) as usize;
            let oy0 = (sy >> 2) as usize;
            self.draw_r3_world_object_tiles(ox0, oy0);
            if (sx & 3) != 0 && ox0 + 1 < 32 {
                self.draw_r3_world_object_tiles(ox0 + 1, oy0);
            }
            if (sy & 3) != 0 && oy0 + 1 < 32 {
                self.draw_r3_world_object_tiles(ox0, oy0 + 1);
            }

            let nx = (sx as i16 + self.r3.spirits[i].dx as i16).clamp(4, 112) as u8;
            let ny = (sy as i16 + self.r3.spirits[i].dy as i16).clamp(4, 96) as u8;
            self.r3.spirits[i].xpos = nx;
            self.r3.spirits[i].ypos = ny;
            if (nx & 3) == 0 && (ny & 3) == 0 {
                self.r3.spirits[i].frame = self.r3.spirits[i].frame.wrapping_add(1);
                // Check Cage immediately on landing
                let gx = (nx >> 2) as usize;
                let gy = (ny >> 2) as usize;
                if self.get_r3_obj(gx, gy) == r3_obj::CAGE {
                    self.map[gy * 32 + gx] = r3_obj::DIAMOND;
                    self.r3.spirits[i].active = false;
                    self.add_score(500);
                    if self.sound_on {
                        audio.sound(0x13, 1, 210, 2);
                    }
                    self.draw_r3_world_object_tiles(gx, gy);
                    continue;
                }
            }

            let sp = if (self.r3.spirits[i].frame & 1) == 0 {
                r3_obj::SPIRIT as usize
            } else {
                r3_obj::SPIRIT2 as usize
            };
            self.draw_r3_world_sprite(nx, ny, sp);

            if (nx as i16 - rep_x as i16).abs() <= 3 && (ny as i16 - rep_y as i16).abs() <= 3 {
                self.begin_kill_repton(audio);
                return true;
            }
        }
        false
    }

    // -------------------------------------------------------------------------
    // Repton 3 Fungus (Cellular Automaton Spread)
    // -------------------------------------------------------------------------

    fn r3_update_fungus(&mut self, audio: &BbcAudio) -> bool {
        if self.r3.fungus_grace > 0 {
            self.r3.fungus_grace -= 1;
            return false;
        }
        self.r3.fungus_tick = self.r3.fungus_tick.wrapping_add(1);
        // Run fungus growth check every ~60 gameplay ticks (~2.4 seconds)
        if self.r3.fungus_tick < 60 {
            return false;
        }
        self.r3.fungus_tick = 0;

        // Collect all current fungus cells
        let mut fungus_cells = Vec::new();
        for y in 1..=R3_MAP_H {
            for x in 1..=R3_MAP_W {
                if self.map[y * 32 + x] == r3_obj::FUNGUS {
                    fungus_cells.push((x, y));
                }
            }
        }
        if fungus_cells.is_empty() {
            return false;
        }

        let (rx, ry) = self.repton_map_pos();
        // Grow at most one new fungus tile per growth tick (authentic BBC Repton 3 pacing)
        for (fx, fy) in fungus_cells {
            // ~12% chance per fungus cell per tick
            if (self.next_rand() % 100) >= 12 {
                continue;
            }
            for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
                let nx = (fx as isize + dx) as usize;
                let ny = (fy as isize + dy) as usize;
                if nx == rx && ny == ry {
                    self.map[ny * 32 + nx] = r3_obj::FUNGUS;
                    self.draw_r3_world_object_tiles(nx, ny);
                    self.begin_kill_repton(audio);
                    return true;
                }
                let target = self.get_r3_obj(nx, ny);
                if target == r3_obj::EMPTY || r3_obj::is_earth(target) {
                    self.r3_crush_monster_at(nx, ny, audio);
                    self.map[ny * 32 + nx] = r3_obj::FUNGUS;
                    self.draw_r3_world_object_tiles(nx, ny);
                    return false;
                }
            }
        }
        false
    }

    pub(crate) fn complete_current_level(&mut self, audio: &BbcAudio) {
        self.music_enabled = false;
        audio.flush_all();
        let pack_id = self.current_pack_id().to_string();
        let num_levels = self.current_num_levels();
        let completed_lvl = self.level;
        if self.progress.mark_completed_in(&pack_id, completed_lvl, num_levels) {
            self.progress.save();
        }
        self.level += 1;
        if self.level >= num_levels {
            self.render_completed_screen();
            self.mode = GameMode::Completed;
        } else {
            self.load_level(self.level);
            self.reset_life_state();
            self.begin_dissolve(DissolveTarget::Status);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::BbcAudio;
    use crate::progress::ProgressData;

    #[test]
    fn repton3_timebomb_blocks_until_diamonds_zero_then_wins() {
        let mut g = ReptonGame::new();
        let audio = BbcAudio::silent_for_test();
        g.pack_idx = 1; // Prelude
        g.load_level(0);
        g.reset_life_state();
        g.map.fill(r3_obj::WALL);
        g.map[5 * 32 + 5] = r3_obj::EMPTY;
        g.map[5 * 32 + 6] = r3_obj::TIMEBOMB;
        g.r3.start_x = 5;
        g.r3.start_y = 5;
        g.r3.has_timebomb = true;
        g.r3.spirits.clear();
        g.r3.monsters.clear();
        g.reset_r3_life_state();
        g.diamonds_left = 1;

        assert!(!g.r3_can_enter(r3_obj::TIMEBOMB));
        g.diamonds_left = 0;
        assert!(g.r3_can_enter(r3_obj::TIMEBOMB));

        // Walk right 4 ticks onto Timebomb
        let right_in = InputState {
            right: true,
            ..InputState::default()
        };
        g.mode = GameMode::Playing;
        for _ in 0..4 {
            g.step_r3_gameplay(&right_in, &audio);
        }
        assert!(
            g.level == 1 || matches!(g.mode, GameMode::Dissolve { .. }),
            "Touching Timebomb with 0 diamonds should complete the level"
        );
    }

    #[test]
    fn repton3_spirit_enters_cage_and_turns_into_diamond() {
        let mut g = ReptonGame::new();
        let audio = BbcAudio::silent_for_test();
        g.pack_idx = 1;
        g.load_level(0);
        g.map.fill(r3_obj::WALL);
        // Corridor: (5,5) Empty -> (6,5) Cage
        g.map[5 * 32 + 5] = r3_obj::EMPTY;
        g.map[5 * 32 + 6] = r3_obj::CAGE;
        g.r3.start_x = 10;
        g.r3.start_y = 10;
        g.map[10 * 32 + 10] = r3_obj::EMPTY;
        g.r3.spirits = vec![Spirit {
            active: true,
            xpos: 5 * 4,
            ypos: 5 * 4,
            dx: 0,
            dy: 0,
            dir: SpiritDir::East,
            frame: 0,
        }];
        g.reset_r3_life_state();

        for _ in 0..5 {
            assert!(!g.r3_update_spirits(&audio));
        }
        assert!(!g.r3.spirits[0].active, "Spirit should be consumed by cage");
        assert_eq!(g.map[5 * 32 + 6], r3_obj::DIAMOND, "Cage should become Diamond");
        assert_eq!(g.score, 500);
    }

    #[test]
    fn repton3_transporter_moves_repton_and_updates_respawn() {
        let mut g = ReptonGame::new();
        let audio = BbcAudio::silent_for_test();
        g.pack_idx = 1;
        g.load_level(2); // Morning (has 4 transporters)
        g.map.fill(r3_obj::WALL);
        g.map[5 * 32 + 5] = r3_obj::EMPTY;
        g.map[5 * 32 + 6] = r3_obj::TRANSPORTER;
        g.map[12 * 32 + 15] = r3_obj::EMPTY;
        g.r3.transporters = vec![Transporter {
            src_x: 6,
            src_y: 5,
            dst_x: 15,
            dst_y: 12,
        }];
        g.r3.start_x = 5;
        g.r3.start_y = 5;
        g.r3.spirits.clear();
        g.reset_r3_life_state();

        g.r3_use_transporter(6, 5, &audio, 0);
        assert_eq!(g.repton_map_pos(), (15, 12));
        assert_eq!((g.r3.start_x, g.r3.start_y), (15, 12));
        assert_eq!(g.map[5 * 32 + 6], r3_obj::EMPTY);
    }

    #[test]
    fn repton3_crown_time_capsule_and_skull_behave_authentically() {
        let mut g = ReptonGame::new();
        let audio = BbcAudio::silent_for_test();
        g.pack_idx = 1;
        g.load_level(0);
        g.map.fill(r3_obj::WALL);
        g.map[5 * 32 + 5] = r3_obj::EMPTY;
        g.map[5 * 32 + 6] = r3_obj::CROWN;
        g.map[5 * 32 + 7] = r3_obj::TIME_CAPSULE;
        g.map[5 * 32 + 8] = r3_obj::SKULL;
        g.r3.start_x = 5;
        g.r3.start_y = 5;
        g.r3.time_limit = 4000;
        g.r3.spirits.clear();
        g.r3.monsters.clear();
        g.reset_r3_life_state();
        g.time_left = 123;

        let right_in = InputState {
            right: true,
            ..InputState::default()
        };
        g.mode = GameMode::Playing;
        // Walk onto Crown
        for _ in 0..4 {
            g.step_r3_gameplay(&right_in, &audio);
        }
        assert_eq!(g.score, 500);
        // Walk onto Time Capsule
        for _ in 0..4 {
            g.step_r3_gameplay(&right_in, &audio);
        }
        assert!(g.time_left > 3990, "Time capsule should reset timer to time_limit");
        assert_eq!(g.score, 510);
        // Walk onto Skull -> should trigger Dying
        for _ in 0..4 {
            g.step_r3_gameplay(&right_in, &audio);
            if matches!(g.mode, GameMode::Dying { .. }) {
                break;
            }
        }
        assert!(matches!(g.mode, GameMode::Dying { .. }));
    }

    #[test]
    fn repton3_fungus_spreads_into_adjacent_empty_and_earth() {
        let mut g = ReptonGame::new();
        let audio = BbcAudio::silent_for_test();
        g.pack_idx = 1;
        g.load_level(0);
        g.map.fill(r3_obj::WALL);
        g.map[5 * 32 + 5] = r3_obj::FUNGUS;
        g.map[5 * 32 + 6] = r3_obj::GROUND1;
        g.map[10 * 32 + 10] = r3_obj::EMPTY;
        g.r3.start_x = 10;
        g.r3.start_y = 10;
        g.r3.fungus_grace = 0;
        g.reset_r3_life_state();

        let mut spread = false;
        for _ in 0..50 {
            g.r3.fungus_tick = 60;
            g.r3_update_fungus(&audio);
            if g.map[5 * 32 + 6] == r3_obj::FUNGUS {
                spread = true;
                break;
            }
        }
        assert!(spread, "Fungus should spread into adjacent earth/empty tiles");
    }

    #[test]
    fn repton3_hires_and_bbc_render_prelude_cleanly() {
        let mut g = ReptonGame::new();
        g.pack_idx = 1; // Prelude
        g.load_level(0);
        g.reset_life_state();
        g.mode = GameMode::Playing;
        g.apply_r3_level_palette();
        g.redraw_r3_viewport();

        let mut fb_lo = vec![0u32; crate::video::WIN_W * crate::video::WIN_H];
        g.screen.present(&mut fb_lo);
        let lo_lit = fb_lo.iter().filter(|&&p| p != 0).count();
        assert!(lo_lit > 50_000, "BBC Mode 5 Prelude playfield should render");

        let mut hr = crate::hires::HiResRenderer::new();
        let mut fb_hi = vec![0u32; crate::hires::HIRES_W * crate::hires::HIRES_H];
        hr.render(&g, &mut fb_hi);
        let hi_lit = fb_hi.iter().filter(|&&p| p != 0).count();
        assert!(hi_lit > 400_000, "Hi-Res Prelude playfield should render");

        // Per-pack progress persistence round-trip
        let mut p = ProgressData::default();
        assert!(p.mark_completed_in("prelude", 0, 8));
        assert!(p.is_completed_in("prelude", 0, 8));
        assert!(p.is_unlocked_in("prelude", 1, 8));
        assert!(!p.is_completed_in("toccata", 0, 8));
        let ser = p.serialize();
        let parsed = ProgressData::parse(&ser);
        assert_eq!(parsed, p);
    }
}

#[cfg(test)]
mod screenshot_helper {
    use super::*;
    use crate::audio::BbcAudio;
    use crate::hires::{HiResRenderer, HIRES_H, HIRES_W};
    use crate::key_strip::render_strip_2x;
    use crate::pad::PadStyle;

    #[test]
    #[ignore]
    fn capture_hires_password_screenshot() {
        let mut g = ReptonGame::new();
        let audio = BbcAudio::silent_for_test();
        // Showcase Prelude pack with A completed, B next, C unlocked so all badges & tabs shine
        g.progress.mark_completed_in("prelude", 0, 8);
        g.progress.mark_unlocked_in("prelude", 2, 8);
        g.open_password_screen(false, &audio);
        g.select_browsing_pack(1); // Prelude

        let mut hr = HiResRenderer::new();
        let mut fb = vec![0u32; HIRES_W * HIRES_H];
        hr.render(&g, &mut fb);
        let strip_st = g.strip_state(false, false, PadStyle::None, false, true);
        render_strip_2x(&mut fb, &strip_st, None, None);

        let mut rgba = Vec::with_capacity(HIRES_W * HIRES_H * 4);
        for px in fb {
            rgba.push(((px >> 16) & 0xFF) as u8);
            rgba.push(((px >> 8) & 0xFF) as u8);
            rgba.push((px & 0xFF) as u8);
            rgba.push(255);
        }
        let file = std::fs::File::create("assets/screenshots/hires_passwords.png")
            .expect("create screenshot png");
        let w = std::io::BufWriter::new(file);
        let mut enc = png::Encoder::new(w, HIRES_W as u32, HIRES_H as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().expect("png header");
        writer.write_image_data(&rgba).expect("png data");
    }
}
