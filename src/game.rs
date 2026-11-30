//! Complete BBC Micro Repton (1985, Tim Tyler / Superior Software) game engine.
//!
//! Faithfully implements all 12 screens (A–L), 5-bit map decompression, smooth 4-step
//! tile scrolling, rock/egg falling & rolling physics, egg hatching & monster AI,
//! keys & safes, diamonds & earth scoring, 6000 countdown timer with <300 warning flash,
//! death explosion sequence, dissolve transitions, mini-map (Screens A–H), password entry,
//! high score entry & table, completion screen, intro fanfare, and 3-channel in-game music.

use crate::assets::{
    ENCODED_MAPS, INTRO_MUSIC_CH1, INTRO_MUSIC_CH2, INTRO_MUSIC_CH3, MAIN_MUSIC_CH1,
    MAIN_MUSIC_CH2, MAIN_MUSIC_CH3, MINIMAP_CHARS, OBJECT_TILES, PASSWORDS,
    REPTON_MOVING_LEFT_SPRITES, REPTON_MOVING_RIGHT_SPRITES, REPTON_POSE_OFFSETS,
    REPTON_STANDING_IDLE_SPRITES, SCREEN_COLOURS, SPRITE_OFFSET_CRACKED_EGG, SPRITE_OFFSET_EGG,
    SPRITE_OFFSET_MONSTER_LEFT, SPRITE_OFFSET_MONSTER_RIGHT, SPRITE_OFFSET_MONSTER_STANDING,
    SPRITE_OFFSET_ROCK,
};
use crate::audio::BbcAudio;
use crate::game_r3::R3State;
use crate::key_strip::{StripAction, StripState};
use crate::pad::PadStyle;
use crate::progress::ProgressData;
use crate::repton3::{load_all_packs, GamePack, PackCollection};
use crate::video::BbcScreen;

// Object IDs (0x00..=0x1F)
const OBJ_TL_ROUND_BRICK: u8 = 0x00;
const OBJ_TR_ROUND_BRICK: u8 = 0x01;
const OBJ_TL_ROUND_SOLID: u8 = 0x09;
const OBJ_TR_ROUND_SOLID: u8 = 0x0A;
const OBJ_HORIZ_OVALS: u8 = 0x15;
const OBJ_OFFSCREEN_SOLID: u8 = 0x16;
const OBJ_SAFE: u8 = 0x17;
const OBJ_EARTH_1: u8 = 0x18;
const OBJ_EARTH_3: u8 = 0x1A;
const OBJ_KEY: u8 = 0x1B;
const OBJ_EGG: u8 = 0x1C;
const OBJ_ROCK: u8 = 0x1D;
const OBJ_DIAMOND: u8 = 0x1E;
const OBJ_EMPTY: u8 = 0x1F;
const OBJ_REPTON_MARKER: u8 = 0xFF;

const OFFSCREEN_TILE: u8 = 0x15;

#[derive(Clone, Copy, Default)]
pub struct InputState {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub space_pressed: bool,
    pub return_pressed: bool,
    pub escape_pressed: bool,
    pub map_pressed: bool,
    pub password_pressed: bool,
    pub restart_pressed: bool,
    pub sound_on_pressed: bool,
    pub sound_off_pressed: bool,
    pub music_on_pressed: bool,
    pub music_off_pressed: bool,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Monster {
    active: bool,
    xpos: u8, // 128x128 tile coords
    ypos: u8,
    dx: i8, // -1, 0, +1
    dy: i8,
    wait_counter: u8, // 0..64 cracked egg, 64..128 standing, >=128 chasing
}

#[derive(Clone)]
struct HighScoreEntry {
    score: u32,
    name: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DissolveTarget {
    Status,
    MiniMap,
    LevelDraw,
    HighScoreEntry,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Status,
    IntroMusic {
        note_idx: usize,
        wait_vsyncs: u8,
    },
    Dissolve {
        passes_left: u8,
        target: DissolveTarget,
    },
    LevelDraw {
        row: usize,
    },
    Playing,
    OutOfTime {
        wait_vsyncs: u8,
    },
    Dying {
        step: u8,
        wait_vsyncs: u8,
    },
    MiniMap,
    PasswordEntry,
    HighScoreEntry,
    HighScoreTable,
    Completed,
}

pub struct ReptonGame {
    pub screen: BbcScreen,
    pub mode: GameMode,

    // Level & player state
    pub level: usize,            // 0..12 (Screens A..L)
    pub started_on_level: usize, // level player started from (for completion message)
    pub lives: i32,              // 3 = 4 lives left (0-based like original)
    pub score: u32,
    pub hi_score: u32,
    pub time_left: u32,          // starts at 6000
    pub diamonds_left: u32,

    // Sound & music flags
    pub sound_on: bool,
    pub music_on: bool,

    // Map (32x32 objects)
    pub(crate) map: [u8; 1024],

    // Game packs (Repton 1 + Repton 3 built-in & external packs)
    pub packs: Vec<GamePack>,
    pub pack_idx: usize,
    pub browsing_pack_idx: usize,
    pub hovered_collection_tab: Option<PackCollection>,
    pub hovered_pack_tab: Option<usize>,
    pub(crate) r3: R3State,

    // Viewport top-left in 128x128 tile coordinates (wrapping u8 like 6502)
    pub(crate) view_x: u8,
    pub(crate) view_y: u8,

    // Repton movement & animation
    pub(crate) vert_dir: i8, // +1 = up, -1 = down, 0 = none
    pub(crate) horiz_dir: i8, // +1 = right, -1 = left, 0 = none
    pub(crate) repton_pose: usize,
    pub(crate) idle_counter: u8,
    pub(crate) main_loop_counter: u8,
    tick_divider: u8, // paces main loop to authentic BBC Micro speed (~25 Hz)

    // Monsters (up to 4 slots, matching original CMP #$18 step 6)
    pub(crate) monsters: [Monster; 4],

    // In-game music sequencer (clocked at 50 Hz VSYNC, note every 8th VSYNC)
    music_rate_cycle: u8,
    pub(crate) music_note_idx: u8,
    pub(crate) music_enabled: bool,
    map_return_to_play: bool,

    // Persistent progress (completed/unlocked levels & high scores) + Passwords screen state
    pub progress: ProgressData,
    pub selected_level: usize,
    pub hovered_password_row: Option<usize>,
    pub password_error: bool,
    levels_return_to_play: bool,
    nav_prev_up: bool,
    nav_prev_down: bool,
    nav_prev_left: bool,
    nav_prev_right: bool,

    // Text input buffer (for Password / High Score name, max 22 chars)
    pub text_buf: String,

    // High scores (8 entries)
    high_scores: Vec<HighScoreEntry>,
    restart_hides_hs: bool,

    // PRNG state
    rng: u32,
}

impl ReptonGame {
    pub fn new() -> Self {
        let progress = ProgressData::load();
        let high_scores: Vec<HighScoreEntry> = progress
            .high_scores
            .iter()
            .map(|(score, name)| HighScoreEntry {
                score: *score,
                name: name.clone(),
            })
            .collect();
        let hi_score = high_scores.first().map(|e| e.score).unwrap_or(8000);
        let selected_level = progress.first_uncompleted_unlocked();

        let packs = load_all_packs();
        let mut g = Self {
            screen: BbcScreen::new(),
            mode: GameMode::Status,
            level: 0,
            started_on_level: 0,
            lives: 3,
            score: 0,
            hi_score,
            time_left: 6000,
            diamonds_left: 0,
            sound_on: true,
            music_on: true,
            map: [OBJ_EMPTY; 1024],
            packs,
            pack_idx: 0,
            browsing_pack_idx: 0,
            hovered_collection_tab: None,
            hovered_pack_tab: None,
            r3: R3State::default(),
            view_x: 2,
            view_y: 2,
            vert_dir: 0,
            horiz_dir: 0,
            repton_pose: 10, // Standing
            idle_counter: 0,
            main_loop_counter: 0,
            tick_divider: 0,
            monsters: [Monster::default(); 4],
            music_rate_cycle: 0xFF,
            music_note_idx: 0xFF,
            music_enabled: false,
            map_return_to_play: false,
            progress,
            selected_level,
            hovered_password_row: None,
            password_error: false,
            levels_return_to_play: false,
            nav_prev_up: false,
            nav_prev_down: false,
            nav_prev_left: false,
            nav_prev_right: false,
            text_buf: String::new(),
            high_scores,
            restart_hides_hs: true,
            rng: 0x1985_BEEB,
        };
        g.load_level(0);
        g.reset_life_state();
        g.render_status_screen();
        g
    }

    pub fn current_pack_id(&self) -> &str {
        self.packs[self.pack_idx].id()
    }

    pub fn current_pack_name(&self) -> &str {
        self.packs[self.pack_idx].name()
    }

    pub fn current_num_levels(&self) -> usize {
        self.packs[self.pack_idx].num_levels()
    }

    pub fn browsing_pack(&self) -> &GamePack {
        &self.packs[self.browsing_pack_idx]
    }

    pub fn password_for_pack(&self, pack_idx: usize, lvl: usize) -> &str {
        match self.packs.get(pack_idx) {
            Some(GamePack::Repton3(p)) => p
                .levels
                .get(lvl)
                .map(|l| l.password.as_str())
                .unwrap_or("--------"),
            _ => PASSWORDS[lvl % 12],
        }
    }

    pub fn current_password(&self, lvl: usize) -> &str {
        self.password_for_pack(self.pack_idx, lvl)
    }

    /// Physical BBC colour (0..7) for the current level's walls.
    pub fn current_wall_colour(&self) -> u8 {
        match self.packs.get(self.pack_idx) {
            Some(GamePack::Repton3(p)) => p
                .levels
                .get(self.level)
                .map(|l| l.palette[1])
                .unwrap_or(1),
            _ => SCREEN_COLOURS[self.level % 12],
        }
    }

    pub fn is_text_entry(&self) -> bool {
        matches!(self.mode, GameMode::PasswordEntry | GameMode::HighScoreEntry)
    }

    pub fn is_new_game_unstarted(&self) -> bool {
        let initial_time = if self.is_repton3() {
            self.r3.time_limit
        } else {
            6000
        };
        self.lives == 3 && self.score == 0 && self.time_left == initial_time
    }

    pub fn map_objects(&self) -> &[u8; 1024] {
        &self.map
    }

    pub fn view_pos(&self) -> (u8, u8) {
        (self.view_x, self.view_y)
    }

    /// Repton's current `(x, y)` cell on the 32×32 object map (`0..32`).
    pub fn repton_map_pos(&self) -> (usize, usize) {
        let ox = (self.view_x.wrapping_add(15) >> 2) as usize;
        let oy = (self.view_y.wrapping_add(15) >> 2) as usize;
        (ox.min(31), oy.min(31))
    }

    pub fn repton_pose(&self) -> usize {
        self.repton_pose
    }

    pub fn main_loop_counter(&self) -> u8 {
        self.main_loop_counter
    }

    /// Returns active monsters as `(xpos, ypos, wait_counter)`.
    pub fn active_monsters(&self) -> Vec<(u8, u8, u8)> {
        if self.is_repton3() {
            self.r3
                .monsters
                .iter()
                .filter(|m| m.active)
                .map(|m| (m.xpos, m.ypos, m.wait_counter))
                .collect()
        } else {
            self.monsters
                .iter()
                .filter(|m| m.active)
                .map(|m| (m.xpos, m.ypos, m.wait_counter))
                .collect()
        }
    }

    /// Returns high score entries as `(score, name)`.
    pub fn high_scores_list(&self) -> Vec<(u32, &str)> {
        self.high_scores
            .iter()
            .map(|e| (e.score, e.name.as_str()))
            .collect()
    }

    pub fn is_flashing_white(&self) -> bool {
        self.screen.palette[0] == 7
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
            in_game: matches!(self.mode, GameMode::Playing),
            on_status: matches!(self.mode, GameMode::Status),
            can_password: matches!(self.mode, GameMode::Status | GameMode::Playing),
            on_password: matches!(self.mode, GameMode::PasswordEntry),
            can_map: self.is_repton3() || self.level < 8,
            on_map: matches!(self.mode, GameMode::MiniMap),
            controller_connected,
            use_controller,
            pad_style,
            fullscreen,
            hires,
        }
    }

    /// Handle a click or F-key press from the bottom function key strip.
    pub fn handle_strip_action(&mut self, action: StripAction, audio: &BbcAudio) {
        if self.mode == GameMode::HighScoreEntry {
            return;
        }
        if self.mode == GameMode::PasswordEntry {
            if action == StripAction::Password {
                self.close_password_screen();
            }
            return;
        }
        match action {
            StripAction::PlaySpace => match self.mode {
                GameMode::Status => self.start_or_resume_from_status(audio),
                GameMode::MiniMap => self.close_minimap(),
                GameMode::HighScoreTable => {
                    self.start_fresh_game(false);
                }
                GameMode::Completed => {
                    self.level = 0;
                    self.load_level(0);
                    self.reset_life_state();
                    self.render_status_screen();
                    self.mode = GameMode::Status;
                }
                _ => {}
            },
            StripAction::StatusReturn => {
                if self.mode == GameMode::Playing {
                    self.music_enabled = false;
                    audio.flush_all();
                    self.begin_dissolve(DissolveTarget::Status);
                }
            }
            StripAction::ShowMap => {
                if self.is_repton3() || self.level < 8 {
                    match self.mode {
                        GameMode::Status => {
                            self.map_return_to_play = false;
                            self.music_enabled = false;
                            audio.flush_all();
                            self.begin_dissolve(DissolveTarget::MiniMap);
                        }
                        GameMode::Playing => {
                            self.map_return_to_play = true;
                            self.music_enabled = false;
                            audio.flush_all();
                            self.begin_dissolve(DissolveTarget::MiniMap);
                        }
                        GameMode::MiniMap => self.close_minimap(),
                        _ => {}
                    }
                }
            }
            StripAction::Password => match self.mode {
                GameMode::Status => self.open_password_screen(false, audio),
                GameMode::Playing => self.open_password_screen(true, audio),
                _ => {}
            },
            StripAction::ToggleSound => {
                self.sound_on = !self.sound_on;
                if !self.sound_on {
                    audio.flush_all();
                }
                if self.mode == GameMode::Status {
                    self.update_status_sound_music();
                }
            }
            StripAction::ToggleMusic => {
                self.music_on = !self.music_on;
                if !self.music_on {
                    audio.flush_all();
                }
                if self.mode == GameMode::Status {
                    self.update_status_sound_music();
                }
            }
            StripAction::KillRepton => {
                if matches!(self.mode, GameMode::Playing) {
                    self.begin_kill_repton(audio);
                }
            }
            StripAction::Restart => {
                self.music_enabled = false;
                audio.flush_all();
                self.restart_game();
            }
            StripAction::ToggleController
            | StripAction::ToggleFullscreen
            | StripAction::ToggleHiRes
            | StripAction::Unused => {}
        }
    }

    /// Handle character typing during PasswordEntry or HighScoreEntry.
    pub fn push_text_char(&mut self, ch: char) {
        if !self.is_text_entry() {
            return;
        }
        let b = ch as u32;
        let allowed = (0x20..=0x3A).contains(&b)
            || (0x41..=0x5A).contains(&b)
            || (0x61..=0x7A).contains(&b);
        if allowed && self.text_buf.len() < 22 {
            self.text_buf.push(ch);
            self.password_error = false;
            self.redraw_text_input();
        }
    }

    pub fn backspace_text(&mut self) {
        if !self.is_text_entry() {
            return;
        }
        if self.text_buf.pop().is_some() {
            self.password_error = false;
            self.redraw_text_input();
        }
    }

    pub fn submit_text(&mut self, audio: &BbcAudio) {
        match self.mode {
            GameMode::PasswordEntry => {
                let entered = self.text_buf.trim();
                if entered.is_empty() {
                    self.launch_level(self.browsing_pack_idx, self.selected_level, audio);
                    return;
                }
                // Search currently browsed pack first, then all other packs
                let mut matched: Option<(usize, usize)> = None;
                for &pidx in std::iter::once(&self.browsing_pack_idx)
                    .chain((0..self.packs.len()).filter(|&i| i != self.browsing_pack_idx).collect::<Vec<_>>().iter())
                {
                    let n = self.packs[pidx].num_levels();
                    for lvl in 0..n {
                        if entered.eq_ignore_ascii_case(self.password_for_pack(pidx, lvl)) {
                            matched = Some((pidx, lvl));
                            break;
                        }
                    }
                    if matched.is_some() {
                        break;
                    }
                }
                if let Some((pidx, lvl)) = matched {
                    let pid = self.packs[pidx].id().to_string();
                    let n = self.packs[pidx].num_levels();
                    if self.progress.mark_unlocked_in(&pid, lvl, n) {
                        self.progress.save();
                    }
                    self.password_error = false;
                    self.launch_level(pidx, lvl, audio);
                } else {
                    self.password_error = true;
                    self.render_password_screen();
                }
            }
            GameMode::HighScoreEntry => {
                let name = if self.text_buf.trim().is_empty() {
                    "Repton Player".to_string()
                } else {
                    self.text_buf.clone()
                };
                // Replace lowest high score and sort descending
                if let Some((min_idx, _)) = self
                    .high_scores
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, e)| e.score)
                {
                    self.high_scores[min_idx] = HighScoreEntry {
                        score: self.score,
                        name,
                    };
                }
                self.high_scores.sort_by_key(|a| std::cmp::Reverse(a.score));
                self.progress.high_scores = self
                    .high_scores
                    .iter()
                    .map(|e| (e.score, e.name.clone()))
                    .collect();
                self.progress.save();
                self.render_high_score_table();
                self.mode = GameMode::HighScoreTable;
            }
            _ => {}
        }
    }

    fn redraw_text_input(&mut self) {
        match self.mode {
            GameMode::PasswordEntry => self.render_password_screen(),
            GameMode::HighScoreEntry => {
                self.screen.colour_mask = 0xF0;
                let padded = format!("{:<22}", self.text_buf);
                self.screen.write_str(3, 22, &padded[..22]);
            }
            _ => {}
        }
    }

    /// Advance the game by one 50 Hz BBC Micro VSYNC tick (20 ms).
    pub fn tick_vsync(&mut self, input: &InputState, audio: &BbcAudio) {
        // 1. VSYNC-driven in-game music (IRQ2V fires every VSYNC, plays chord every 8th VSYNC)
        if self.music_enabled && self.mode == GameMode::Playing {
            self.music_rate_cycle = self.music_rate_cycle.wrapping_add(1);
            if (self.music_rate_cycle & 0x07) == 0 {
                self.music_note_idx = self.music_note_idx.wrapping_add(1);
                if self.sound_on && self.music_on {
                    let i = self.music_note_idx as usize;
                    let n1 = MAIN_MUSIC_CH1[i];
                    let n2 = MAIN_MUSIC_CH2[i];
                    let n3 = MAIN_MUSIC_CH3[i];
                    if n1 != 0 {
                        audio.sound(0x11, 1, n1, 1);
                    }
                    if n2 != 0 {
                        audio.sound(0x12, 1, n2, 1);
                    }
                    if n3 != 0 {
                        audio.sound(0x13, 1, n3, 1);
                    }
                }
            }
        }

        // 2. Global sound/music/restart keys (when not entering text)
        if !self.is_text_entry() {
            if input.sound_off_pressed {
                self.sound_on = false;
                audio.flush_all();
                if self.mode == GameMode::Status {
                    self.update_status_sound_music();
                }
            }
            if input.sound_on_pressed {
                self.sound_on = true;
                if self.mode == GameMode::Status {
                    self.update_status_sound_music();
                }
            }
            if input.music_off_pressed {
                self.music_on = false;
                audio.flush_all();
                if self.mode == GameMode::Status {
                    self.update_status_sound_music();
                }
            }
            if input.music_on_pressed {
                self.music_on = true;
                if self.mode == GameMode::Status {
                    self.update_status_sound_music();
                }
            }
            if input.restart_pressed
                && matches!(
                    self.mode,
                    GameMode::Status
                        | GameMode::Playing
                        | GameMode::MiniMap
                        | GameMode::HighScoreTable
                        | GameMode::Completed
                )
            {
                self.music_enabled = false;
                audio.flush_all();
                self.restart_game();
                return;
            }
        }

        // 3. State machine
        match self.mode {
            GameMode::Status => {
                if input.password_pressed {
                    self.open_password_screen(false, audio);
                } else if input.map_pressed && (self.is_repton3() || self.level < 8) {
                    self.map_return_to_play = false;
                    self.begin_dissolve(DissolveTarget::MiniMap);
                } else if input.space_pressed {
                    self.start_or_resume_from_status(audio);
                }
            }

            GameMode::IntroMusic {
                note_idx,
                wait_vsyncs,
            } => {
                if wait_vsyncs > 0 {
                    self.mode = GameMode::IntroMusic {
                        note_idx,
                        wait_vsyncs: wait_vsyncs - 1,
                    };
                } else if note_idx < 52 {
                    if self.sound_on {
                        let n1 = INTRO_MUSIC_CH1[note_idx];
                        let n2 = INTRO_MUSIC_CH2[note_idx];
                        let n3 = INTRO_MUSIC_CH3[note_idx];
                        if n1 != 0 {
                            audio.sound(0x11, 1, n1, 1);
                        }
                        if n2 != 0 {
                            audio.sound(0x12, 1, n2, 1);
                        }
                        if n3 != 0 {
                            audio.sound(0x13, 1, n3, 1);
                        }
                    }
                    self.mode = GameMode::IntroMusic {
                        note_idx: note_idx + 1,
                        wait_vsyncs: 3, // 4 VSYNCs total = 80ms per chord
                    };
                } else {
                    self.begin_dissolve(DissolveTarget::LevelDraw);
                }
            }

            GameMode::Dissolve {
                passes_left,
                target,
            } => {
                if passes_left > 0 {
                    self.screen.dissolve_pass(&mut self.rng);
                    self.mode = GameMode::Dissolve {
                        passes_left: passes_left - 1,
                        target,
                    };
                } else {
                    self.screen.clear();
                    match target {
                        DissolveTarget::Status => {
                            self.render_status_screen();
                            self.mode = GameMode::Status;
                        }
                        DissolveTarget::MiniMap => {
                            self.render_minimap();
                            self.mode = GameMode::MiniMap;
                        }
                        DissolveTarget::LevelDraw => {
                            if self.is_repton3() {
                                self.apply_r3_level_palette();
                            } else {
                                self.screen.set_level_palette(SCREEN_COLOURS[self.level % 12]);
                            }
                            self.mode = GameMode::LevelDraw { row: 0 };
                        }
                        DissolveTarget::HighScoreEntry => {
                            self.render_high_score_entry();
                            self.mode = GameMode::HighScoreEntry;
                        }
                    }
                }
            }

            GameMode::LevelDraw { row } => {
                if row < 32 {
                    let tile_y = self.view_y.wrapping_add(row as u8);
                    if self.is_repton3() {
                        for col in 0..32usize {
                            let tile_x = self.view_x.wrapping_add(col as u8);
                            self.draw_r3_screen_cell(col, row, tile_x, tile_y);
                        }
                    } else {
                        for col in 0..32usize {
                            let tile_x = self.view_x.wrapping_add(col as u8);
                            let tile = self.lookup_tile(tile_x, tile_y);
                            self.screen.draw_tile(col, row, tile);
                        }
                    }
                    self.mode = GameMode::LevelDraw { row: row + 1 };
                } else {
                    // Draw active monsters & Repton and start in-game music
                    if self.is_repton3() {
                        self.draw_r3_all_entities();
                        self.draw_r3_repton();
                    } else {
                        self.draw_all_monsters();
                        self.draw_repton();
                    }
                    self.music_note_idx = 0xFF;
                    self.music_rate_cycle = 0xFF;
                    self.music_enabled = true;
                    self.tick_divider = 0;
                    self.mode = GameMode::Playing;
                }
            }

            GameMode::Playing => {
                if input.return_pressed {
                    self.music_enabled = false;
                    audio.flush_all();
                    self.begin_dissolve(DissolveTarget::Status);
                    return;
                }
                if input.map_pressed && (self.is_repton3() || self.level < 8) {
                    self.map_return_to_play = true;
                    self.music_enabled = false;
                    audio.flush_all();
                    self.begin_dissolve(DissolveTarget::MiniMap);
                    return;
                }
                if input.password_pressed {
                    self.open_password_screen(true, audio);
                    return;
                }
                if input.escape_pressed {
                    self.begin_kill_repton(audio);
                    return;
                }

                // Pace main game loop to authentic BBC Micro 2MHz speed (~25 ticks/sec)
                self.tick_divider ^= 1;
                if self.tick_divider == 0 {
                    if self.is_repton3() {
                        self.step_r3_gameplay(input, audio);
                    } else {
                        self.step_gameplay(input, audio);
                    }
                }
            }

            GameMode::OutOfTime { wait_vsyncs } => {
                if wait_vsyncs > 1 {
                    self.mode = GameMode::OutOfTime {
                        wait_vsyncs: wait_vsyncs - 1,
                    };
                } else {
                    self.begin_kill_repton(audio);
                }
            }

            GameMode::Dying { step, wait_vsyncs } => {
                if wait_vsyncs > 0 {
                    self.mode = GameMode::Dying {
                        step,
                        wait_vsyncs: wait_vsyncs - 1,
                    };
                } else {
                    match step {
                        0 => {
                            self.repton_pose = 15; // Small explosion
                            self.draw_repton();
                            self.mode = GameMode::Dying {
                                step: 1,
                                wait_vsyncs: 6, // 120ms
                            };
                        }
                        1 => {
                            self.repton_pose = 14; // Medium explosion
                            self.draw_repton();
                            self.mode = GameMode::Dying {
                                step: 2,
                                wait_vsyncs: 6,
                            };
                        }
                        2 => {
                            self.repton_pose = 13; // Big explosion
                            self.draw_repton();
                            self.mode = GameMode::Dying {
                                step: 3,
                                wait_vsyncs: 6,
                            };
                        }
                        3 => {
                            self.repton_pose = 14; // Medium explosion
                            self.draw_repton();
                            self.mode = GameMode::Dying {
                                step: 4,
                                wait_vsyncs: 6,
                            };
                        }
                        4 => {
                            self.repton_pose = 15; // Small explosion
                            self.draw_repton();
                            self.mode = GameMode::Dying {
                                step: 5,
                                wait_vsyncs: 6,
                            };
                        }
                        5 => {
                            self.screen.blank_sprite_4x4(14, 14);
                            self.mode = GameMode::Dying {
                                step: 6,
                                wait_vsyncs: 24, // 480ms
                            };
                        }
                        _ => {
                            // Clear Repton's cell (Repton 1) and decrement lives
                            if !self.is_repton3() {
                                self.check_repton_pickup(OBJ_EMPTY, audio);
                            }
                            self.lives -= 1;
                            if self.lives < 0 {
                                self.update_hi_score();
                                let lowest = self
                                    .high_scores
                                    .iter()
                                    .map(|e| e.score)
                                    .min()
                                    .unwrap_or(0);
                                if self.score >= lowest {
                                    self.begin_dissolve(DissolveTarget::HighScoreEntry);
                                } else {
                                    self.render_high_score_table();
                                    self.mode = GameMode::HighScoreTable;
                                }
                            } else {
                                self.reset_life_state();
                                self.begin_dissolve(DissolveTarget::Status);
                            }
                        }
                    }
                }
            }

            GameMode::MiniMap => {
                self.main_loop_counter = self.main_loop_counter.wrapping_add(1);
                let (rx, ry) = self.repton_map_pos();
                let blink = (self.main_loop_counter & 0x10) == 0;
                self.screen.draw_minimap_marker(rx, ry, blink);

                if input.return_pressed {
                    self.map_return_to_play = false;
                    self.render_status_screen();
                    self.mode = GameMode::Status;
                } else if input.space_pressed || input.map_pressed {
                    self.close_minimap();
                }
            }

            GameMode::PasswordEntry | GameMode::HighScoreEntry => {}

            GameMode::HighScoreTable => {
                if input.space_pressed {
                    self.start_fresh_game(false);
                }
            }

            GameMode::Completed => {
                if input.space_pressed {
                    self.level = 0;
                    self.load_level(0);
                    self.reset_life_state();
                    self.render_status_screen();
                    self.mode = GameMode::Status;
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Game lifecycle helpers
    // -------------------------------------------------------------------------

    fn start_or_resume_from_status(&mut self, audio: &BbcAudio) {
        if self.is_new_game_unstarted() {
            if self.sound_on {
                self.mode = GameMode::IntroMusic {
                    note_idx: 0,
                    wait_vsyncs: 0,
                };
            } else {
                self.begin_dissolve(DissolveTarget::LevelDraw);
            }
        } else {
            let _ = audio;
            self.begin_dissolve(DissolveTarget::LevelDraw);
        }
    }

    fn restart_game(&mut self) {
        self.restart_hides_hs = true;
        self.level = 0;
        self.started_on_level = 0;
        self.start_fresh_game(true);
    }

    fn start_fresh_game(&mut self, hide_hs: bool) {
        self.restart_hides_hs = hide_hs;
        self.lives = 3;
        self.score = 0;
        self.load_level(self.level);
        self.reset_life_state();
        self.render_status_screen();
        self.mode = GameMode::Status;
    }

    pub(crate) fn reset_life_state(&mut self) {
        if self.is_repton3() {
            self.reset_r3_life_state();
            return;
        }
        self.repton_pose = 10; // Standing
        self.main_loop_counter = 0;
        self.idle_counter = 0;
        self.time_left = 6000;
        self.view_x = 2;
        self.view_y = 2;
        self.vert_dir = 0;
        self.horiz_dir = 0;
        self.music_enabled = false;
    }

    pub(crate) fn load_level(&mut self, level: usize) {
        if self.is_repton3() {
            self.load_r3_level(level);
            return;
        }
        let lvl = level % 12;
        self.level = lvl;
        self.diamonds_left = 0;
        for i in 0..1024usize {
            let global_obj = lvl * 1024 + i;
            let bit0 = global_obj * 5;
            let mut obj = 0u8;
            for b in 0..5usize {
                let bit_pos = bit0 + b;
                let byte = ENCODED_MAPS[bit_pos >> 3];
                let bit = (byte >> (bit_pos & 7)) & 1;
                obj |= bit << b;
            }
            self.map[i] = obj;
            if obj == OBJ_DIAMOND || obj == OBJ_SAFE {
                self.diamonds_left += 1;
            }
        }
        self.monsters = [Monster::default(); 4];
    }

    pub(crate) fn begin_dissolve(&mut self, target: DissolveTarget) {
        self.music_enabled = false;
        if self.is_repton3() {
            self.apply_r3_level_palette();
        } else {
            self.screen.set_level_palette(SCREEN_COLOURS[self.level % 12]);
        }
        self.mode = GameMode::Dissolve {
            passes_left: 14,
            target,
        };
    }

    pub(crate) fn begin_kill_repton(&mut self, audio: &BbcAudio) {
        self.music_enabled = false;
        if self.sound_on {
            audio.sound(0x10, -15, 6, 2); // Crunch sound
        }
        self.screen.palette[0] = 0; // Restore black background if flashing
        self.mode = GameMode::Dying {
            step: 0,
            wait_vsyncs: 6, // 120ms before small explosion
        };
    }

    fn update_hi_score(&mut self) {
        if self.score > self.hi_score {
            self.hi_score = self.score;
        }
    }

    pub(crate) fn add_score(&mut self, pts: u32) {
        self.score = (self.score + pts).min(999_999);
        self.update_hi_score();
    }

    pub(crate) fn next_rand(&mut self) -> u8 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.rng >> 24) as u8
    }

    // -------------------------------------------------------------------------
    // Map & tile lookups
    // -------------------------------------------------------------------------

    #[inline]
    fn get_object(&self, x: usize, y: usize) -> u8 {
        if x >= 32 || y >= 32 {
            OBJ_OFFSCREEN_SOLID
        } else {
            self.map[y * 32 + x]
        }
    }

    #[inline]
    fn set_object(&mut self, x: usize, y: usize, val: u8) {
        if x < 32 && y < 32 {
            self.map[y * 32 + x] = val;
        }
    }

    /// Look up the tile ID at 128×128 tile coordinate `(tx, ty)` (`fn_lookup_screen_tile_for_xpos_ypos`).
    fn lookup_tile(&self, tx: u8, ty: u8) -> u8 {
        if tx >= 128 || ty >= 128 {
            return OFFSCREEN_TILE;
        }
        let ox = (tx >> 2) as usize;
        let oy = (ty >> 2) as usize;
        let obj = self.map[oy * 32 + ox];
        if obj >= 32 {
            return 0x73; // Blank tile (e.g. if Repton marker $FF)
        }
        let px = (tx & 3) as usize;
        let py = (ty & 3) as usize;
        OBJECT_TILES[(obj as usize) * 16 + py * 4 + px]
    }

    fn draw_repton(&mut self) {
        let offset = REPTON_POSE_OFFSETS[self.repton_pose & 15];
        self.screen.draw_sprite_4x4(14, 14, offset);
    }

    /// Convert world tile coords `(tx, ty)` to screen coords relative to `(view_x, view_y)`.
    #[inline]
    pub(crate) fn world_to_screen(&self, tx: u8, ty: u8) -> (isize, isize) {
        let sx = (tx.wrapping_sub(self.view_x) as i8) as isize;
        let sy = (ty.wrapping_sub(self.view_y) as i8) as isize;
        (sx, sy)
    }

    fn draw_world_sprite(&mut self, tx: u8, ty: u8, sprite_offset: usize) {
        let (sx, sy) = self.world_to_screen(tx, ty);
        self.screen.draw_sprite_4x4(sx, sy, sprite_offset);
    }

    fn blank_world_sprite(&mut self, tx: u8, ty: u8) {
        let (sx, sy) = self.world_to_screen(tx, ty);
        self.screen.blank_sprite_4x4(sx, sy);
    }

    fn draw_world_object_tiles(&mut self, ox: usize, oy: usize) {
        let tx0 = (ox * 4) as u8;
        let ty0 = (oy * 4) as u8;
        for dy in 0..4u8 {
            for dx in 0..4u8 {
                let tx = tx0.wrapping_add(dx);
                let ty = ty0.wrapping_add(dy);
                let (sx, sy) = self.world_to_screen(tx, ty);
                if (0..32).contains(&sx) && (0..32).contains(&sy) {
                    let tile = self.lookup_tile(tx, ty);
                    self.screen.draw_tile(sx as usize, sy as usize, tile);
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Core Gameplay Step (main_game_loop)
    // -------------------------------------------------------------------------

    fn step_gameplay(&mut self, input: &InputState, audio: &BbcAudio) {
        // 1. Only read new movement direction when aligned to a 4x4 object boundary
        if ((self.view_x.wrapping_add(2)) & 3) == 0 && ((self.view_y.wrapping_add(2)) & 3) == 0 {
            self.check_repton_movement_input(input);
        }

        // 2. Move Repton vertically or horizontally (1 tile = 1/4 square per tick)
        if self.vert_dir > 0 {
            self.move_repton_up();
        } else if self.vert_dir < 0 {
            self.move_repton_down();
        }

        if self.horiz_dir < 0 {
            self.move_repton_left();
        } else if self.horiz_dir > 0 {
            self.move_repton_right();
        }

        // 3. Update Repton animation pose
        if self.vert_dir != 0 {
            self.repton_pose = ((self.view_y >> 2) & 1) as usize;
        }
        if self.horiz_dir != 0 {
            let idx = ((self.view_x >> 1) & 7) as usize;
            self.repton_pose = if self.horiz_dir < 0 {
                REPTON_MOVING_LEFT_SPRITES[idx]
            } else {
                REPTON_MOVING_RIGHT_SPRITES[idx]
            };
        }

        // Idle animation after 127 ticks without movement
        if self.vert_dir != 0 || self.horiz_dir != 0 {
            self.idle_counter = 0;
        } else if self.idle_counter >= 128 {
            let idx = ((self.main_loop_counter >> 4) & 3) as usize;
            self.repton_pose = REPTON_STANDING_IDLE_SPRITES[idx];
            self.draw_repton();
        } else {
            self.idle_counter = self.idle_counter.wrapping_add(1);
        }

        // 4. Pick up diamonds/earth/keys and mark Repton's cell(s) with $FF for rock collision
        self.check_repton_pickup(OBJ_REPTON_MARKER, audio);

        // 5. Update falling/rolling rocks & eggs
        let died = self.update_rocks_and_eggs(audio);
        if died {
            return;
        }

        // 6. Clear Repton's cell(s) back to empty ($1F)
        self.check_repton_pickup(OBJ_EMPTY, audio);

        // 7. Check for screen completion (0 diamonds left & grid-aligned)
        if self.diamonds_left == 0
            && ((self.view_y.wrapping_add(2)) & 3) == 0
            && ((self.view_x.wrapping_add(2)) & 3) == 0
        {
            self.music_enabled = false;
            audio.flush_all();
            let completed_lvl = self.level;
            if self.progress.mark_completed(completed_lvl) {
                self.progress.save();
            }
            self.level += 1;
            if self.level >= 12 {
                self.render_completed_screen();
                self.mode = GameMode::Completed;
            } else {
                self.load_level(self.level);
                self.reset_life_state();
                self.begin_dissolve(DissolveTarget::Status);
            }
            return;
        }

        // 8. Update all monsters (cracking eggs, standing, chasing, collision with Repton/rocks)
        let died_monster = self.update_all_monsters(audio);
        if died_monster {
            return;
        }

        // 9. Decrement time remaining & check nearly-out-of-time warning
        if self.time_left > 0 {
            self.time_left -= 1;
            if self.time_left == 0 {
                self.music_enabled = false;
                audio.flush_all();
                self.screen.palette[0] = 0;
                self.screen.colour_mask = 0xF0;
                self.screen.write_str(9, 19, " Out of time. ");
                self.mode = GameMode::OutOfTime { wait_vsyncs: 80 }; // 1.6s
                return;
            }
        }

        if self.time_left < 300 {
            if (self.music_note_idx & 3) == 0 {
                self.screen.palette[0] = 7; // White flash
                if self.sound_on {
                    audio.sound(0x10, -15, 10, 1);
                }
            } else {
                self.screen.palette[0] = 0; // Black
            }
        } else {
            self.screen.palette[0] = 0;
        }

        self.main_loop_counter = self.main_loop_counter.wrapping_add(1);
    }

    fn check_repton_movement_input(&mut self, input: &InputState) {
        self.vert_dir = 0;
        self.horiz_dir = 0;

        // Check Up
        let up_x = (self.view_x.wrapping_add(14) >> 2) as usize;
        let up_y = (self.view_y.wrapping_add(13) >> 2) as usize;
        let up_obj = self.get_object(up_x, up_y);
        if up_obj >= OBJ_EARTH_1 && up_obj != OBJ_EGG && up_obj != OBJ_ROCK && input.up {
            self.vert_dir += 1;
        }

        // Check Down
        let dn_x = (self.view_x.wrapping_add(14) >> 2) as usize;
        let dn_y = (self.view_y.wrapping_add(18) >> 2) as usize;
        let dn_obj = self.get_object(dn_x, dn_y);
        if dn_obj >= OBJ_EARTH_1 && dn_obj != OBJ_EGG && dn_obj != OBJ_ROCK && input.down {
            self.vert_dir -= 1;
        }

        // Check Left / Right (pushing check happens in move_repton_left/right)
        if input.left {
            self.horiz_dir -= 1;
        }
        if input.right {
            self.horiz_dir += 1;
        }

        // Vertical takes priority over horizontal (exact match to original)
        if self.vert_dir != 0 {
            self.horiz_dir = 0;
        }
    }

    fn move_repton_down(&mut self) {
        self.screen.blank_sprite_4x4(14, 14);
        self.view_y = self.view_y.wrapping_add(1);
        self.screen.scroll(256);
        self.draw_repton();
        let bottom_ty = self.view_y.wrapping_add(31);
        for col in 0..32usize {
            let tx = self.view_x.wrapping_add(col as u8);
            let tile = self.lookup_tile(tx, bottom_ty);
            self.screen.draw_tile(col, 31, tile);
        }
    }

    fn move_repton_up(&mut self) {
        self.screen.blank_sprite_4x4(14, 14);
        self.view_y = self.view_y.wrapping_sub(1);
        self.screen.scroll(-256);
        self.draw_repton();
        let top_ty = self.view_y;
        for col in 0..32usize {
            let tx = self.view_x.wrapping_add(col as u8);
            let tile = self.lookup_tile(tx, top_ty);
            self.screen.draw_tile(col, 0, tile);
        }
    }

    fn move_repton_left(&mut self) {
        let p1_x = (self.view_x.wrapping_add(13) >> 2) as usize;
        let p1_y = (self.view_y.wrapping_add(14) >> 2) as usize;
        let p1_obj = self.get_object(p1_x, p1_y);

        if p1_obj < OBJ_EARTH_1 {
            return; // Solid wall/safe
        }
        if p1_obj == OBJ_EGG || p1_obj == OBJ_ROCK {
            // Check P2 (two objects to the left)
            let p2_x = (self.view_x.wrapping_add(9) >> 2) as usize;
            let p2_obj = self.get_object(p2_x, p1_y);
            if p2_obj != OBJ_EMPTY {
                return;
            }
            // Push rock or egg left
            self.set_object(p2_x, p1_y, p1_obj);
            self.set_object(p1_x, p1_y, OBJ_EMPTY);
            self.blank_world_sprite(self.view_x.wrapping_add(10), self.view_y.wrapping_add(14));
            let sprite = if p1_obj == OBJ_ROCK {
                SPRITE_OFFSET_ROCK
            } else {
                SPRITE_OFFSET_EGG
            };
            self.draw_world_sprite(
                self.view_x.wrapping_add(6),
                self.view_y.wrapping_add(14),
                sprite,
            );
        }

        self.screen.blank_sprite_4x4(14, 14);
        self.view_x = self.view_x.wrapping_sub(1);
        self.screen.scroll(-8);
        self.draw_repton();
        let left_tx = self.view_x;
        for row in 0..32usize {
            let ty = self.view_y.wrapping_add(row as u8);
            let tile = self.lookup_tile(left_tx, ty);
            self.screen.draw_tile(0, row, tile);
        }
    }

    fn move_repton_right(&mut self) {
        let p1_x = (self.view_x.wrapping_add(18) >> 2) as usize;
        let p1_y = (self.view_y.wrapping_add(14) >> 2) as usize;
        let p1_obj = self.get_object(p1_x, p1_y);

        if p1_obj < OBJ_EARTH_1 {
            return;
        }
        if p1_obj == OBJ_EGG || p1_obj == OBJ_ROCK {
            let p2_x = (self.view_x.wrapping_add(22) >> 2) as usize;
            let p2_obj = self.get_object(p2_x, p1_y);
            if p2_obj != OBJ_EMPTY {
                return;
            }
            self.set_object(p2_x, p1_y, p1_obj);
            self.set_object(p1_x, p1_y, OBJ_EMPTY);
            self.blank_world_sprite(self.view_x.wrapping_add(18), self.view_y.wrapping_add(14));
            let sprite = if p1_obj == OBJ_ROCK {
                SPRITE_OFFSET_ROCK
            } else {
                SPRITE_OFFSET_EGG
            };
            self.draw_world_sprite(
                self.view_x.wrapping_add(22),
                self.view_y.wrapping_add(14),
                sprite,
            );
        }

        self.screen.blank_sprite_4x4(14, 14);
        self.view_x = self.view_x.wrapping_add(1);
        self.screen.scroll(8);
        self.draw_repton();
        let right_tx = self.view_x.wrapping_add(31);
        for row in 0..32usize {
            let ty = self.view_y.wrapping_add(row as u8);
            let tile = self.lookup_tile(right_tx, ty);
            self.screen.draw_tile(31, row, tile);
        }
    }

    fn check_repton_pickup(&mut self, write_val: u8, audio: &BbcAudio) {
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
            if obj == OBJ_DIAMOND {
                if self.diamonds_left > 0 {
                    self.diamonds_left -= 1;
                }
                self.add_score(50);
                if self.sound_on {
                    audio.sound(0x13, 1, 200, 1);
                }
            }
            if (OBJ_EARTH_1..=OBJ_EARTH_3).contains(&obj) {
                self.add_score(1);
            }
            if obj == OBJ_KEY {
                self.unlock_all_safes();
            }
            self.map[oy * 32 + ox] = write_val;
        }
    }

    fn unlock_all_safes(&mut self) {
        for y in (0..32usize).rev() {
            for x in (0..32usize).rev() {
                if self.map[y * 32 + x] == OBJ_SAFE {
                    self.map[y * 32 + x] = OBJ_DIAMOND;
                    self.draw_world_object_tiles(x, y);
                }
            }
        }
    }

    // -------------------------------------------------------------------------
    // Rock & Egg falling / rolling physics
    // -------------------------------------------------------------------------

    fn play_drop_sound(&self, y: usize, audio: &BbcAudio) {
        if self.sound_on {
            let amp = (y as i16 / 4) - 15;
            audio.sound(0x10, amp.clamp(-15, -1), 4, 2);
        }
    }

    /// Move a falling or rolling rock/egg from `(src_x, src_y)` to `(dst_x, dst_y)`.
    /// Returns `true` if the falling object landed on Repton.
    fn move_falling_object(
        &mut self,
        src_x: usize,
        src_y: usize,
        dst_x: usize,
        dst_y: usize,
        obj: u8,
        audio: &BbcAudio,
    ) -> bool {
        self.map[src_y * 32 + src_x] = OBJ_EMPTY;
        self.map[dst_y * 32 + dst_x] = obj;
        self.play_drop_sound(src_y, audio);
        self.blank_world_sprite((src_x * 4) as u8, (src_y * 4) as u8);
        let sprite = if obj == OBJ_ROCK {
            SPRITE_OFFSET_ROCK
        } else {
            SPRITE_OFFSET_EGG
        };
        self.draw_world_sprite((dst_x * 4) as u8, (dst_y * 4) as u8, sprite);

        let under_dest = if dst_y + 1 < 32 {
            self.map[(dst_y + 1) * 32 + dst_x]
        } else {
            OBJ_OFFSCREEN_SOLID
        };
        if under_dest == OBJ_REPTON_MARKER {
            self.begin_kill_repton(audio);
            return true;
        }
        if obj == OBJ_EGG && under_dest != OBJ_EMPTY {
            self.crack_egg(dst_x, dst_y);
        }
        false
    }

    /// Returns true if Repton was killed by a falling/rolling rock or egg.
    fn update_rocks_and_eggs(&mut self, audio: &BbcAudio) -> bool {
        for y in (0..=30usize).rev() {
            for x in (0..=31usize).rev() {
                let obj = self.map[y * 32 + x];
                if obj != OBJ_EGG && obj != OBJ_ROCK {
                    continue;
                }

                let below = self.map[(y + 1) * 32 + x];
                if below == OBJ_EMPTY {
                    if self.move_falling_object(x, y, x, y + 1, obj, audio) {
                        return true;
                    }
                } else {
                    let (can_left, can_right) = match below {
                        OBJ_DIAMOND | OBJ_ROCK | OBJ_EGG | OBJ_HORIZ_OVALS => (true, true),
                        OBJ_TL_ROUND_BRICK | OBJ_TL_ROUND_SOLID => (true, false),
                        OBJ_TR_ROUND_BRICK | OBJ_TR_ROUND_SOLID => (false, true),
                        _ => (false, false),
                    };

                    if can_left
                        && x > 0
                        && self.map[y * 32 + (x - 1)] == OBJ_EMPTY
                        && self.map[(y + 1) * 32 + (x - 1)] == OBJ_EMPTY
                    {
                        if self.move_falling_object(x, y, x - 1, y + 1, obj, audio) {
                            return true;
                        }
                    } else if can_right
                        && x < 31
                        && self.map[y * 32 + (x + 1)] == OBJ_EMPTY
                        && self.map[(y + 1) * 32 + (x + 1)] == OBJ_EMPTY
                        && self.move_falling_object(x, y, x + 1, y + 1, obj, audio)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    // -------------------------------------------------------------------------
    // Monsters (Egg hatching, chasing, crushing, Repton collision)
    // -------------------------------------------------------------------------

    fn crack_egg(&mut self, ox: usize, oy: usize) {
        self.set_object(ox, oy, OBJ_EMPTY);
        for m in self.monsters.iter_mut() {
            if !m.active {
                m.active = true;
                m.xpos = (ox * 4) as u8;
                m.ypos = (oy * 4) as u8;
                m.dx = 0;
                m.dy = 0;
                m.wait_counter = 0;
                break;
            }
        }
    }

    fn draw_all_monsters(&mut self) {
        let monster_sprite = if (self.main_loop_counter & 0x08) != 0 {
            SPRITE_OFFSET_MONSTER_RIGHT
        } else {
            SPRITE_OFFSET_MONSTER_LEFT
        };
        let copy = self.monsters;
        for m in copy {
            if !m.active {
                continue;
            }
            let sprite = if m.wait_counter < 64 {
                SPRITE_OFFSET_CRACKED_EGG
            } else if m.wait_counter < 128 {
                SPRITE_OFFSET_MONSTER_STANDING
            } else {
                monster_sprite
            };
            self.draw_world_sprite(m.xpos, m.ypos, sprite);
        }
    }

    /// Returns true if a monster killed Repton.
    fn update_all_monsters(&mut self, audio: &BbcAudio) -> bool {
        let rep_x = self.view_x.wrapping_add(15);
        let rep_y = self.view_y.wrapping_add(15);

        for i in 0..4usize {
            if !self.monsters[i].active {
                continue;
            }

            // 1. Check monster-Repton overlap (`fn_check_monster_collision`)
            let mx = self.monsters[i].xpos;
            let my = self.monsters[i].ypos;
            if mx.wrapping_add(4) >= rep_x
                && my.wrapping_add(4) >= rep_y
                && rep_x.wrapping_add(2) >= mx
                && rep_y.wrapping_add(2) >= my
                && (mx as i16 - rep_x as i16).abs() <= 4
                && (my as i16 - rep_y as i16).abs() <= 4
            {
                self.begin_kill_repton(audio);
                return true;
            }

            // 2. Egg crack / standing countdown
            if self.monsters[i].wait_counter < 128 {
                self.monsters[i].wait_counter = self.monsters[i].wait_counter.saturating_add(3);
                let sprite = if self.monsters[i].wait_counter < 64 {
                    SPRITE_OFFSET_CRACKED_EGG
                } else {
                    SPRITE_OFFSET_MONSTER_STANDING
                };
                self.draw_world_sprite(mx, my, sprite);
                self.check_monster_crushed(i, audio);
                continue;
            }

            // 3. Decide new direction when aligned to 4x4 grid
            if (mx & 3) == 0 && (my & 3) == 0 {
                self.choose_monster_direction(i);
            }

            // 4. Blank old position, move 1 tile, draw new position
            self.blank_world_sprite(mx, my);
            let nx = (mx as i16 + self.monsters[i].dx as i16).clamp(0, 124) as u8;
            let ny = (my as i16 + self.monsters[i].dy as i16).clamp(0, 124) as u8;
            self.monsters[i].xpos = nx;
            self.monsters[i].ypos = ny;

            let sprite = if (self.main_loop_counter & 0x08) != 0 {
                SPRITE_OFFSET_MONSTER_RIGHT
            } else {
                SPRITE_OFFSET_MONSTER_LEFT
            };
            self.draw_world_sprite(nx, ny, sprite);

            // 5. Check if crushed by a rock
            self.check_monster_crushed(i, audio);
        }
        false
    }

    fn choose_monster_direction(&mut self, i: usize) {
        self.monsters[i].dx = 0;
        self.monsters[i].dy = 0;
        let mx = self.monsters[i].xpos;
        let my = self.monsters[i].ypos;
        let rep_x = self.view_x.wrapping_add(14);
        let rep_y = self.view_y.wrapping_add(14);

        let try_horiz = (self.next_rand() & 1) != 0 && mx != rep_x;
        if try_horiz {
            if rep_x < mx {
                // Try moving left
                let ox = (mx.wrapping_sub(1) >> 2) as usize;
                let oy = (my >> 2) as usize;
                if self.get_object(ox, oy) == OBJ_EMPTY {
                    self.monsters[i].dx = -1;
                }
            } else {
                // Try moving right
                let ox = (mx.wrapping_add(4) >> 2) as usize;
                let oy = (my >> 2) as usize;
                if self.get_object(ox, oy) == OBJ_EMPTY {
                    self.monsters[i].dx = 1;
                }
            }
        } else if rep_y >= my {
            // Try moving down
            let ox = (mx >> 2) as usize;
            let oy = (my.wrapping_add(4) >> 2) as usize;
            if self.get_object(ox, oy) == OBJ_EMPTY {
                self.monsters[i].dy = 1;
            }
        } else {
            // Try moving up
            let ox = (mx >> 2) as usize;
            let oy = (my.wrapping_sub(1) >> 2) as usize;
            if self.get_object(ox, oy) == OBJ_EMPTY {
                self.monsters[i].dy = -1;
            }
        }
    }

    fn check_monster_crushed(&mut self, i: usize, audio: &BbcAudio) {
        let mx = self.monsters[i].xpos;
        let my = self.monsters[i].ypos;
        let checks = [
            ((mx >> 2) as usize, (my >> 2) as usize),
            ((mx >> 2) as usize, (my.wrapping_add(3) >> 2) as usize),
            ((mx.wrapping_add(3) >> 2) as usize, (my >> 2) as usize),
            (
                (mx.wrapping_add(3) >> 2) as usize,
                (my.wrapping_add(3) >> 2) as usize,
            ),
        ];
        for (ox, oy) in checks {
            if self.get_object(ox, oy) == OBJ_ROCK {
                self.blank_world_sprite(mx, my);
                if self.sound_on {
                    audio.sound(0x10, 1, 1, 1);
                }
                self.draw_world_sprite((ox * 4) as u8, (oy * 4) as u8, SPRITE_OFFSET_ROCK);
                self.monsters[i].active = false;
                return;
            }
        }
    }

    // -------------------------------------------------------------------------
    // Screen Rendering (Status, Mini-Map, Password, High Scores, Completed)
    // -------------------------------------------------------------------------

    fn render_status_screen(&mut self) {
        self.update_hi_score();
        self.screen.clear();
        self.screen.reset_default_palette();
        self.screen.draw_repton_logo_shifted(1, 1);
        // Crisp yellow "+" in cols 30..=31 (completely clear of "N" in cols 26..=29)
        const PLUS_TOP: [u8; 8] = [0x00, 0x00, 0x00, 0x00, 0x10, 0x10, 0x10, 0x10];
        const PLUS_TOP_R: [u8; 8] = [0x00, 0x00, 0x00, 0x00, 0x80, 0x80, 0x80, 0x80];
        const PLUS_MID_L: [u8; 8] = [0x10, 0x10, 0x70, 0x70, 0x70, 0x70, 0x10, 0x10];
        const PLUS_MID_R: [u8; 8] = [0x80, 0x80, 0xE0, 0xE0, 0xE0, 0xE0, 0x80, 0x80];
        const PLUS_BOT: [u8; 8] = [0x10, 0x10, 0x10, 0x10, 0x00, 0x00, 0x00, 0x00];
        const PLUS_BOT_R: [u8; 8] = [0x80, 0x80, 0x80, 0x80, 0x00, 0x00, 0x00, 0x00];
        self.screen.draw_raw_cell(30, 2, &PLUS_TOP);
        self.screen.draw_raw_cell(31, 2, &PLUS_TOP_R);
        self.screen.draw_raw_cell(30, 3, &PLUS_MID_L);
        self.screen.draw_raw_cell(31, 3, &PLUS_MID_R);
        self.screen.draw_raw_cell(30, 4, &PLUS_BOT);
        self.screen.draw_raw_cell(31, 4, &PLUS_BOT_R);

        self.screen.colour_mask = 0xF0;
        let banner = if self.is_repton3() {
            format!("Repton Plus - {}", self.current_pack_name())
        } else {
            "Repton Plus - Repton 1".to_string()
        };
        let clamped: String = banner.chars().take(30).collect();
        let x0 = (32usize.saturating_sub(clamped.len())) / 2;
        self.screen.write_str(x0, 8, &clamped);
        self.screen.colour_mask = 0x0F;
        self.screen.write_bytes(11, 10, b"\x83Score :");
        self.screen.write_bytes(8, 12, b"Hi-score :");
        self.screen.write_bytes(12, 14, b"Time :");
        self.screen.write_bytes(11, 16, b"Lives :");
        self.screen.write_bytes(8, 18, b"Diamonds :");
        self.screen.write_bytes(10, 20, b"Screen :       \x83(M-Map)");
        self.screen.write_bytes(11, 22, b"Sound :       \x83(S/Q)");
        self.screen.write_bytes(11, 24, b"Music :       (D/W)");
        self.screen.write_bytes(8, 26, b"Password :");

        self.screen
            .write_bytes(2, 28, b"\x81Press\x82 ESCAPE\x81 to kill yourself");
        self.screen
            .write_bytes(2, 29, b"\x81Press\x82 RETURN\x81 to get back here");
        self.screen
            .write_bytes(2, 30, b"\x81Press\x82 SPACE \x81 to play game");

        if self.is_new_game_unstarted() {
            self.screen
                .write_bytes(2, 31, b"\x81Press \x82P \x81to enter password");
        } else {
            self.screen
                .write_bytes(2, 31, b"\x81Press \x82R \x81to restart    ");
        }

        // Values (in logical colour 3 = Green, matching original mask left after text_press_space?
        // Wait: in original, mask after text_press_space is $81 (Red), let's check: actually $81=Red,
        // wait: text_score sets $83 (Green) for labels, then text_press_space ends with $81 (Red)!
        // Let's use Yellow ($F0) or Green ($FF) — in original, score values are written with mask $0F (Red)
        // Wait: let's check line 5265: after text_press_space, mask is $0F (Red) so numbers are Red!
        self.screen.colour_mask = 0x0F;
        self.screen.write_number(19, 10, self.score);
        self.screen.write_number(19, 12, self.hi_score);
        self.screen.write_number(19, 14, self.time_left);
        self.screen.write_number(19, 16, (self.lives + 1).max(0) as u32);

        if self.diamonds_left >= 10 {
            self.screen.write_str(19, 18, "Plenty!");
        } else {
            self.screen.write_str(19, 18, &format!("{}", self.diamonds_left));
        }

        let screen_ch = (b'A' + (self.level as u8)) as char;
        self.screen.write_str(19, 20, &format!("{}", screen_ch));

        self.update_status_sound_music();
    }

    fn update_status_sound_music(&mut self) {
        self.screen.colour_mask = 0x0F;
        self.screen
            .write_str(19, 22, if self.sound_on { "On " } else { "Off" });
        self.screen
            .write_str(19, 24, if self.music_on { "On " } else { "Off" });
        let pw = self.current_password(self.level).to_string();
        let clamped: String = pw.chars().take(12).collect();
        self.screen.write_str(19, 26, &clamped);
    }

    fn close_minimap(&mut self) {
        if self.map_return_to_play {
            self.map_return_to_play = false;
            self.begin_dissolve(DissolveTarget::LevelDraw);
        } else {
            self.render_status_screen();
            self.mode = GameMode::Status;
        }
    }

    pub fn open_password_screen(&mut self, from_playing: bool, audio: &BbcAudio) {
        self.levels_return_to_play = from_playing;
        self.music_enabled = false;
        audio.flush_all();
        self.text_buf.clear();
        self.password_error = false;
        self.hovered_password_row = None;
        self.hovered_collection_tab = None;
        self.hovered_pack_tab = None;
        self.browsing_pack_idx = self.pack_idx;
        let pid = self.packs[self.browsing_pack_idx].id().to_string();
        let n = self.packs[self.browsing_pack_idx].num_levels();
        self.selected_level = self.progress.first_uncompleted_unlocked_in(&pid, n);
        self.nav_prev_up = false;
        self.nav_prev_down = false;
        self.nav_prev_left = false;
        self.nav_prev_right = false;
        self.render_password_screen();
        self.mode = GameMode::PasswordEntry;
    }

    pub fn close_password_screen(&mut self) {
        self.password_error = false;
        self.hovered_password_row = None;
        self.hovered_collection_tab = None;
        self.hovered_pack_tab = None;
        if self.levels_return_to_play {
            self.levels_return_to_play = false;
            self.begin_dissolve(DissolveTarget::LevelDraw);
        } else {
            self.render_status_screen();
            self.mode = GameMode::Status;
        }
    }

    pub fn available_collections(&self) -> Vec<PackCollection> {
        let mut cols = Vec::new();
        for p in &self.packs {
            let c = p.collection();
            if !cols.contains(&c) {
                cols.push(c);
            }
        }
        cols
    }

    pub fn packs_in_collection(&self, col: PackCollection) -> Vec<usize> {
        self.packs
            .iter()
            .enumerate()
            .filter_map(|(i, p)| if p.collection() == col { Some(i) } else { None })
            .collect()
    }

    pub fn select_browsing_collection(&mut self, col: PackCollection) {
        if self.packs[self.browsing_pack_idx].collection() == col {
            return;
        }
        if let Some(&first_idx) = self.packs_in_collection(col).first() {
            self.select_browsing_pack(first_idx);
        }
    }

    pub fn select_browsing_pack(&mut self, idx: usize) {
        if idx >= self.packs.len() || idx == self.browsing_pack_idx {
            return;
        }
        self.browsing_pack_idx = idx;
        self.hovered_password_row = None;
        self.password_error = false;
        let pid = self.packs[idx].id().to_string();
        let n = self.packs[idx].num_levels();
        self.selected_level = self.progress.first_uncompleted_unlocked_in(&pid, n);
        if self.mode == GameMode::PasswordEntry {
            self.render_password_screen();
        }
    }

    pub fn step_browsing_pack(&mut self, delta: isize) {
        if self.packs.is_empty() {
            return;
        }
        let next = (self.browsing_pack_idx as isize + delta).rem_euclid(self.packs.len() as isize)
            as usize;
        self.select_browsing_pack(next);
    }

    pub fn launch_level(&mut self, pack_idx: usize, lvl: usize, audio: &BbcAudio) {
        let pack_idx = pack_idx.min(self.packs.len().saturating_sub(1));
        let num_levels = self.packs[pack_idx].num_levels();
        let lvl = lvl.min(num_levels.saturating_sub(1));
        let pid = self.packs[pack_idx].id();
        if !self.progress.is_unlocked_in(pid, lvl, num_levels) {
            return;
        }
        self.pack_idx = pack_idx;
        self.browsing_pack_idx = pack_idx;
        self.levels_return_to_play = false;
        self.password_error = false;
        self.hovered_password_row = None;
        self.hovered_collection_tab = None;
        self.hovered_pack_tab = None;
        self.level = lvl;
        self.started_on_level = lvl;
        self.lives = 3;
        self.score = 0;
        self.load_level(lvl);
        self.reset_life_state();
        self.start_or_resume_from_status(audio);
    }

    /// Handle Up/Down/Left/Right/Select/Cancel navigation on the unified Password & Pack Select screen.
    #[allow(clippy::too_many_arguments)]
    pub fn handle_password_nav(
        &mut self,
        up: bool,
        down: bool,
        left: bool,
        right: bool,
        launch: bool,
        cancel: bool,
        audio: &BbcAudio,
    ) {
        let up_edge = up && !self.nav_prev_up;
        let down_edge = down && !self.nav_prev_down;
        let left_edge = left && !self.nav_prev_left;
        let right_edge = right && !self.nav_prev_right;
        self.nav_prev_up = up;
        self.nav_prev_down = down;
        self.nav_prev_left = left;
        self.nav_prev_right = right;

        if cancel {
            self.close_password_screen();
        } else if left_edge {
            self.step_browsing_pack(-1);
        } else if right_edge {
            self.step_browsing_pack(1);
        } else if up_edge {
            let pid = self.packs[self.browsing_pack_idx].id().to_string();
            let n = self.packs[self.browsing_pack_idx].num_levels();
            self.selected_level = self.progress.step_unlocked_in(&pid, self.selected_level, -1, n);
            self.render_password_screen();
        } else if down_edge {
            let pid = self.packs[self.browsing_pack_idx].id().to_string();
            let n = self.packs[self.browsing_pack_idx].num_levels();
            self.selected_level = self.progress.step_unlocked_in(&pid, self.selected_level, 1, n);
            self.render_password_screen();
        } else if launch {
            self.launch_level(self.browsing_pack_idx, self.selected_level, audio);
        }
    }

    /// Hit-test Row 1 (Game / Collection tabs) on the Hi-Res Packs & Passwords screen (`y = 66..98`).
    pub fn collection_tab_at(&self, fx: f32, fy: f32, hires: bool) -> Option<PackCollection> {
        if !hires || self.mode != GameMode::PasswordEntry {
            return None;
        }
        let cols = self.available_collections();
        if cols.len() <= 1 || !(104.0..=856.0).contains(&fx) || !(66.0..=98.0).contains(&fy) {
            return None;
        }
        let count = cols.len();
        let total_w = 752.0f32;
        let gap = 8.0f32;
        let tab_w = (total_w - gap * (count.saturating_sub(1) as f32)) / (count as f32);
        let rel_x = fx - 104.0;
        let idx = (rel_x / (tab_w + gap)) as usize;
        let in_tab = rel_x - (idx as f32) * (tab_w + gap);
        if idx < count && in_tab <= tab_w {
            Some(cols[idx])
        } else {
            None
        }
    }

    /// Hit-test Row 2 (Pack / Chapter tabs within the active collection in Hi-Res, or `◀`/`▶` in BBC Mode).
    pub fn pack_tab_at(&self, fx: f32, fy: f32, hires: bool) -> Option<usize> {
        if self.mode != GameMode::PasswordEntry || self.packs.len() <= 1 {
            return None;
        }
        if hires {
            if !(104.0..=856.0).contains(&fx) || !(106.0..=138.0).contains(&fy) {
                return None;
            }
            let active_col = self.packs[self.browsing_pack_idx].collection();
            let sub_packs = self.packs_in_collection(active_col);
            if sub_packs.len() <= 1 {
                return None;
            }
            let count = sub_packs.len().min(6);
            let total_w = 752.0f32;
            let gap = 8.0f32;
            let tab_w = (total_w - gap * (count.saturating_sub(1) as f32)) / (count as f32);
            let rel_x = fx - 104.0;
            let idx = (rel_x / (tab_w + gap)) as usize;
            let in_tab = rel_x - (idx as f32) * (tab_w + gap);
            if idx < count && in_tab <= tab_w {
                Some(sub_packs[idx])
            } else {
                None
            }
        } else {
            // BBC mode: row 3 (y = 72..96) has ◀ at col 0..4 and ▶ at col 27..31
            if !(72.0..=96.0).contains(&fy) {
                return None;
            }
            let col = ((fx - 96.0) / 24.0) as isize;
            if (0..=4).contains(&col) {
                let prev = (self.browsing_pack_idx as isize - 1)
                    .rem_euclid(self.packs.len() as isize) as usize;
                Some(prev)
            } else if (27..=31).contains(&col) {
                let next = (self.browsing_pack_idx + 1) % self.packs.len();
                Some(next)
            } else {
                None
            }
        }
    }

    /// Hit-test a logical `960 × 768` mouse position against the level rows
    /// on the unified Password screen (returns `Some(lvl)` only if that level is unlocked).
    pub fn password_row_at(&self, fx: f32, fy: f32, hires: bool) -> Option<usize> {
        if self.mode != GameMode::PasswordEntry {
            return None;
        }
        let num_levels = self.packs[self.browsing_pack_idx].num_levels();
        let lvl = if hires {
            if !(104.0..=856.0).contains(&fx) || fy < 252.0 {
                return None;
            }
            let rel_y = fy - 252.0;
            let row = (rel_y / 37.0) as usize;
            let in_row = rel_y - (row as f32) * 37.0;
            if row < num_levels && in_row <= 32.0 {
                row
            } else {
                return None;
            }
        } else {
            if !(96.0..=864.0).contains(&fx) || fy < 168.0 {
                return None;
            }
            let char_row = (fy / 24.0) as usize;
            let row_idx = (char_row.saturating_sub(7)) / 2;
            if char_row >= 7
                && (char_row - 7).is_multiple_of(2)
                && row_idx < num_levels
            {
                row_idx
            } else {
                return None;
            }
        };
        let pid = self.packs[self.browsing_pack_idx].id();
        if self.progress.is_unlocked_in(pid, lvl, num_levels) {
            Some(lvl)
        } else {
            None
        }
    }

    /// Update hovered row on the Password screen and refresh BBC VRAM if it changed.
    pub fn set_hovered_password_row(&mut self, row: Option<usize>) {
        if self.hovered_password_row != row {
            self.hovered_password_row = row;
            if self.mode == GameMode::PasswordEntry {
                self.render_password_screen();
            }
        }
    }

    fn render_password_screen(&mut self) {
        self.screen.clear();
        self.screen.reset_default_palette();
        self.screen.colour_mask = 0xF0; // Yellow
        self.screen.write_str(4, 1, "PASSWORDS - LEVEL SELECT");

        // Pack selector row (row 3)
        let pack_label = format!(
            "Pack: {} ({}/{})",
            self.packs[self.browsing_pack_idx].name(),
            self.browsing_pack_idx + 1,
            self.packs.len()
        );
        self.screen.draw_left_arrow(1, 3, 0xFF);
        self.screen.colour_mask = 0xF0;
        let clamped_pack: String = pack_label.chars().take(25).collect();
        let px0 = 3 + (26usize.saturating_sub(clamped_pack.len())) / 2;
        self.screen.write_str(px0, 3, &clamped_pack);
        self.screen.draw_play_arrow(30, 3, 0xFF);

        self.screen.colour_mask = 0xFF; // Green
        self.screen.write_str(1, 5, "Type:");
        self.screen.colour_mask = 0xF0; // Yellow
        let typed = format!("{}-", self.text_buf);
        let padded = format!("{:<22}", typed);
        self.screen.write_str(7, 5, &padded[..22]);
        if self.password_error {
            self.screen.colour_mask = 0x0F; // Red
            self.screen.write_str(4, 6, "Password not recognised");
        }

        let pid = self.packs[self.browsing_pack_idx].id().to_string();
        let num_levels = self.packs[self.browsing_pack_idx].num_levels();
        let next_lvl = self.progress.first_uncompleted_unlocked_in(&pid, num_levels);
        let active_row = self.hovered_password_row.unwrap_or(self.selected_level);
        for lvl in 0..num_levels {
            let y = 7 + lvl * 2;
            if y >= 30 {
                break;
            }
            let letter = (b'A' + lvl as u8) as char;
            let unlocked = self.progress.is_unlocked_in(&pid, lvl, num_levels);
            let completed = self.progress.is_completed_in(&pid, lvl, num_levels);
            let is_active = unlocked && lvl == active_row;

            if is_active {
                self.screen.draw_play_arrow(1, y, 0xF0);
                self.screen.colour_mask = 0xF0; // Yellow = selected / hovered
            } else if unlocked {
                self.screen.colour_mask = 0xFF; // Green = unlocked
            } else {
                self.screen.colour_mask = 0x0F; // Red = locked
            }

            let tag = if completed {
                "DONE"
            } else if unlocked && lvl == next_lvl {
                "NEXT"
            } else if unlocked {
                "OPEN"
            } else {
                "----"
            };
            let password = self.password_for_pack(self.browsing_pack_idx, lvl);
            let pw = if unlocked { password } else { "--------" };
            let line = format!("{} {} {}", letter, tag, pw);
            let clamped: String = line.chars().take(25).collect();
            self.screen.write_str(3, y, &clamped);

            if unlocked {
                self.screen
                    .draw_play_arrow(30, y, if is_active { 0xF0 } else { 0xFF });
            }
        }

        self.screen.colour_mask = 0x0F; // Red
        self.screen.write_str(1, 31, "L/R:Pack  Click:Play  ESC:Back");
    }

    fn render_minimap(&mut self) {
        if self.is_repton3() {
            self.render_r3_minimap();
            return;
        }
        self.screen.clear();
        self.screen.set_minimap_palette();
        for y in 0..32usize {
            for x in 0..32usize {
                let obj = self.map[y * 32 + x] as usize;
                let tile = MINIMAP_CHARS[obj.min(31)];
                self.screen.draw_tile(x, y, tile);
            }
        }
        let (rx, ry) = self.repton_map_pos();
        self.screen.draw_minimap_marker(rx, ry, true);
    }

    fn render_high_score_entry(&mut self) {
        self.text_buf.clear();
        self.screen.clear();
        self.screen.reset_default_palette();
        self.screen.draw_repton_logo(3);
        self.screen.colour_mask = 0xF0;
        self.screen
            .write_bytes(0, 15, b"Congratulations. \x83Enter your name");
        self.screen.colour_mask = 0xFF;
        self.screen.write_str(2, 22, "&");
        self.screen.write_str(25, 22, "&");
    }

    fn render_high_score_table(&mut self) {
        self.screen.clear();
        self.screen.reset_default_palette();
        self.screen.draw_repton_logo_shifted(1, 1);
        // Crisp yellow "+" in cols 30..=31 (completely clear of "N" in cols 26..=29)
        const PLUS_TOP: [u8; 8] = [0x00, 0x00, 0x00, 0x00, 0x10, 0x10, 0x10, 0x10];
        const PLUS_TOP_R: [u8; 8] = [0x00, 0x00, 0x00, 0x00, 0x80, 0x80, 0x80, 0x80];
        const PLUS_MID_L: [u8; 8] = [0x10, 0x10, 0x70, 0x70, 0x70, 0x70, 0x10, 0x10];
        const PLUS_MID_R: [u8; 8] = [0x80, 0x80, 0xE0, 0xE0, 0xE0, 0xE0, 0x80, 0x80];
        const PLUS_BOT: [u8; 8] = [0x10, 0x10, 0x10, 0x10, 0x00, 0x00, 0x00, 0x00];
        const PLUS_BOT_R: [u8; 8] = [0x80, 0x80, 0x80, 0x80, 0x00, 0x00, 0x00, 0x00];
        self.screen.draw_raw_cell(30, 2, &PLUS_TOP);
        self.screen.draw_raw_cell(31, 2, &PLUS_TOP_R);
        self.screen.draw_raw_cell(30, 3, &PLUS_MID_L);
        self.screen.draw_raw_cell(31, 3, &PLUS_MID_R);
        self.screen.draw_raw_cell(30, 4, &PLUS_BOT);
        self.screen.draw_raw_cell(31, 4, &PLUS_BOT_R);
        self.screen.colour_mask = 0xF0;
        let banner = if self.is_repton3() {
            format!("Repton Plus - {}", self.current_pack_name())
        } else {
            "Repton Plus - Repton 1".to_string()
        };
        let clamped: String = banner.chars().take(30).collect();
        let x0 = (32usize.saturating_sub(clamped.len())) / 2;
        self.screen.write_str(x0, 8, &clamped);
        self.screen.colour_mask = 0x0F;
        self.screen
            .write_bytes(4, 29, b"\x81Press \x82SPACE BAR \x81to play");

        self.screen.colour_mask = 0xF0;
        for (i, entry) in self.high_scores.iter().take(8).enumerate() {
            let y = 10 + i * 2;
            self.screen.write_str(0, y, &format!("{}.", i + 1));
            self.screen.write_number(3, y, entry.score);
            let truncated: String = entry.name.chars().take(22).collect();
            self.screen.write_str(10, y, &truncated);
        }

        self.screen.write_str(8, 26, "Last Score : ");
        self.screen.write_number(21, 26, self.score);
    }

    pub(crate) fn render_completed_screen(&mut self) {
        self.screen.clear();
        self.screen.reset_default_palette();
        self.screen.draw_finished_banner();
        self.screen.write_bytes(10, 30, b"\x81Press \x82SPACE");
        if self.started_on_level == 0 {
            self.screen.write_bytes(0, 16, b"\x81Amazing!  Now try again.");
        } else {
            self.screen.write_bytes(
                0,
                16,
                b"\x81Well done.  Now do that from thevery start of screen one.",
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_strip::{build_buttons, render_strip, StripAction, NUM_KEYS};
    use crate::video::{WIN_H, WIN_W};

    #[test]
    fn screen_a_first_9_objects_match_disassembly() {
        let g = ReptonGame::new();
        // From repton2-commented.asm lines 215-222:
        // Objects 1..8 = 0x16 (Brick), Object 9 = 0x18 (Earth)
        assert_eq!(&g.map[0..9], &[0x16, 0x16, 0x16, 0x16, 0x16, 0x16, 0x16, 0x16, 0x18]);
    }

    #[test]
    fn all_12_screens_decode_valid_maps_with_diamonds() {
        let mut g = ReptonGame::new();
        for lvl in 0..12 {
            g.load_level(lvl);
            assert!(
                g.diamonds_left > 0,
                "Screen {} should have diamonds/safes",
                lvl
            );
            assert!(
                g.map.iter().all(|&o| o < 32),
                "Screen {} has out-of-range object id",
                lvl
            );
        }
    }

    #[test]
    fn function_key_strip_has_12_keys_and_f11_f12_toggles() {
        let g = ReptonGame::new();
        let btns = build_buttons(&g.strip_state(false, false, PadStyle::None, false, false));
        assert_eq!(btns.len(), NUM_KEYS);
        assert_eq!(NUM_KEYS, 12);
        assert_eq!(btns[0].key_cap, "F1");
        assert_eq!(btns[0].label2, "SPACE");
        assert!(!btns[6].enabled, "Kill should be disabled on Status screen");
        assert_eq!(btns[8].key_cap, "F9");
        assert_eq!(btns[8].action, StripAction::ToggleController);
        assert!(!btns[8].enabled);
        let btns_xbox = build_buttons(&g.strip_state(true, true, PadStyle::Xbox, true, true));
        assert!(btns_xbox[8].enabled);
        assert!(btns_xbox[8].active_on);
        assert_eq!(btns_xbox[0].label2, "Btn A");
        assert_eq!(btns_xbox[6].label2, "LB+RB");
        let btns_ps = build_buttons(&g.strip_state(true, true, PadStyle::PlayStation, false, false));
        assert_eq!(btns_ps[0].label2, "Btn \x01");
        assert_eq!(btns_ps[6].label2, "L1+R1");
        assert_eq!(btns[9].key_cap, "F10");
        assert_eq!(btns[9].label1, "Full");
        assert_eq!(btns[9].label2, "Cmd-F");
        assert_eq!(btns[9].action, StripAction::ToggleFullscreen);
        assert!(btns[9].enabled);
        assert!(!btns[9].active_on);
        assert!(btns_xbox[9].active_on);
        assert_eq!(btns_xbox[9].label1, "Window");
        assert_eq!(btns_xbox[9].label2, "Cmd-F");
        assert_eq!(btns[10].key_cap, "F11");
        assert_eq!(btns[10].action, StripAction::Unused);
        assert!(!btns[10].enabled);
        assert_eq!(btns[11].key_cap, "F12");
        assert_eq!(btns[11].action, StripAction::ToggleHiRes);
        assert!(btns[11].enabled);
        assert!(!btns[11].active_on);
        assert!(btns_xbox[11].active_on);
    }

    #[test]
    fn progress_tracks_completed_unlocked_and_roundtrips_high_scores() {
        let mut p = ProgressData::default();
        assert!(p.is_unlocked(0));
        assert!(!p.is_completed(0));
        assert_eq!(p.first_uncompleted_unlocked(), 0);

        assert!(p.mark_completed(0));
        assert!(p.is_completed(0));
        assert!(p.is_unlocked(1));
        assert_eq!(p.first_uncompleted_unlocked(), 1);

        assert!(p.mark_unlocked(4));
        assert_eq!(p.step_unlocked(1, 1), 4);
        assert_eq!(p.step_unlocked(4, -1), 1);

        p.high_scores[0] = (12345, "Repton Ace".to_string());
        let saved = p.serialize();
        let loaded = ProgressData::parse(&saved);
        assert_eq!(loaded, p);
        assert_eq!(loaded.high_scores[0], (12345, "Repton Ace".to_string()));
    }

    #[test]
    fn status_screen_and_strip_render_into_framebuffer() {
        let g = ReptonGame::new();
        let mut fb = vec![0u32; WIN_W * WIN_H];
        g.screen.present(&mut fb);
        render_strip(
            &mut fb,
            &g.strip_state(true, true, PadStyle::PlayStation, false, false),
            None,
            None,
        );
        let game_lit = fb[..WIN_W * crate::video::GAME_H]
            .iter()
            .filter(|&&p| p != 0)
            .count();
        let strip_lit = fb[WIN_W * crate::video::GAME_H..]
            .iter()
            .filter(|&&p| p != 0)
            .count();
        assert!(game_lit > 10_000, "Game screen should render visible pixels");
        assert!(strip_lit > 10_000, "Function key strip should render visible pixels");
    }

    #[test]
    fn hires_warm_soundscape_produces_stereo_polyphonic_audio() {
        let mut st = crate::audio::BbcSoundState::new();
        st.set_hires(true);
        st.handle_event(&crate::audio::SoundEvent::Sound {
            channel: 0x11,
            amplitude: 1,
            pitch: 53,
            duration: 1,
        });
        st.handle_event(&crate::audio::SoundEvent::Sound {
            channel: 0x12,
            amplitude: 1,
            pitch: 69,
            duration: 1,
        });
        st.handle_event(&crate::audio::SoundEvent::Sound {
            channel: 0x13,
            amplitude: 1,
            pitch: 200,
            duration: 1,
        });
        let mut energy = 0.0_f32;
        let mut stereo_diff = 0.0_f32;
        for _ in 0..4800 {
            let (l, r) = st.next_stereo_sample(48_000.0);
            assert!(l.is_finite() && r.is_finite());
            assert!(l.abs() <= 1.0 && r.abs() <= 1.0);
            energy += l * l + r * r;
            stereo_diff += (l - r).abs();
        }
        assert!(energy > 1.0, "Warm soundscape should output audible signal");
        assert!(stereo_diff > 0.1, "Warm soundscape should have stereo width");
    }

    #[test]
    fn key_unlocks_all_safes_to_diamonds() {
        let mut g = ReptonGame::new();
        g.map.fill(OBJ_EMPTY);
        g.map[5 * 32 + 5] = OBJ_SAFE;
        g.map[10 * 32 + 12] = OBJ_SAFE;
        g.unlock_all_safes();
        assert_eq!(g.map[5 * 32 + 5], OBJ_DIAMOND);
        assert_eq!(g.map[10 * 32 + 12], OBJ_DIAMOND);
    }

    #[test]
    fn hires_renderer_loads_all_sprites_and_renders_with_macos_fonts() {
        let mut g = ReptonGame::new();
        let mut hr = crate::hires::HiResRenderer::new();
        let mut fb = vec![0u32; crate::hires::HIRES_W * crate::hires::HIRES_H];
        hr.render(&g, &mut fb);
        let status_lit = fb[..crate::hires::HIRES_W * crate::hires::HIRES_GAME_H]
            .iter()
            .filter(|&&p| p != 0)
            .count();
        assert!(status_lit > 400_000, "Hi-Res status screen should render");

        g.mode = GameMode::Playing;
        hr.render(&g, &mut fb);
        let play_lit = fb[..crate::hires::HIRES_W * crate::hires::HIRES_GAME_H]
            .iter()
            .filter(|&&p| p != 0)
            .count();
        assert!(play_lit > 400_000, "Hi-Res playfield should render");
    }
}
