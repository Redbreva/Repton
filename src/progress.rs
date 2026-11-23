//! Persistent player progress & high score storage.
//!
//! Saves completed levels, unlocked/discovered passwords, and the 8-entry high score table
//! to `~/Library/Application Support/BBC Repton/progress.txt` on macOS (or a local fallback
//! file if `$HOME` is unavailable). Uses pure `std` with atomic temp-file replacement.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub const NUM_LEVELS: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgressData {
    /// Bit `i` (`0..12`) is 1 if Repton 1 Screen `A + i` has been completed.
    pub completed_mask: u16,
    /// Bit `i` (`0..12`) is 1 if Repton 1 Screen `A + i` has been reached or unlocked via password.
    /// Bit 0 (Screen A) is always set.
    pub unlocked_mask: u16,
    /// Per-pack progress for Repton 3 packs: `pack_id -> (completed_mask, unlocked_mask)`.
    pub pack_progress: BTreeMap<String, (u16, u16)>,
    /// Persistent 8-entry high score table `(score, name)` sorted descending.
    pub high_scores: Vec<(u32, String)>,
}

impl Default for ProgressData {
    fn default() -> Self {
        Self {
            completed_mask: 0,
            unlocked_mask: 1, // Screen A is always unlocked
            pack_progress: BTreeMap::new(),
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
        let mut pack_progress: BTreeMap<String, (u16, u16)> = BTreeMap::new();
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
            } else if let Some(rest) = line.strip_prefix("pack=") {
                let mut parts = rest.split('|');
                if let (Some(id), Some(c_str), Some(u_str)) =
                    (parts.next(), parts.next(), parts.next())
                {
                    let clean_id = id.trim();
                    if !clean_id.is_empty() && clean_id != "repton1" {
                        if let (Ok(c), Ok(u)) = (
                            u16::from_str_radix(c_str.trim().trim_start_matches("0x"), 16),
                            u16::from_str_radix(u_str.trim().trim_start_matches("0x"), 16),
                        ) {
                            pack_progress.insert(clean_id.to_string(), (c, u | c | 1));
                        }
                    }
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
            pack_progress,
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
        for (id, &(c, u)) in &self.pack_progress {
            if !id.is_empty() && id != "repton1" {
                out.push_str(&format!("pack={}|0x{:04X}|0x{:04X}\n", id, c, u | c | 1));
            }
        }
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

    fn masks_for(&self, pack_id: &str) -> (u16, u16) {
        if pack_id == "repton1" {
            (self.completed_mask, self.unlocked_mask | 1)
        } else {
            self.pack_progress
                .get(pack_id)
                .copied()
                .map(|(c, u)| (c, u | c | 1))
                .unwrap_or((0, 1))
        }
    }

    #[inline]
    pub fn is_completed_in(&self, pack_id: &str, lvl: usize, num_levels: usize) -> bool {
        let (c, _) = self.masks_for(pack_id);
        lvl < num_levels && lvl < 16 && (c & (1u16 << lvl)) != 0
    }

    #[inline]
    pub fn is_unlocked_in(&self, pack_id: &str, lvl: usize, num_levels: usize) -> bool {
        let (_, u) = self.masks_for(pack_id);
        lvl < num_levels && lvl < 16 && ((u | 1) & (1u16 << lvl)) != 0
    }

    pub fn mark_unlocked_in(&mut self, pack_id: &str, lvl: usize, num_levels: usize) -> bool {
        if lvl >= num_levels || lvl >= 16 {
            return false;
        }
        let bit = 1u16 << lvl;
        if pack_id == "repton1" {
            if (self.unlocked_mask & bit) != 0 {
                return false;
            }
            self.unlocked_mask |= bit;
            return true;
        }
        let entry = self.pack_progress.entry(pack_id.to_string()).or_insert((0, 1));
        if (entry.1 & bit) != 0 {
            return false;
        }
        entry.1 |= bit;
        true
    }

    pub fn mark_completed_in(&mut self, pack_id: &str, lvl: usize, num_levels: usize) -> bool {
        if lvl >= num_levels || lvl >= 16 {
            return false;
        }
        if pack_id == "repton1" {
            let prev_c = self.completed_mask;
            let prev_u = self.unlocked_mask;
            self.completed_mask |= 1u16 << lvl;
            self.unlocked_mask |= 1u16 << lvl;
            if lvl + 1 < num_levels {
                self.unlocked_mask |= 1u16 << (lvl + 1);
            }
            return self.completed_mask != prev_c || self.unlocked_mask != prev_u;
        }
        let entry = self.pack_progress.entry(pack_id.to_string()).or_insert((0, 1));
        let prev = *entry;
        entry.0 |= 1u16 << lvl;
        entry.1 |= 1u16 << lvl;
        if lvl + 1 < num_levels && lvl + 1 < 16 {
            entry.1 |= 1u16 << (lvl + 1);
        }
        *entry != prev
    }

    pub fn first_uncompleted_unlocked_in(&self, pack_id: &str, num_levels: usize) -> usize {
        for lvl in 0..num_levels {
            if self.is_unlocked_in(pack_id, lvl, num_levels)
                && !self.is_completed_in(pack_id, lvl, num_levels)
            {
                return lvl;
            }
        }
        0
    }

    pub fn step_unlocked_in(
        &self,
        pack_id: &str,
        current: usize,
        delta: isize,
        num_levels: usize,
    ) -> usize {
        if num_levels == 0 {
            return 0;
        }
        let mut idx = current as isize;
        for _ in 0..num_levels {
            idx = (idx + delta).rem_euclid(num_levels as isize);
            if self.is_unlocked_in(pack_id, idx as usize, num_levels) {
                return idx as usize;
            }
        }
        current
    }

    #[cfg(test)]
    #[inline]
    pub fn is_completed(&self, lvl: usize) -> bool {
        self.is_completed_in("repton1", lvl, NUM_LEVELS)
    }

    #[cfg(test)]
    #[inline]
    pub fn is_unlocked(&self, lvl: usize) -> bool {
        self.is_unlocked_in("repton1", lvl, NUM_LEVELS)
    }

    /// Unlock a level (e.g. reached in gameplay or unlocked by typing its password).
    #[cfg(test)]
    pub fn mark_unlocked(&mut self, lvl: usize) -> bool {
        self.mark_unlocked_in("repton1", lvl, NUM_LEVELS)
    }

    /// Mark a level completed and automatically unlock the next level (if any).
    pub fn mark_completed(&mut self, lvl: usize) -> bool {
        self.mark_completed_in("repton1", lvl, NUM_LEVELS)
    }

    /// Returns the first unlocked screen (`0..12`) that has not yet been completed,
    /// or `0` (Screen A) if all 12 screens are completed.
    pub fn first_uncompleted_unlocked(&self) -> usize {
        self.first_uncompleted_unlocked_in("repton1", NUM_LEVELS)
    }

    /// Step to the next (`delta = +1`) or previous (`delta = -1`) unlocked level.
    #[cfg(test)]
    pub fn step_unlocked(&self, current: usize, delta: isize) -> usize {
        self.step_unlocked_in("repton1", current, delta, NUM_LEVELS)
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
