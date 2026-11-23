//! Persistent 16-screen RPG world engine for BBC Micro Repton 2 (1985).
//!
//! Holds all 16 interconnected 32×32 screens (A–P) live in memory simultaneously,
//! tracks global completion counters across the entire world, dynamically assembles
//! the 42 jigsaw puzzle pieces on Screen A, unlocks the 5 Guardian Skull pairs on
//! Screen A as global objectives complete, runs the Screen A meteor shower, and
//! persists the entire 16-screen world state to disk.

use std::fs;
use std::path::PathBuf;

use bbc_repton::audio::BbcAudio;
use bbc_repton::key_strip::{StripAction, StripState};
use bbc_repton::pad::PadStyle;
use bbc_repton::video::BbcScreen;

use super::data::{
    curvedness, decode_all_screens, decode_puzzle_pieces, decode_transporters,
    lookup_subtile_bytes, music_ch2, music_ch3, playing_sprite_cell, r2_obj, screen_palette,
    R2PuzzlePiece, R2Transporter, NUM_PUZZLE_PIECES, NUM_SCREENS, NUM_TRANSPORTERS,
    PLAYING_SPRITES, START_X, START_Y,
};

#[derive(Clone, Copy, Default)]
pub struct R2Input {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub space_pressed: bool,
    pub return_pressed: bool,
    pub escape_pressed: bool,
    pub map_pressed: bool,
    pub save_pressed: bool,
    pub restart_pressed: bool,
    pub sound_on_pressed: bool,
    pub sound_off_pressed: bool,
    pub music_on_pressed: bool,
    pub music_off_pressed: bool,
    pub left_pressed: bool,
    pub right_pressed: bool,
}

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

#[derive(Clone, Copy, Debug)]
pub struct R2Spirit {
    pub active: bool,
    pub xpos: u8,
    pub ypos: u8,
    pub dx: i8,
    pub dy: i8,
    pub dir: SpiritDir,
    pub frame: u8,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct R2Monster {
    pub active: bool,
    pub xpos: u8,
    pub ypos: u8,
    pub dx: i8,
    pub dy: i8,
    pub wait_counter: u8,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Meteor {
    pub active: bool,
    pub xpos: u8, // 128×128 tile coords
    pub ypos: u8,
}

/// Persistent state of a single 32×32 screen in the 16-screen world.
#[derive(Clone)]
pub struct ScreenState {
    pub tiles: [u8; 1024],
    pub spirits: Vec<R2Spirit>,
    pub monsters: Vec<R2Monster>,
    pub falling_egg: [bool; 1024],
    pub visited: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GlobalCounters {
    pub diamonds: u32,
    pub earth: u32,
    pub monsters: u32,
    pub puzzle_pieces: u32,
    pub transporters: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum R2Mode {
    Status,
    Playing,
    Dying { step: u8, wait_vsyncs: u8 },
    MiniMap { peek_screen: usize },
    Completed,
}

/// Guardian Skull coordinate pairs on Screen A (`screens[0]`).
pub const SKULLS_MONSTERS: [(usize, usize); 2] = [(1, 1), (1, 5)];
pub const SKULLS_DIAMONDS: [(usize, usize); 2] = [(3, 1), (3, 5)];
pub const SKULLS_EARTH: [(usize, usize); 2] = [(5, 1), (5, 5)];
pub const SKULLS_PUZZLES: [(usize, usize); 2] = [(7, 1), (7, 5)];
pub const SKULLS_TRANSPORTERS: [(usize, usize); 2] = [(9, 1), (9, 5)];

pub struct Repton2Game {
    pub screen: BbcScreen,
    pub mode: R2Mode,

    // Persistent 16-screen interconnected world
    pub screens: Vec<ScreenState>,
    pub transporters: [R2Transporter; NUM_TRANSPORTERS],
    pub puzzle_pieces: [R2PuzzlePiece; NUM_PUZZLE_PIECES],
    pub current_screen: usize, // 0..16 (Screens A..P)
    pub respawn_screen: usize,
    pub respawn_x: usize,
    pub respawn_y: usize,

    // Global progress & player stats
    pub counters: GlobalCounters,
    pub score: u32,
    pub hi_score: u32,
    pub lives: i32, // 3 = 4 lives (0-based)
    pub save_flash: u8,

    // Viewport top-left in 128×128 tile coordinates
    pub view_x: u8,
    pub view_y: u8,
    pub vert_dir: i8,
    pub horiz_dir: i8,
    pub repton_sprite: usize, // Playing sprite index (0x12..=0x1E, or 0x00..=0x05 for death)
    pub idle_counter: u8,
    pub main_loop_counter: u8,
    tick_divider: u8,

    // Screen A outdoor meteor shower
    pub meteors: [Meteor; 4],

    // Audio & music state
    pub sound_on: bool,
    pub music_on: bool,
    music_rate_cycle: u8,
    music_note_idx: u8,
    music_enabled: bool,
    map_return_to_play: bool,

    rng: u32,
}

impl Default for Repton2Game {
    fn default() -> Self {
        Self::new()
    }
}

impl Repton2Game {
    pub fn new() -> Self {
        let mut g = Self::build_fresh_world();
        // Auto-load saved 16-screen world if present
        let _ = g.load_world_from_disk();
        g.render_status_screen();
        g
    }

    pub fn build_fresh_world() -> Self {
        let raw_screens = decode_all_screens();
        let transporters = decode_transporters();
        let puzzle_pieces = decode_puzzle_pieces();

        let mut screens: Vec<ScreenState> = raw_screens
            .into_iter()
            .enumerate()
            .map(|(sidx, mut tiles)| {
                let mut spirits = Vec::new();
                // On Screens B–P (1..16), tile 9 spawns a Spirit; on Screen A (0) it's the Finish goal!
                if sidx > 0 {
                    for y in 0..32usize {
                        for x in 0..32usize {
                            if tiles[y * 32 + x] == r2_obj::SPIRIT_OR_FINISH {
                                tiles[y * 32 + x] = r2_obj::EMPTY;
                                spirits.push(R2Spirit {
                                    active: true,
                                    xpos: (x * 4) as u8,
                                    ypos: (y * 4) as u8,
                                    dx: 0,
                                    dy: 0,
                                    dir: SpiritDir::North,
                                    frame: 0,
                                });
                            }
                        }
                    }
                }
                ScreenState {
                    tiles,
                    spirits,
                    monsters: Vec::new(),
                    falling_egg: [false; 1024],
                    visited: sidx == 0,
                }
            })
            .collect();

        // Place all 64 transporters onto their source screens
        for tr in &transporters {
            let s = tr.src_screen as usize;
            let x = tr.src_x as usize;
            let y = tr.src_y as usize;
            if s < NUM_SCREENS && x < 32 && y < 32 {
                screens[s].tiles[y * 32 + x] = r2_obj::TRANSPORTER;
            }
        }

        // Place all 42 puzzle pieces onto their source screens (tile IDs 32..=73)
        for (i, pz) in puzzle_pieces.iter().enumerate() {
            let s = pz.screen as usize;
            let x = pz.x as usize;
            let y = pz.y as usize;
            if s < NUM_SCREENS && x < 32 && y < 32 {
                screens[s].tiles[y * 32 + x] = r2_obj::FIRST_PUZZLE + i as u8;
            }
        }

        // Initialize left-hand wall-following direction for every Spirit
        for scr in screens.iter_mut() {
            for sp in scr.spirits.iter_mut() {
                let x = (sp.xpos >> 2) as usize;
                let y = (sp.ypos >> 2) as usize;
                sp.dir = initial_spirit_dir(&scr.tiles, x, y);
            }
        }

        let mut g = Self {
            screen: BbcScreen::new(),
            mode: R2Mode::Status,
            screens,
            transporters,
            puzzle_pieces,
            current_screen: 0,
            respawn_screen: 0,
            respawn_x: START_X,
            respawn_y: START_Y,
            counters: GlobalCounters::default(),
            score: 0,
            hi_score: 0,
            lives: 3,
            save_flash: 0,
            view_x: ((START_X * 4) as u8).wrapping_sub(14),
            view_y: ((START_Y * 4) as u8).wrapping_sub(14),
            vert_dir: 0,
            horiz_dir: 0,
            repton_sprite: 0x13, // Standing
            idle_counter: 0,
            main_loop_counter: 0,
            tick_divider: 0,
            meteors: [Meteor::default(); 4],
            sound_on: true,
            music_on: true,
            music_rate_cycle: 0xFF,
            music_note_idx: 0xFF,
            music_enabled: false,
            map_return_to_play: false,
            rng: 0x1985_2222,
        };
        g.recompute_global_counters();
        g.update_guardian_skulls();
        g
    }

    pub fn current_tiles(&self) -> &[u8; 1024] {
        &self.screens[self.current_screen].tiles
    }

    pub fn current_screen_letter(&self) -> char {
        (b'A' + (self.current_screen as u8)) as char
    }

    pub fn repton_map_pos(&self) -> (usize, usize) {
        let ox = (self.view_x.wrapping_add(15) >> 2) as usize;
        let oy = (self.view_y.wrapping_add(15) >> 2) as usize;
        (ox.min(31), oy.min(31))
    }

    pub fn active_spirits(&self) -> Vec<(u8, u8, u8)> {
        self.screens[self.current_screen]
            .spirits
            .iter()
            .filter(|s| s.active)
            .map(|s| (s.xpos, s.ypos, s.frame))
            .collect()
    }

    pub fn active_monsters(&self) -> Vec<(u8, u8, u8)> {
        self.screens[self.current_screen]
            .monsters
            .iter()
            .filter(|m| m.active)
            .map(|m| (m.xpos, m.ypos, m.wait_counter))
            .collect()
    }

    pub fn active_meteors(&self) -> Vec<(u8, u8)> {
        if self.current_screen != 0 {
            return Vec::new();
        }
        self.meteors
            .iter()
            .filter(|m| m.active)
            .map(|m| (m.xpos, m.ypos))
            .collect()
    }

    /// Recompute all 5 global completion counters across all 16 screens simultaneously.
    pub fn recompute_global_counters(&mut self) {
        let mut diamonds = 0u32;
        let mut earth = 0u32;
        let mut monsters = 0u32;

        for scr in &self.screens {
            for &t in &scr.tiles {
                match t {
                    r2_obj::DIAMOND | r2_obj::SAFE | r2_obj::CAGE => diamonds += 1,
                    t if r2_obj::is_earth(t) => earth += 1,
                    r2_obj::EGG => monsters += 1,
                    _ => {}
                }
            }
            monsters += scr.monsters.iter().filter(|m| m.active).count() as u32;
        }

        let puzzle_pieces = self
            .puzzle_pieces
            .iter()
            .filter(|p| !p.collected)
            .count() as u32;
        let transporters = self.transporters.iter().filter(|t| !t.used).count() as u32;

        self.counters = GlobalCounters {
            diamonds,
            earth,
            monsters,
            puzzle_pieces,
            transporters,
        };
    }

    /// Unlock each of the 5 Guardian Skull pairs on Screen A (`screens[0]`) once its
    /// global counter hits zero (or `<= 1` for puzzle pieces, since piece 42 is behind them).
    pub fn update_guardian_skulls(&mut self) {
        let checks = [
            (self.counters.monsters == 0, SKULLS_MONSTERS),
            (self.counters.diamonds == 0, SKULLS_DIAMONDS),
            (self.counters.earth == 0, SKULLS_EARTH),
            (self.counters.puzzle_pieces <= 1, SKULLS_PUZZLES),
            (self.counters.transporters == 0, SKULLS_TRANSPORTERS),
        ];
        for (unlocked, pair) in checks {
            if unlocked {
                for (x, y) in pair {
                    if self.screens[0].tiles[y * 32 + x] == r2_obj::SKULL {
                        self.screens[0].tiles[y * 32 + x] = r2_obj::EMPTY;
                        if self.current_screen == 0 {
                            self.draw_world_object(x, y);
                        }
                    }
                }
            }
        }
    }

    pub fn strip_state(
        &self,
        controller_connected: bool,
        use_controller: bool,
        pad_style: PadStyle,
        fullscreen: bool,
        hires: bool,
    ) -> StripState {
        StripState {
            sound_on: self.sound_on,
            music_on: self.music_on,
            in_game: matches!(self.mode, R2Mode::Playing),
            on_status: matches!(self.mode, R2Mode::Status),
            can_password: matches!(self.mode, R2Mode::Status | R2Mode::Playing),
            on_password: false,
            can_map: true,
            on_map: matches!(self.mode, R2Mode::MiniMap { .. }),
            controller_connected,
            use_controller,
            pad_style,
            fullscreen,
            hires,
        }
    }

    pub fn handle_strip_action(&mut self, action: StripAction, audio: &BbcAudio) {
        match action {
            StripAction::PlaySpace => match self.mode {
                R2Mode::Status => self.enter_play(),
                R2Mode::MiniMap { .. } => self.close_minimap(),
                R2Mode::Completed => self.restart_world(),
                _ => {}
            },
            StripAction::StatusReturn => {
                if self.mode == R2Mode::Playing {
                    self.music_enabled = false;
                    audio.flush_all();
                    let _ = self.save_world_to_disk();
                    self.render_status_screen();
                    self.mode = R2Mode::Status;
                }
            }
            StripAction::ShowMap => match self.mode {
                R2Mode::Status => {
                    self.map_return_to_play = false;
                    self.open_minimap();
                }
                R2Mode::Playing => {
                    self.map_return_to_play = true;
                    self.music_enabled = false;
                    audio.flush_all();
                    self.open_minimap();
                }
                R2Mode::MiniMap { .. } => self.close_minimap(),
                _ => {}
            },
            StripAction::Password => {
                // F4 = Save World Progress immediately
                if self.save_world_to_disk().is_ok() {
                    self.save_flash = 60;
                    if self.sound_on {
                        audio.sound(0x13, 1, 190, 2);
                    }
                    if self.mode == R2Mode::Status {
                        self.render_status_screen();
                    }
                }
            }
            StripAction::ToggleSound => {
                self.sound_on = !self.sound_on;
                if !self.sound_on {
                    audio.flush_all();
                }
                if self.mode == R2Mode::Status {
                    self.render_status_screen();
                }
            }
            StripAction::ToggleMusic => {
                self.music_on = !self.music_on;
                if !self.music_on {
                    audio.flush_all();
                }
                if self.mode == R2Mode::Status {
                    self.render_status_screen();
                }
            }
            StripAction::KillRepton => {
                if self.mode == R2Mode::Playing {
                    self.begin_kill_repton(audio);
                }
            }
            StripAction::Restart => {
                self.music_enabled = false;
                audio.flush_all();
                self.restart_world();
            }
            _ => {}
        }
    }

    pub fn restart_world(&mut self) {
        let hi = self.hi_score;
        let sound_on = self.sound_on;
        let music_on = self.music_on;
        *self = Self::build_fresh_world();
        self.hi_score = hi;
        self.sound_on = sound_on;
        self.music_on = music_on;
        self.render_status_screen();
    }

    fn enter_play(&mut self) {
        self.screen.set_r3_palette(screen_palette(self.current_screen));
        self.redraw_viewport();
        self.music_enabled = true;
        self.tick_divider = 0;
        self.mode = R2Mode::Playing;
    }

    fn open_minimap(&mut self) {
        let scr = self.current_screen;
        self.mode = R2Mode::MiniMap { peek_screen: scr };
        self.render_minimap(scr);
    }

    fn close_minimap(&mut self) {
        if self.map_return_to_play {
            self.map_return_to_play = false;
            self.enter_play();
        } else {
            self.render_status_screen();
            self.mode = R2Mode::Status;
        }
    }

    pub fn tick_vsync(&mut self, input: &R2Input, audio: &BbcAudio) {
        if self.save_flash > 0 {
            self.save_flash -= 1;
        }

        // Authentic BBC Repton 2 2-channel in-game music
        if self.music_enabled && self.mode == R2Mode::Playing {
            self.music_rate_cycle = self.music_rate_cycle.wrapping_add(1);
            if (self.music_rate_cycle & 0x07) == 0 {
                self.music_note_idx = self.music_note_idx.wrapping_add(1);
                if self.sound_on && self.music_on {
                    let n2 = music_ch2(self.music_note_idx as usize);
                    let n3 = music_ch3(self.music_note_idx as usize);
                    if n2 != 0 {
                        audio.sound(0x12, 1, n2, 1);
                    }
                    if n3 != 0 {
                        audio.sound(0x13, 1, n3, 1);
                    }
                }
            }
        }

        if input.sound_off_pressed {
            self.sound_on = false;
            audio.flush_all();
        }
        if input.sound_on_pressed {
            self.sound_on = true;
        }
        if input.music_off_pressed {
            self.music_on = false;
            audio.flush_all();
        }
        if input.music_on_pressed {
            self.music_on = true;
        }
        if input.restart_pressed {
            self.music_enabled = false;
            audio.flush_all();
            self.restart_world();
            return;
        }

        match self.mode {
            R2Mode::Status => {
                if input.space_pressed {
                    self.enter_play();
                } else if input.map_pressed {
                    self.map_return_to_play = false;
                    self.open_minimap();
                } else if input.save_pressed && self.save_world_to_disk().is_ok() {
                    self.save_flash = 60;
                    self.render_status_screen();
                }
            }

            R2Mode::Playing => {
                if input.return_pressed {
                    self.music_enabled = false;
                    audio.flush_all();
                    let _ = self.save_world_to_disk();
                    self.render_status_screen();
                    self.mode = R2Mode::Status;
                    return;
                }
                if input.map_pressed {
                    self.map_return_to_play = true;
                    self.music_enabled = false;
                    audio.flush_all();
                    self.open_minimap();
                    return;
                }
                if input.escape_pressed {
                    self.begin_kill_repton(audio);
                    return;
                }
                self.tick_divider ^= 1;
                if self.tick_divider == 0 {
                    self.step_gameplay(input, audio);
                }
            }

            R2Mode::Dying { step, wait_vsyncs } => {
                if wait_vsyncs > 0 {
                    self.mode = R2Mode::Dying {
                        step,
                        wait_vsyncs: wait_vsyncs - 1,
                    };
                } else if step < 6 {
                    // Authentic Repton 2 death sprites 0x05..0x00
                    self.repton_sprite = (5 - step) as usize;
                    self.draw_repton();
                    self.mode = R2Mode::Dying {
                        step: step + 1,
                        wait_vsyncs: 6,
                    };
                } else {
                    self.lives -= 1;
                    if self.lives < 0 {
                        // Out of lives: restart fresh world
                        self.restart_world();
                    } else {
                        // Reincarnate at last transporter destination (or Screen A start)
                        self.current_screen = self.respawn_screen;
                        self.view_x = ((self.respawn_x * 4) as u8).wrapping_sub(14);
                        self.view_y = ((self.respawn_y * 4) as u8).wrapping_sub(14);
                        self.vert_dir = 0;
                        self.horiz_dir = 0;
                        self.repton_sprite = 0x13;
                        self.meteors = [Meteor::default(); 4];
                        self.render_status_screen();
                        self.mode = R2Mode::Status;
                    }
                }
            }

            R2Mode::MiniMap { peek_screen } => {
                self.main_loop_counter = self.main_loop_counter.wrapping_add(1);
                if peek_screen == self.current_screen {
                    let (rx, ry) = self.repton_map_pos();
                    let blink = (self.main_loop_counter & 0x10) == 0;
                    self.screen.draw_minimap_marker(rx, ry, blink);
                }
                if input.left_pressed {
                    let prev = self.step_visited_screen(peek_screen, -1);
                    self.mode = R2Mode::MiniMap { peek_screen: prev };
                    self.render_minimap(prev);
                } else if input.right_pressed {
                    let next = self.step_visited_screen(peek_screen, 1);
                    self.mode = R2Mode::MiniMap { peek_screen: next };
                    self.render_minimap(next);
                } else if input.return_pressed {
                    self.map_return_to_play = false;
                    self.render_status_screen();
                    self.mode = R2Mode::Status;
                } else if input.space_pressed || input.map_pressed {
                    self.close_minimap();
                }
            }

            R2Mode::Completed => {
                if input.space_pressed {
                    self.restart_world();
                }
            }
        }
    }

    fn step_visited_screen(&self, cur: usize, delta: isize) -> usize {
        let mut idx = cur as isize;
        for _ in 0..NUM_SCREENS {
            idx = (idx + delta).rem_euclid(NUM_SCREENS as isize);
            if self.screens[idx as usize].visited {
                return idx as usize;
            }
        }
        cur
    }

    fn add_score(&mut self, pts: u32) {
        self.score = (self.score + pts).min(999_999);
        if self.score > self.hi_score {
            self.hi_score = self.score;
        }
    }

    fn next_rand(&mut self) -> u8 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.rng >> 24) as u8
    }

    fn begin_kill_repton(&mut self, audio: &BbcAudio) {
        self.music_enabled = false;
        if self.sound_on {
            audio.sound(0x10, -15, 6, 2);
        }
        self.mode = R2Mode::Dying {
            step: 0,
            wait_vsyncs: 4,
        };
    }

    #[inline]
    fn get_obj(&self, x: usize, y: usize) -> u8 {
        if x >= 32 || y >= 32 {
            r2_obj::WALL_FIRST
        } else {
            self.screens[self.current_screen].tiles[y * 32 + x]
        }
    }

    #[inline]
    fn set_obj(&mut self, x: usize, y: usize, val: u8) {
        if x < 32 && y < 32 {
            self.screens[self.current_screen].tiles[y * 32 + x] = val;
        }
    }

    fn can_enter(&self, obj: u8) -> bool {
        r2_obj::is_empty(obj)
            || r2_obj::is_earth(obj)
            || r2_obj::is_puzzle(obj)
            || matches!(
                obj,
                r2_obj::DIAMOND
                    | r2_obj::KEY
                    | r2_obj::SKULL
                    | r2_obj::SPIRIT_OR_FINISH
                    | r2_obj::STATUS_TRIGGER
                    | r2_obj::TRANSPORTER
            )
    }

    // -------------------------------------------------------------------------
    // Core Gameplay Step (~25 Hz)
    // -------------------------------------------------------------------------

    pub fn step_gameplay(&mut self, input: &R2Input, audio: &BbcAudio) {
        if ((self.view_x.wrapping_add(2)) & 3) == 0 && ((self.view_y.wrapping_add(2)) & 3) == 0 {
            self.vert_dir = 0;
            self.horiz_dir = 0;
            let up_x = (self.view_x.wrapping_add(14) >> 2) as usize;
            let up_y = (self.view_y.wrapping_add(13) >> 2) as usize;
            if input.up && self.can_enter(self.get_obj(up_x, up_y)) {
                self.vert_dir += 1;
            }
            let dn_x = (self.view_x.wrapping_add(14) >> 2) as usize;
            let dn_y = (self.view_y.wrapping_add(18) >> 2) as usize;
            if input.down && self.can_enter(self.get_obj(dn_x, dn_y)) {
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

        if self.vert_dir > 0 {
            self.move_up();
        } else if self.vert_dir < 0 {
            self.move_down();
        }
        if self.horiz_dir < 0 {
            self.move_left(audio);
        } else if self.horiz_dir > 0 {
            self.move_right(audio);
        }

        // Repton animation sprite
        if self.vert_dir != 0 {
            self.repton_sprite = 0x15 + (((self.view_y >> 2) & 1) as usize);
        } else if self.horiz_dir != 0 {
            let phase = ((self.view_x >> 1) & 3) as usize;
            self.repton_sprite = if self.horiz_dir < 0 {
                0x1B + phase
            } else {
                0x1A - phase
            };
        }

        if self.vert_dir != 0 || self.horiz_dir != 0 {
            self.idle_counter = 0;
        } else if self.idle_counter >= 120 {
            const IDLE: [usize; 4] = [0x13, 0x14, 0x13, 0x12];
            self.repton_sprite = IDLE[((self.main_loop_counter >> 4) & 3) as usize];
            self.draw_repton();
        } else {
            self.idle_counter = self.idle_counter.wrapping_add(1);
        }

        // Pickups, Puzzle Pieces, Transporters, Status Trigger, Skulls, Finish
        if self.handle_repton_cell(audio) {
            return;
        }

        // Rocks & Eggs gravity/rolling
        let (rx, ry) = self.repton_map_pos();
        let prev = self.get_obj(rx, ry);
        self.set_obj(rx, ry, r2_obj::REPTON_MARKER);
        let died_rock = self.update_rocks_and_eggs(audio);
        if self.get_obj(rx, ry) == r2_obj::REPTON_MARKER {
            self.set_obj(rx, ry, prev);
        }
        if died_rock {
            return;
        }

        // Monsters, Spirits, and Screen A Meteor Shower
        if self.update_monsters(audio) {
            return;
        }
        if self.update_spirits(audio) {
            return;
        }
        if self.current_screen == 0 && self.update_meteors(audio) {
            return;
        }

        self.main_loop_counter = self.main_loop_counter.wrapping_add(1);
    }

    fn move_down(&mut self) {
        self.screen.blank_sprite_4x4(14, 14);
        self.view_y = self.view_y.wrapping_add(1);
        self.screen.scroll(256);
        self.draw_repton();
        let bottom_ty = self.view_y.wrapping_add(31);
        for col in 0..32usize {
            let tx = self.view_x.wrapping_add(col as u8);
            self.draw_screen_cell(col, 31, tx, bottom_ty);
        }
    }

    fn move_up(&mut self) {
        self.screen.blank_sprite_4x4(14, 14);
        self.view_y = self.view_y.wrapping_sub(1);
        self.screen.scroll(-256);
        self.draw_repton();
        let top_ty = self.view_y;
        for col in 0..32usize {
            let tx = self.view_x.wrapping_add(col as u8);
            self.draw_screen_cell(col, 0, tx, top_ty);
        }
    }

    fn move_left(&mut self, audio: &BbcAudio) {
        let p1_x = (self.view_x.wrapping_add(13) >> 2) as usize;
        let p1_y = (self.view_y.wrapping_add(14) >> 2) as usize;
        let p1_obj = self.get_obj(p1_x, p1_y);

        if p1_obj == r2_obj::ROCK || p1_obj == r2_obj::EGG {
            let p2_x = (self.view_x.wrapping_add(9) >> 2) as usize;
            if !r2_obj::is_empty(self.get_obj(p2_x, p1_y)) {
                return;
            }
            self.crush_monster_at(p2_x, p1_y, audio);
            self.set_obj(p2_x, p1_y, p1_obj);
            self.set_obj(p1_x, p1_y, r2_obj::EMPTY);
            self.draw_world_object(p1_x, p1_y);
            self.draw_world_object(p2_x, p1_y);
        } else if !self.can_enter(p1_obj) {
            return;
        }

        self.screen.blank_sprite_4x4(14, 14);
        self.view_x = self.view_x.wrapping_sub(1);
        self.screen.scroll(-8);
        self.draw_repton();
        let left_tx = self.view_x;
        for row in 0..32usize {
            let ty = self.view_y.wrapping_add(row as u8);
            self.draw_screen_cell(0, row, left_tx, ty);
        }
    }

    fn move_right(&mut self, audio: &BbcAudio) {
        let p1_x = (self.view_x.wrapping_add(18) >> 2) as usize;
        let p1_y = (self.view_y.wrapping_add(14) >> 2) as usize;
        let p1_obj = self.get_obj(p1_x, p1_y);

        if p1_obj == r2_obj::ROCK || p1_obj == r2_obj::EGG {
            let p2_x = (self.view_x.wrapping_add(22) >> 2) as usize;
            if !r2_obj::is_empty(self.get_obj(p2_x, p1_y)) {
                return;
            }
            self.crush_monster_at(p2_x, p1_y, audio);
            self.set_obj(p2_x, p1_y, p1_obj);
            self.set_obj(p1_x, p1_y, r2_obj::EMPTY);
            self.draw_world_object(p1_x, p1_y);
            self.draw_world_object(p2_x, p1_y);
        } else if !self.can_enter(p1_obj) {
            return;
        }

        self.screen.blank_sprite_4x4(14, 14);
        self.view_x = self.view_x.wrapping_add(1);
        self.screen.scroll(8);
        self.draw_repton();
        let right_tx = self.view_x.wrapping_add(31);
        for row in 0..32usize {
            let ty = self.view_y.wrapping_add(row as u8);
            self.draw_screen_cell(31, row, right_tx, ty);
        }
    }

    /// Handle pickups, cross-screen transporters, puzzle pieces, status trigger, skulls, and Finish.
    /// Returns `true` if tick ended early (death, teleport, status, or victory).
    fn handle_repton_cell(&mut self, audio: &BbcAudio) -> bool {
        let corners = [
            (self.view_x.wrapping_add(14), self.view_y.wrapping_add(14)),
            (self.view_x.wrapping_add(14), self.view_y.wrapping_add(17)),
            (self.view_x.wrapping_add(17), self.view_y.wrapping_add(14)),
        ];
        let mut changed_global = false;

        for (tx, ty) in corners {
            let ox = (tx >> 2) as usize;
            let oy = (ty >> 2) as usize;
            if ox >= 32 || oy >= 32 {
                continue;
            }
            let obj = self.get_obj(ox, oy);
            if r2_obj::is_empty(obj) {
                continue;
            }
            if r2_obj::is_earth(obj) {
                self.set_obj(ox, oy, r2_obj::EMPTY);
                self.add_score(1);
                changed_global = true;
            } else if obj == r2_obj::DIAMOND {
                self.set_obj(ox, oy, r2_obj::EMPTY);
                self.add_score(50);
                if self.sound_on {
                    audio.sound(0x13, 1, 200, 1);
                }
                changed_global = true;
            } else if obj == r2_obj::KEY {
                self.set_obj(ox, oy, r2_obj::EMPTY);
                self.add_score(30);
                self.unlock_safes_on_current_screen(audio);
            } else if r2_obj::is_puzzle(obj) {
                let idx = (obj - r2_obj::FIRST_PUZZLE) as usize;
                self.set_obj(ox, oy, r2_obj::EMPTY);
                self.collect_puzzle_piece(idx, audio);
                changed_global = true;
            } else if obj == r2_obj::SKULL {
                self.begin_kill_repton(audio);
                return true;
            } else if obj == r2_obj::STATUS_TRIGGER {
                self.music_enabled = false;
                audio.flush_all();
                self.recompute_global_counters();
                self.update_guardian_skulls();
                self.render_status_screen();
                self.mode = R2Mode::Status;
                return true;
            } else if obj == r2_obj::SPIRIT_OR_FINISH && self.current_screen == 0 {
                // Reached the Starport / Finish beacon on Screen A!
                self.music_enabled = false;
                audio.flush_all();
                self.add_score(5000);
                self.render_completed_screen();
                self.mode = R2Mode::Completed;
                return true;
            } else if obj == r2_obj::TRANSPORTER {
                self.use_transporter(ox, oy, audio);
                return true;
            }
        }

        if changed_global {
            self.recompute_global_counters();
            self.update_guardian_skulls();
        }
        false
    }

    pub fn collect_puzzle_piece(&mut self, idx: usize, audio: &BbcAudio) {
        if idx >= NUM_PUZZLE_PIECES || self.puzzle_pieces[idx].collected {
            return;
        }
        self.puzzle_pieces[idx].collected = true;
        let dx = self.puzzle_pieces[idx].dst_x as usize;
        let dy = self.puzzle_pieces[idx].dst_y as usize;
        // Dynamically assemble the piece on Screen A!
        if dx < 32 && dy < 32 {
            self.screens[0].tiles[dy * 32 + dx] = r2_obj::FIRST_PUZZLE + idx as u8;
            if self.current_screen == 0 {
                self.draw_world_object(dx, dy);
            }
        }
        self.add_score(250);
        if self.sound_on {
            audio.sound(0x12, 1, 160, 2);
            audio.sound(0x13, 1, 210, 2);
        }
        self.recompute_global_counters();
        self.update_guardian_skulls();
    }

    fn unlock_safes_on_current_screen(&mut self, audio: &BbcAudio) {
        if self.sound_on {
            audio.sound(0x12, 1, 140, 2);
        }
        for y in 0..32usize {
            for x in 0..32usize {
                if self.screens[self.current_screen].tiles[y * 32 + x] == r2_obj::SAFE {
                    self.screens[self.current_screen].tiles[y * 32 + x] = r2_obj::DIAMOND;
                    self.draw_world_object(x, y);
                }
            }
        }
    }

    pub fn use_transporter(&mut self, sx: usize, sy: usize, audio: &BbcAudio) {
        let cur = self.current_screen as u8;
        let found_idx = self
            .transporters
            .iter()
            .position(|t| t.src_screen == cur && t.src_x as usize == sx && t.src_y as usize == sy);

        self.set_obj(sx, sy, r2_obj::EMPTY);

        let Some(idx) = found_idx else {
            return;
        };
        self.transporters[idx].used = true;
        let dst_scr = self.transporters[idx].dst_screen as usize;
        let dst_x = self.transporters[idx].dst_x as usize;
        let dst_y = self.transporters[idx].dst_y as usize;

        if self.sound_on {
            audio.sound(0x11, 1, 120, 2);
            audio.sound(0x12, 1, 180, 2);
        }

        self.current_screen = dst_scr.min(NUM_SCREENS - 1);
        self.screens[self.current_screen].visited = true;
        self.respawn_screen = self.current_screen;
        self.respawn_x = dst_x;
        self.respawn_y = dst_y;
        self.view_x = ((dst_x * 4) as u8).wrapping_sub(14);
        self.view_y = ((dst_y * 4) as u8).wrapping_sub(14);
        self.vert_dir = 0;
        self.horiz_dir = 0;
        self.repton_sprite = 0x13;
        self.meteors = [Meteor::default(); 4];

        self.recompute_global_counters();
        self.update_guardian_skulls();
        let _ = self.save_world_to_disk();

        self.screen.set_r3_palette(screen_palette(self.current_screen));
        self.redraw_viewport();
    }

    // -------------------------------------------------------------------------
    // Rocks, Eggs, Monsters, Spirits, Meteors
    // -------------------------------------------------------------------------

    fn move_falling_obj(
        &mut self,
        src_x: usize,
        src_y: usize,
        dst_x: usize,
        dst_y: usize,
        obj: u8,
        audio: &BbcAudio,
    ) -> bool {
        self.set_obj(src_x, src_y, r2_obj::EMPTY);
        self.screens[self.current_screen].falling_egg[src_y * 32 + src_x] = false;
        self.crush_monster_at(dst_x, dst_y, audio);

        self.set_obj(dst_x, dst_y, obj);
        if obj == r2_obj::EGG {
            self.screens[self.current_screen].falling_egg[dst_y * 32 + dst_x] = true;
        }
        if self.sound_on {
            let amp = (src_y as i16 / 4) - 15;
            audio.sound(0x10, amp.clamp(-15, -1), 4, 2);
        }
        self.draw_world_object(src_x, src_y);
        self.draw_world_object(dst_x, dst_y);

        let under = self.get_obj(dst_x, dst_y + 1);
        if under == r2_obj::REPTON_MARKER {
            self.begin_kill_repton(audio);
            return true;
        }
        false
    }

    fn update_rocks_and_eggs(&mut self, audio: &BbcAudio) -> bool {
        for y in (0..=30usize).rev() {
            for x in (0..=31usize).rev() {
                let obj = self.get_obj(x, y);
                if obj != r2_obj::ROCK && obj != r2_obj::EGG {
                    continue;
                }
                let below = self.get_obj(x, y + 1);
                if r2_obj::is_empty(below) {
                    if self.move_falling_obj(x, y, x, y + 1, obj, audio) {
                        return true;
                    }
                } else {
                    let c = curvedness(below);
                    let can_left = c == 3 || c == 2;
                    let can_right = c == 3 || c == 0;
                    if can_left
                        && x > 0
                        && r2_obj::is_empty(self.get_obj(x - 1, y))
                        && r2_obj::is_empty(self.get_obj(x - 1, y + 1))
                    {
                        if self.move_falling_obj(x, y, x - 1, y + 1, obj, audio) {
                            return true;
                        }
                    } else if can_right
                        && x < 31
                        && r2_obj::is_empty(self.get_obj(x + 1, y))
                        && r2_obj::is_empty(self.get_obj(x + 1, y + 1))
                    {
                        if self.move_falling_obj(x, y, x + 1, y + 1, obj, audio) {
                            return true;
                        }
                    } else if obj == r2_obj::EGG
                        && self.screens[self.current_screen].falling_egg[y * 32 + x]
                    {
                        self.screens[self.current_screen].falling_egg[y * 32 + x] = false;
                        self.crack_egg(x, y, audio);
                    }
                }
            }
        }
        false
    }

    fn crack_egg(&mut self, ox: usize, oy: usize, audio: &BbcAudio) {
        self.set_obj(ox, oy, r2_obj::EMPTY);
        self.draw_world_object(ox, oy);
        if self.sound_on {
            audio.sound(0x10, -12, 8, 2);
        }
        self.screens[self.current_screen].monsters.push(R2Monster {
            active: true,
            xpos: (ox * 4) as u8,
            ypos: (oy * 4) as u8,
            dx: 0,
            dy: 0,
            wait_counter: 0,
        });
    }

    fn crush_monster_at(&mut self, ox: usize, oy: usize, audio: &BbcAudio) {
        let mut crushed = 0u32;
        for m in self.screens[self.current_screen].monsters.iter_mut() {
            if m.active && (m.xpos >> 2) as usize == ox && (m.ypos >> 2) as usize == oy {
                m.active = false;
                crushed += 1;
            }
        }
        if crushed > 0 {
            self.add_score(500 * crushed);
            if self.sound_on {
                audio.sound(0x10, 1, 1, 1);
            }
            self.recompute_global_counters();
            self.update_guardian_skulls();
        }
    }

    fn update_monsters(&mut self, audio: &BbcAudio) -> bool {
        let rep_x = self.view_x.wrapping_add(15);
        let rep_y = self.view_y.wrapping_add(15);
        let m_sp = if (self.main_loop_counter & 0x08) != 0 {
            0x11
        } else {
            0x10
        };
        let count = self.screens[self.current_screen].monsters.len();
        for i in 0..count {
            if !self.screens[self.current_screen].monsters[i].active {
                continue;
            }
            let mx = self.screens[self.current_screen].monsters[i].xpos;
            let my = self.screens[self.current_screen].monsters[i].ypos;
            let wait = self.screens[self.current_screen].monsters[i].wait_counter;

            if (mx as i16 - rep_x as i16).abs() <= 3
                && (my as i16 - rep_y as i16).abs() <= 3
                && wait >= 96
            {
                self.begin_kill_repton(audio);
                return true;
            }

            if wait < 96 {
                self.screens[self.current_screen].monsters[i].wait_counter = wait.saturating_add(3);
                let sp = if wait < 64 { 0x09 } else { 0x0F };
                self.draw_playing_sprite_world(mx, my, sp);
                continue;
            }

            if (mx & 3) == 0 && (my & 3) == 0 {
                let (dx, dy) = self.choose_monster_dir((mx >> 2) as isize, (my >> 2) as isize);
                self.screens[self.current_screen].monsters[i].dx = dx;
                self.screens[self.current_screen].monsters[i].dy = dy;
            }

            self.draw_world_object((mx >> 2) as usize, (my >> 2) as usize);
            let dx = self.screens[self.current_screen].monsters[i].dx;
            let dy = self.screens[self.current_screen].monsters[i].dy;
            let nx = (mx as i16 + dx as i16).clamp(0, 124) as u8;
            let ny = (my as i16 + dy as i16).clamp(0, 124) as u8;
            self.screens[self.current_screen].monsters[i].xpos = nx;
            self.screens[self.current_screen].monsters[i].ypos = ny;

            if self.get_obj((nx >> 2) as usize, (ny >> 2) as usize) == r2_obj::ROCK {
                self.screens[self.current_screen].monsters[i].active = false;
                self.add_score(500);
                self.recompute_global_counters();
                self.update_guardian_skulls();
                continue;
            }

            self.draw_playing_sprite_world(nx, ny, m_sp);
        }
        false
    }

    fn choose_monster_dir(&self, mx: isize, my: isize) -> (i8, i8) {
        let (rx, ry) = self.repton_map_pos();
        let rx = rx as isize;
        let ry = ry as isize;
        let mut best_dist = (mx - rx).pow(2) + (my - ry).pow(2);
        let mut best = (0i8, 0i8);
        for (dx, dy) in [(0isize, -1isize), (0, 1), (1, 0), (-1, 0)] {
            let nx = mx + dx;
            let ny = my + dy;
            if (0..32).contains(&nx)
                && (0..32).contains(&ny)
                && r2_obj::is_passable_by_spirit(self.get_obj(nx as usize, ny as usize))
            {
                let d = (nx - rx).pow(2) + (ny - ry).pow(2);
                if d < best_dist {
                    best_dist = d;
                    best = (dx as i8, dy as i8);
                }
            }
        }
        best
    }

    fn update_spirits(&mut self, audio: &BbcAudio) -> bool {
        let rep_x = self.view_x.wrapping_add(15);
        let rep_y = self.view_y.wrapping_add(15);
        let count = self.screens[self.current_screen].spirits.len();

        for i in 0..count {
            if !self.screens[self.current_screen].spirits[i].active {
                continue;
            }
            let sx = self.screens[self.current_screen].spirits[i].xpos;
            let sy = self.screens[self.current_screen].spirits[i].ypos;

            if (sx as i16 - rep_x as i16).abs() <= 3 && (sy as i16 - rep_y as i16).abs() <= 3 {
                self.begin_kill_repton(audio);
                return true;
            }

            if (sx & 3) == 0 && (sy & 3) == 0 {
                let gx = (sx >> 2) as usize;
                let gy = (sy >> 2) as usize;
                if self.get_obj(gx, gy) == r2_obj::CAGE {
                    self.set_obj(gx, gy, r2_obj::DIAMOND);
                    self.screens[self.current_screen].spirits[i].active = false;
                    self.add_score(500);
                    if self.sound_on {
                        audio.sound(0x13, 1, 210, 2);
                    }
                    self.draw_world_object(gx, gy);
                    continue;
                }
                let dir = self.screens[self.current_screen].spirits[i].dir;
                if let Some(next_dir) =
                    choose_spirit_step(&self.screens[self.current_screen].tiles, gx, gy, dir)
                {
                    let (dx, dy) = next_dir.delta();
                    self.screens[self.current_screen].spirits[i].dir = next_dir;
                    self.screens[self.current_screen].spirits[i].dx = dx;
                    self.screens[self.current_screen].spirits[i].dy = dy;
                } else {
                    self.screens[self.current_screen].spirits[i].dx = 0;
                    self.screens[self.current_screen].spirits[i].dy = 0;
                }
            }

            let ox0 = (sx >> 2) as usize;
            let oy0 = (sy >> 2) as usize;
            self.draw_world_object(ox0, oy0);
            if (sx & 3) != 0 && ox0 + 1 < 32 {
                self.draw_world_object(ox0 + 1, oy0);
            }
            if (sy & 3) != 0 && oy0 + 1 < 32 {
                self.draw_world_object(ox0, oy0 + 1);
            }

            let dx = self.screens[self.current_screen].spirits[i].dx;
            let dy = self.screens[self.current_screen].spirits[i].dy;
            let nx = (sx as i16 + dx as i16).clamp(0, 124) as u8;
            let ny = (sy as i16 + dy as i16).clamp(0, 124) as u8;
            self.screens[self.current_screen].spirits[i].xpos = nx;
            self.screens[self.current_screen].spirits[i].ypos = ny;
            if (nx & 3) == 0 && (ny & 3) == 0 {
                self.screens[self.current_screen].spirits[i].frame =
                    self.screens[self.current_screen].spirits[i].frame.wrapping_add(1);
                let gx = (nx >> 2) as usize;
                let gy = (ny >> 2) as usize;
                if self.get_obj(gx, gy) == r2_obj::CAGE {
                    self.set_obj(gx, gy, r2_obj::DIAMOND);
                    self.screens[self.current_screen].spirits[i].active = false;
                    self.add_score(500);
                    if self.sound_on {
                        audio.sound(0x13, 1, 210, 2);
                    }
                    self.draw_world_object(gx, gy);
                    continue;
                }
            }

            let frame = (self.screens[self.current_screen].spirits[i].frame & 3) as usize;
            self.draw_playing_sprite_world(nx + 1, ny + 1, 0x0A + frame);
        }
        false
    }

    /// Screen A outdoor surface meteor shower (rows 0..15).
    fn update_meteors(&mut self, audio: &BbcAudio) -> bool {
        let rep_x = self.view_x.wrapping_add(15);
        let rep_y = self.view_y.wrapping_add(15);

        // Spawn a new meteor periodically on Screen A's sky
        if (self.main_loop_counter & 0x0F) == 0 {
            if let Some(slot) = self.meteors.iter().position(|m| !m.active) {
                let col = (self.next_rand() % 28 + 2) * 4;
                self.meteors[slot] = Meteor {
                    active: true,
                    xpos: col,
                    ypos: 0,
                };
            }
        }

        for i in 0..self.meteors.len() {
            if !self.meteors[i].active {
                continue;
            }
            let mx = self.meteors[i].xpos;
            let my = self.meteors[i].ypos;
            self.draw_world_object((mx >> 2) as usize, (my >> 2) as usize);

            let ny = my.saturating_add(1);
            let gy = (ny >> 2) as usize;
            let gx = (mx >> 2) as usize;
            if gy >= 15 || !r2_obj::is_empty(self.get_obj(gx, gy)) {
                self.meteors[i].active = false;
                continue;
            }
            self.meteors[i].ypos = ny;
            self.draw_playing_sprite_world(mx + 1, ny, 0x0E);

            if (mx as i16 - rep_x as i16).abs() <= 2 && (ny as i16 - rep_y as i16).abs() <= 2 {
                self.begin_kill_repton(audio);
                return true;
            }
        }
        false
    }

    // -------------------------------------------------------------------------
    // Authentic BBC MODE 5 Rendering
    // -------------------------------------------------------------------------

    #[inline]
    fn world_to_screen(&self, tx: u8, ty: u8) -> (isize, isize) {
        (
            (tx.wrapping_sub(self.view_x) as i8) as isize,
            (ty.wrapping_sub(self.view_y) as i8) as isize,
        )
    }

    fn draw_screen_cell(&mut self, col: usize, row: usize, tx: u8, ty: u8) {
        let obj = if tx >= 128 || ty >= 128 {
            r2_obj::WALL_FIRST
        } else {
            self.get_obj((tx >> 2) as usize, (ty >> 2) as usize)
        };
        let cell = lookup_subtile_bytes(obj, (tx & 3) as usize, (ty & 3) as usize);
        self.screen.draw_raw_cell(col, row, &cell);
    }

    fn draw_world_object(&mut self, ox: usize, oy: usize) {
        let tx0 = (ox * 4) as u8;
        let ty0 = (oy * 4) as u8;
        for dy in 0..4u8 {
            for dx in 0..4u8 {
                let tx = tx0.wrapping_add(dx);
                let ty = ty0.wrapping_add(dy);
                let (sx, sy) = self.world_to_screen(tx, ty);
                if (0..32).contains(&sx) && (0..32).contains(&sy) {
                    self.draw_screen_cell(sx as usize, sy as usize, tx, ty);
                }
            }
        }
    }

    fn draw_playing_sprite_at(&mut self, sx: isize, sy: isize, sprite_idx: usize) {
        let size = PLAYING_SPRITES[sprite_idx.min(PLAYING_SPRITES.len() - 1)].1 as isize;
        for py in 0..size {
            let cy = sy + py;
            if !(0..32).contains(&cy) {
                continue;
            }
            for px in 0..size {
                let cx = sx + px;
                if !(0..32).contains(&cx) {
                    continue;
                }
                let cell = playing_sprite_cell(sprite_idx, px as usize, py as usize);
                self.screen.draw_raw_cell(cx as usize, cy as usize, &cell);
            }
        }
    }

    fn draw_playing_sprite_world(&mut self, tx: u8, ty: u8, sprite_idx: usize) {
        let (sx, sy) = self.world_to_screen(tx, ty);
        self.draw_playing_sprite_at(sx, sy, sprite_idx);
    }

    fn draw_repton(&mut self) {
        let size = PLAYING_SPRITES[self.repton_sprite.min(30)].1 as isize;
        let offset = if size == 2 { 15 } else { 14 };
        self.draw_playing_sprite_at(offset, offset, self.repton_sprite);
    }

    pub fn redraw_viewport(&mut self) {
        for row in 0..32usize {
            let ty = self.view_y.wrapping_add(row as u8);
            for col in 0..32usize {
                let tx = self.view_x.wrapping_add(col as u8);
                self.draw_screen_cell(col, row, tx, ty);
            }
        }
        let spirits = self.screens[self.current_screen].spirits.clone();
        for s in spirits {
            if s.active {
                self.draw_playing_sprite_world(
                    s.xpos + 1,
                    s.ypos + 1,
                    0x0A + ((s.frame & 3) as usize),
                );
            }
        }
        let monsters = self.screens[self.current_screen].monsters.clone();
        for m in monsters {
            if m.active {
                let sp = if m.wait_counter < 64 { 0x09 } else { 0x10 };
                self.draw_playing_sprite_world(m.xpos, m.ypos, sp);
            }
        }
        self.draw_repton();
    }

    pub fn render_status_screen(&mut self) {
        self.recompute_global_counters();
        self.screen.clear();
        self.screen.reset_default_palette();
        self.screen.draw_repton_logo_shifted(1, 1);
        // Crisp yellow "2" in cols 30..=31 (completely clear of "N" in cols 26..=29)
        // High nibble bits 3..0 = 4 pixels across each cell (0x70 = right 3 px of col 30, 0xF0 = all 4 px of col 31)
        const TWO_R1_L: [u8; 8] = [0x70, 0x70, 0x70, 0x70, 0x00, 0x00, 0x00, 0x00];
        const TWO_R1_R: [u8; 8] = [0xE0, 0xF0, 0xF0, 0xF0, 0x30, 0x30, 0x30, 0x30];
        const TWO_R2_L: [u8; 8] = [0x00; 8];
        const TWO_R2_R: [u8; 8] = [0x30; 8];
        const TWO_R3_L: [u8; 8] = [0x00, 0x00, 0x70, 0x70, 0x70, 0x70, 0x60, 0x60];
        const TWO_R3_R: [u8; 8] = [0x30, 0x30, 0xF0, 0xF0, 0xF0, 0xE0, 0x00, 0x00];
        const TWO_R4_L: [u8; 8] = [0x60; 8];
        const TWO_R4_R: [u8; 8] = [0x00; 8];
        const TWO_R5_L: [u8; 8] = [0x60, 0x60, 0x60, 0x60, 0x70, 0x70, 0x70, 0x70];
        const TWO_R5_R: [u8; 8] = [0x00, 0x00, 0x00, 0x00, 0xF0, 0xF0, 0xF0, 0xF0];
        self.screen.draw_raw_cell(30, 1, &TWO_R1_L);
        self.screen.draw_raw_cell(31, 1, &TWO_R1_R);
        self.screen.draw_raw_cell(30, 2, &TWO_R2_L);
        self.screen.draw_raw_cell(31, 2, &TWO_R2_R);
        self.screen.draw_raw_cell(30, 3, &TWO_R3_L);
        self.screen.draw_raw_cell(31, 3, &TWO_R3_R);
        self.screen.draw_raw_cell(30, 4, &TWO_R4_L);
        self.screen.draw_raw_cell(31, 4, &TWO_R4_R);
        self.screen.draw_raw_cell(30, 5, &TWO_R5_L);
        self.screen.draw_raw_cell(31, 5, &TWO_R5_R);

        self.screen.colour_mask = 0xF0;
        self.screen.write_str(5, 8, "REPTON 2 - WORLD QUEST");

        self.screen.colour_mask = 0xFF;
        self.screen.write_str(4, 10, &format!("Score      : {}", self.score));
        self.screen.write_str(4, 12, &format!("Lives      : {}", (self.lives + 1).max(0)));
        self.screen.write_str(4, 14, &format!("Screen     : {} (of 16)", self.current_screen_letter()));

        self.screen.colour_mask = 0xF0;
        self.screen.write_str(4, 17, "REMAINING ACROSS WORLD:");
        self.screen.colour_mask = 0x0F;
        self.screen.write_str(4, 19, &format!("Diamonds     : {}", self.counters.diamonds));
        self.screen.write_str(4, 21, &format!("Earth        : {}", self.counters.earth));
        self.screen.write_str(4, 23, &format!("Monsters     : {}", self.counters.monsters));
        self.screen.write_str(4, 25, &format!("Puzzle Pieces: {}", self.counters.puzzle_pieces));
        self.screen.write_str(4, 27, &format!("Transporters : {}", self.counters.transporters));

        self.screen.colour_mask = 0xFF;
        if self.save_flash > 0 {
            self.screen.write_str(7, 29, "World Saved to Disk!");
        } else {
            self.screen.write_str(2, 29, "SPACE:Play  M:Map  F4:Save");
        }
        self.screen.colour_mask = 0x0F;
        self.screen.write_str(2, 31, "ESC:Kill   R:New World");
    }

    pub fn render_minimap(&mut self, screen_idx: usize) {
        // MODE 5 mini-map palette: 0=Black, 1=Red (0x0F), 2=Yellow (0xF0), 3=Cyan (0xFF)
        self.screen.clear();
        self.screen.set_minimap_palette();
        let tiles = self.screens[screen_idx].tiles;
        let is_wall_at = |x: isize, y: isize| -> bool {
            if !(0..32).contains(&x) || !(0..32).contains(&y) {
                true
            } else {
                r2_obj::is_wall(tiles[(y as usize) * 32 + (x as usize)])
            }
        };

        // Crisp 4×8 MODE 5 mini-map icons (no garbled text glyphs!)
        const ICON_TRANSPORTER: [u8; 8] = [0x66, 0x99, 0xF0, 0xFF, 0xFF, 0xF0, 0x99, 0x66];
        const ICON_SKULL: [u8; 8] = [0x60, 0xF0, 0x90, 0xF0, 0x60, 0x60, 0x50, 0x00];
        const ICON_CAGE: [u8; 8] = [0xF0, 0x99, 0x99, 0xF0, 0x99, 0x99, 0xF0, 0x00];
        const ICON_PUZZLE: [u8; 8] = [0x60, 0xF0, 0xF0, 0x66, 0x66, 0xF0, 0xF0, 0x00];
        const ICON_FINISH: [u8; 8] = [0x66, 0xFF, 0xFF, 0xF0, 0xF0, 0xFF, 0xFF, 0x66];
        const ICON_STATUS: [u8; 8] = [0x66, 0x90, 0x80, 0x66, 0x10, 0x90, 0x66, 0x00];

        for y in 0..32usize {
            for x in 0..32usize {
                let obj = tiles[y * 32 + x];
                if r2_obj::is_empty(obj) {
                    continue;
                }
                if r2_obj::is_wall(obj) {
                    // Authentic Repton-style red brick interior with bright yellow exposed borders
                    let mut cell: [u8; 8] = [0x00, 0x0D, 0x0D, 0x00, 0x07, 0x07, 0x07, 0x00];
                    let ix = x as isize;
                    let iy = y as isize;
                    if !is_wall_at(ix, iy - 1) {
                        cell[0] = 0xF0;
                    }
                    if !is_wall_at(ix, iy + 1) {
                        cell[7] = 0xF0;
                    }
                    if !is_wall_at(ix - 1, iy) {
                        for b in cell.iter_mut() {
                            *b = (*b & 0x77) | 0x80;
                        }
                    }
                    if !is_wall_at(ix + 1, iy) {
                        for b in cell.iter_mut() {
                            *b = (*b & 0xEE) | 0x10;
                        }
                    }
                    self.screen.draw_raw_cell(x, y, &cell);
                    continue;
                }
                match obj {
                    r2_obj::EARTH_1 => self.screen.draw_tile(x, y, 0x24),
                    r2_obj::EARTH_2 | r2_obj::EARTH_3 => self.screen.draw_tile(x, y, 0x25),
                    r2_obj::DIAMOND => self.screen.draw_tile(x, y, 0xC3),
                    r2_obj::SAFE => self.screen.draw_tile(x, y, 0xBD),
                    r2_obj::KEY => self.screen.draw_tile(x, y, 0xBE),
                    r2_obj::EGG => self.screen.draw_tile(x, y, 0xBF),
                    r2_obj::ROCK => self.screen.draw_tile(x, y, 0xC0),
                    r2_obj::TRANSPORTER => self.screen.draw_raw_cell(x, y, &ICON_TRANSPORTER),
                    r2_obj::SKULL => self.screen.draw_raw_cell(x, y, &ICON_SKULL),
                    r2_obj::CAGE => self.screen.draw_raw_cell(x, y, &ICON_CAGE),
                    r2_obj::SPIRIT_OR_FINISH => self.screen.draw_raw_cell(x, y, &ICON_FINISH),
                    r2_obj::STATUS_TRIGGER => self.screen.draw_raw_cell(x, y, &ICON_STATUS),
                    t if r2_obj::is_puzzle(t) => self.screen.draw_raw_cell(x, y, &ICON_PUZZLE),
                    _ => {}
                }
            }
        }
        if screen_idx == self.current_screen {
            let (rx, ry) = self.repton_map_pos();
            self.screen.draw_minimap_marker(rx, ry, true);
        }
    }

    fn render_completed_screen(&mut self) {
        self.screen.clear();
        self.screen.reset_default_palette();
        self.screen.draw_finished_banner();
        self.screen.colour_mask = 0xF0;
        self.screen.write_str(3, 15, "REPTON 2 IS ENDED!");
        self.screen.colour_mask = 0xFF;
        self.screen.write_str(3, 18, &format!("Final Score : {}", self.score));
        self.screen.colour_mask = 0x0F;
        self.screen.write_str(6, 26, "Press SPACE for New World");
    }

    // -------------------------------------------------------------------------
    // Full 16-Screen World Save / Load Persistence
    // -------------------------------------------------------------------------

    pub fn serialize_world(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(17_000);
        out.extend_from_slice(b"R2W1"); // magic + version 1
        out.push(self.current_screen as u8);
        out.push(self.respawn_screen as u8);
        out.push(self.respawn_x as u8);
        out.push(self.respawn_y as u8);
        out.push(self.view_x);
        out.push(self.view_y);
        out.extend_from_slice(&self.score.to_le_bytes());
        out.extend_from_slice(&self.hi_score.to_le_bytes());
        out.extend_from_slice(&self.lives.to_le_bytes());
        for tr in &self.transporters {
            out.push(u8::from(tr.used));
        }
        for pz in &self.puzzle_pieces {
            out.push(u8::from(pz.collected));
        }
        for scr in &self.screens {
            out.push(u8::from(scr.visited));
            out.extend_from_slice(&scr.tiles);
        }
        out
    }

    pub fn deserialize_world(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        let expected = 4 + 6 + 12 + NUM_TRANSPORTERS + NUM_PUZZLE_PIECES + NUM_SCREENS * 1025;
        if bytes.len() != expected || &bytes[0..4] != b"R2W1" {
            return Err("Invalid Repton 2 savegame");
        }
        let mut p = 4usize;
        self.current_screen = (bytes[p] as usize).min(NUM_SCREENS - 1);
        self.respawn_screen = (bytes[p + 1] as usize).min(NUM_SCREENS - 1);
        self.respawn_x = (bytes[p + 2] as usize).min(31);
        self.respawn_y = (bytes[p + 3] as usize).min(31);
        self.view_x = bytes[p + 4];
        self.view_y = bytes[p + 5];
        p += 6;
        self.score = u32::from_le_bytes(bytes[p..p + 4].try_into().unwrap());
        self.hi_score = u32::from_le_bytes(bytes[p + 4..p + 8].try_into().unwrap());
        self.lives = i32::from_le_bytes(bytes[p + 8..p + 12].try_into().unwrap());
        p += 12;
        for tr in self.transporters.iter_mut() {
            tr.used = bytes[p] != 0;
            p += 1;
        }
        for pz in self.puzzle_pieces.iter_mut() {
            pz.collected = bytes[p] != 0;
            p += 1;
        }
        for scr in self.screens.iter_mut() {
            scr.visited = bytes[p] != 0;
            p += 1;
            scr.tiles.copy_from_slice(&bytes[p..p + 1024]);
            p += 1024;
        }
        self.recompute_global_counters();
        self.update_guardian_skulls();
        Ok(())
    }

    pub fn save_world_to_disk(&self) -> Result<(), String> {
        let Some(path) = save_path() else {
            return Err("No save path".to_string());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, self.serialize_world()).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    pub fn load_world_from_disk(&mut self) -> Result<(), String> {
        let Some(path) = save_path() else {
            return Err("No save path".to_string());
        };
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        self.deserialize_world(&bytes).map_err(|e| e.to_string())
    }
}

fn save_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    #[cfg(target_os = "macos")]
    {
        Some(
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("BBC Repton 2")
                .join("savegame.bin"),
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        Some(
            PathBuf::from(home)
                .join(".config")
                .join("bbc_repton2")
                .join("savegame.bin"),
        )
    }
}

fn spirit_can_enter(tiles: &[u8; 1024], x: isize, y: isize) -> bool {
    if !(0..32).contains(&x) || !(0..32).contains(&y) {
        return false;
    }
    let obj = tiles[(y as usize) * 32 + (x as usize)];
    r2_obj::is_passable_by_spirit(obj) || obj == r2_obj::CAGE
}

fn initial_spirit_dir(tiles: &[u8; 1024], x: usize, y: usize) -> SpiritDir {
    let x = x as isize;
    let y = y as isize;
    if !spirit_can_enter(tiles, x - 1, y) && spirit_can_enter(tiles, x, y - 1) {
        SpiritDir::North
    } else if !spirit_can_enter(tiles, x, y + 1) && spirit_can_enter(tiles, x - 1, y) {
        SpiritDir::West
    } else if !spirit_can_enter(tiles, x, y - 1) && spirit_can_enter(tiles, x + 1, y) {
        SpiritDir::East
    } else if !spirit_can_enter(tiles, x + 1, y) && spirit_can_enter(tiles, x, y + 1) {
        SpiritDir::South
    } else {
        SpiritDir::North
    }
}

fn choose_spirit_step(tiles: &[u8; 1024], x: usize, y: usize, dir: SpiritDir) -> Option<SpiritDir> {
    let x = x as isize;
    let y = y as isize;
    for cand in [dir.left(), dir, dir.right(), dir.right().right()] {
        let (dx, dy) = cand.delta();
        if spirit_can_enter(tiles, x + dx as isize, y + dy as isize) {
            return Some(cand);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repton2_world_loads_all_16_screens_64_transporters_42_puzzles() {
        let g = Repton2Game::build_fresh_world();
        assert_eq!(g.screens.len(), 16);
        assert_eq!(g.counters.puzzle_pieces, 42);
        assert_eq!(g.counters.transporters, 64);
        assert!(g.counters.diamonds > 100);
        assert!(g.counters.earth > 1000);
        assert!(g.counters.monsters > 0);
        assert_eq!(g.screens[0].tiles[3 * 32 + 28], r2_obj::SPIRIT_OR_FINISH);
        assert_eq!(g.screens[0].tiles[3 * 32 + 24], r2_obj::STATUS_TRIGGER);
    }

    #[test]
    fn repton2_cross_screen_transporter_persists_state() {
        let mut g = Repton2Game::build_fresh_world();
        let audio = BbcAudio::silent_for_test();
        let tr = g.transporters[0];
        assert_eq!(tr.src_screen, 0);
        // Modify a cell on Screen A before teleporting
        g.screens[0].tiles[10 * 32 + 10] = r2_obj::EMPTY;
        g.use_transporter(tr.src_x as usize, tr.src_y as usize, &audio);
        assert_eq!(g.current_screen, tr.dst_screen as usize);
        assert!(g.transporters[0].used);
        assert_eq!(g.counters.transporters, 63);
        assert_eq!(g.screens[0].tiles[10 * 32 + 10], r2_obj::EMPTY);
    }

    #[test]
    fn repton2_puzzle_piece_assembles_on_screen_a_and_unlocks_skulls() {
        let mut g = Repton2Game::build_fresh_world();
        let audio = BbcAudio::silent_for_test();
        g.collect_puzzle_piece(0, &audio);
        assert_eq!(g.counters.puzzle_pieces, 41);
        let dx = g.puzzle_pieces[0].dst_x as usize;
        let dy = g.puzzle_pieces[0].dst_y as usize;
        assert_eq!(g.screens[0].tiles[dy * 32 + dx], r2_obj::FIRST_PUZZLE);

        // Collect pieces 1..41 -> remaining == 1 -> Guardian Puzzle Skulls unlock!
        for i in 1..41 {
            g.collect_puzzle_piece(i, &audio);
        }
        assert_eq!(g.counters.puzzle_pieces, 1);
        for (sx, sy) in SKULLS_PUZZLES {
            assert_eq!(g.screens[0].tiles[sy * 32 + sx], r2_obj::EMPTY);
        }
    }

    #[test]
    fn repton2_save_and_load_roundtrips_all_16_screens() {
        let mut g = Repton2Game::build_fresh_world();
        let audio = BbcAudio::silent_for_test();
        g.collect_puzzle_piece(5, &audio);
        g.score = 12345;
        g.screens[3].tiles[12 * 32 + 14] = r2_obj::EMPTY;
        let blob = g.serialize_world();

        let mut g2 = Repton2Game::build_fresh_world();
        g2.deserialize_world(&blob).expect("deserialize");
        assert_eq!(g2.score, 12345);
        assert!(g2.puzzle_pieces[5].collected);
        assert_eq!(g2.screens[3].tiles[12 * 32 + 14], r2_obj::EMPTY);
        assert_eq!(g2.counters.puzzle_pieces, 41);
    }
}
