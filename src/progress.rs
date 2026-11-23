//! Persistent player progress & high score storage.
//!
//! Saves completed levels, unlocked/discovered passwords, and the 8-entry high score table
//! to `~/Library/Application Support/BBC Repton/progress.txt` on macOS (or a local fallback
//! file if `$HOME` is unavailable). Uses pure `std` with atomic temp-file replacement.

use std::fs;
use std::path::PathBuf;

pub const NUM_LEVELS: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgressData {
    /// Bit `i` (`0..12`) is 1 if Screen `A + i` has been completed.
    pub completed_mask: u16,
    /// Bit `i` (`0..12`) is 1 if Screen `A + i` has been reached or unlocked via password.
    /// Bit 0 (Screen A) is always set.
    pub unlocked_mask: u16,
    /// Persistent 8-entry high score table `(score, name)` sorted descending.
    pub high_scores: Vec<(u32, String)>,
}

impl Default for ProgressData {
    fn default() -> Self {
        Self {
            completed_mask: 0,
            unlocked_mask: 1, // Screen A is always unlocked
            high_scores: default_high_scores(),
        }
    }
}

pub fn default_high_scores() -> Vec<(u32, String)> {
    (0..8)
        .map(|i| ((8 - i as u32) * 1000, "* Superior Software *".to_string()))
        .collect()
}

impl ProgressData {
    /// Load progress from disk, falling back cleanly to defaults if missing or unreadable.
    pub fn load() -> Self {
        let Some(path) = save_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::default(),
        }
    }

    /// Persist progress atomically to disk (silently ignores I/O errors so gameplay never panics).
    pub fn save(&self) {
        let Some(path) = save_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("tmp");
        if fs::write(&tmp, self.serialize()).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }

    pub fn parse(text: &str) -> Self {
        let mut completed_mask: u16 = 0;
        let mut unlocked_mask: u16 = 1;
        let mut scores: Vec<(u32, String)> = Vec::new();

        for line in text.lines() {
            let line = line.trim();
            if let Some(hex) = line.strip_prefix("completed=") {
                if let Ok(v) = u16::from_str_radix(hex.trim_start_matches("0x"), 16) {
                    completed_mask = v & 0x0FFF;
                }
            } else if let Some(hex) = line.strip_prefix("unlocked=") {
                if let Ok(v) = u16::from_str_radix(hex.trim_start_matches("0x"), 16) {
                    unlocked_mask = (v & 0x0FFF) | 1;
                }
            } else if let Some(rest) = line.strip_prefix("score=") {
                if let Some((sc_str, name)) = rest.split_once('|') {
                    if let Ok(sc) = sc_str.trim().parse::<u32>() {
                        let clean_name: String = name.chars().take(22).collect();
                        scores.push((sc.min(999_999), clean_name));
                    }
                }
            }
        }

        // Any completed level is automatically considered unlocked too
        unlocked_mask |= completed_mask | 1;

        let high_scores = if scores.len() == 8 {
            scores.sort_by_key(|a| std::cmp::Reverse(a.0));
            scores
        } else {
            default_high_scores()
        };

        Self {
            completed_mask,
            unlocked_mask,
            high_scores,
        }
    }

    pub fn serialize(&self) -> String {
        let mut out = String::with_capacity(512);
        out.push_str(&format!("completed=0x{:04X}\n", self.completed_mask & 0x0FFF));
        out.push_str(&format!(
            "unlocked=0x{:04X}\n",
            (self.unlocked_mask & 0x0FFF) | 1
        ));
        for (sc, name) in self.high_scores.iter().take(8) {
            let safe_name: String = name
                .chars()
                .filter(|&c| c != '\n' && c != '\r' && c != '|')
                .take(22)
                .collect();
            out.push_str(&format!("score={}|{}\n", sc, safe_name));
        }
        out
    }

    #[inline]
    pub fn is_completed(&self, lvl: usize) -> bool {
        lvl < NUM_LEVELS && (self.completed_mask & (1u16 << lvl)) != 0
    }

    #[inline]
    pub fn is_unlocked(&self, lvl: usize) -> bool {
        lvl < NUM_LEVELS && ((self.unlocked_mask | 1) & (1u16 << lvl)) != 0
    }

    /// Unlock a level (e.g. reached in gameplay or unlocked by typing its password).
    pub fn mark_unlocked(&mut self, lvl: usize) -> bool {
        if lvl >= NUM_LEVELS {
            return false;
        }
        let bit = 1u16 << lvl;
        if (self.unlocked_mask & bit) != 0 {
            return false;
        }
        self.unlocked_mask |= bit;
        true
    }

    /// Mark a level completed and automatically unlock the next level (if any).
    pub fn mark_completed(&mut self, lvl: usize) -> bool {
        if lvl >= NUM_LEVELS {
            return false;
        }
        let prev_c = self.completed_mask;
        let prev_u = self.unlocked_mask;
        self.completed_mask |= 1u16 << lvl;
        self.unlocked_mask |= 1u16 << lvl;
        if lvl + 1 < NUM_LEVELS {
            self.unlocked_mask |= 1u16 << (lvl + 1);
        }
        self.completed_mask != prev_c || self.unlocked_mask != prev_u
    }

    /// Returns the first unlocked screen (`0..12`) that has not yet been completed,
    /// or `0` (Screen A) if all 12 screens are completed.
    pub fn first_uncompleted_unlocked(&self) -> usize {
        for lvl in 0..NUM_LEVELS {
            if self.is_unlocked(lvl) && !self.is_completed(lvl) {
                return lvl;
            }
        }
        0
    }

    /// Step to the next (`delta = +1`) or previous (`delta = -1`) unlocked level.
    pub fn step_unlocked(&self, current: usize, delta: isize) -> usize {
        let mut idx = current as isize;
        for _ in 0..NUM_LEVELS {
            idx = (idx + delta).rem_euclid(NUM_LEVELS as isize);
            if self.is_unlocked(idx as usize) {
                return idx as usize;
            }
        }
        current
    }
}

fn save_path() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let mut p = PathBuf::from(home);
            p.push("Library");
            p.push("Application Support");
            p.push("BBC Repton");
            p.push("progress.txt");
            return Some(p);
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Ok(home) = std::env::var("HOME") {
            let mut p = PathBuf::from(home);
            p.push(".config");
            p.push("bbc_repton");
            p.push("progress.txt");
            return Some(p);
        }
    }
    None
}
