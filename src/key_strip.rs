//! Built-in 12-key BBC Micro function key strip rendered in the bottom 64px of the window.
//!
//! Styled after the Elite / Revs builds: authentic BBC Micro red function key caps,
//! dark charcoal bezel, hover & active highlights, mouse clickable and triggered by F1–F12.
//! All 12 keys (F1–F12) are shown, with F12 reserved for a future Hi-Res toggle.

use crate::pad::PadStyle;
use crate::video::{GAME_H, STRIP_H, WIN_W};

const BG: u32 = 0x0014_1418;
const BORDER: u32 = 0x0032_323C;
const BTN_BG: u32 = 0x0024_242E;
const BTN_HOVER: u32 = 0x003A_3A4E;
const BTN_ACTIVE: u32 = 0x009E_1818;
const BTN_ACTIVE_HOVER: u32 = 0x00C4_2C2C;
const CAP_RED: u32 = 0x00D8_2828;
const CAP_RED_HOVER: u32 = 0x00F4_4444;
const CAP_DIM: u32 = 0x003E_3E4A;
const HOVER_OUTLINE: u32 = 0x00E8_E8F4;
const TEXT_WHITE: u32 = 0x00EC_ECEC;
const TEXT_DIM: u32 = 0x0078_7884;

// Custom 8×8 PlayStation face-button glyph codes & iconic colours
const PS_CROSS: u8 = 0x01;
const PS_CIRCLE: u8 = 0x02;
const PS_TRIANGLE: u8 = 0x03;
const PS_SQUARE: u8 = 0x04;
const COL_PS_CROSS: u32 = 0x0068_B4FF;
const COL_PS_CIRCLE: u32 = 0x00FF_7070;
const COL_PS_TRIANGLE: u32 = 0x005E_E8A4;
const COL_PS_SQUARE: u32 = 0x00F4_84D4;

pub const NUM_KEYS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripAction {
    PlaySpace,
    StatusReturn,
    ShowMap,
    Password,
    ToggleSound,
    ToggleMusic,
    KillRepton,
    Restart,
    ToggleController,
    Unused,
    ToggleFullscreen,
    ToggleHiRes,
}

pub struct StripButton {
    pub key_cap: &'static str,
    pub label1: &'static str,
    pub label2: &'static str,
    pub action: StripAction,
    pub enabled: bool,
    pub active_on: bool,
}

pub struct StripState {
    pub sound_on: bool,
    pub music_on: bool,
    pub in_game: bool,
    pub on_status: bool,
    pub can_password: bool,
    pub on_password: bool,
    pub can_map: bool,
    pub on_map: bool,
    pub controller_connected: bool,
    pub use_controller: bool,
    pub pad_style: PadStyle,
    pub fullscreen: bool,
    pub hires: bool,
}

pub fn build_buttons(st: &StripState) -> [StripButton; NUM_KEYS] {
    let play_key = match st.pad_style {
        PadStyle::None => "SPACE",
        PadStyle::Xbox => "Btn A",
        PadStyle::PlayStation => "Btn \x01",
    };
    let status_key = match st.pad_style {
        PadStyle::None => "RETURN",
        PadStyle::Xbox => "Btn B",
        PadStyle::PlayStation => "Btn \x02",
    };
    let map_key = if !st.can_map {
        "A-H Only"
    } else {
        match st.pad_style {
            PadStyle::None => "M",
            PadStyle::Xbox => "Btn Y",
            PadStyle::PlayStation => "Btn \x03",
        }
    };
    let kill_key = match st.pad_style {
        PadStyle::None => "ESCAPE",
        PadStyle::Xbox => "LB+RB",
        PadStyle::PlayStation => "L1+R1",
    };
    let back_key = match st.pad_style {
        PadStyle::None => "ESC",
        PadStyle::Xbox => "Btn B",
        PadStyle::PlayStation => "Btn \x02",
    };

    [
        StripButton {
            key_cap: "F1",
            label1: if st.in_game { "Playing" } else { "Play" },
            label2: play_key,
            action: StripAction::PlaySpace,
            enabled: !st.in_game,
            active_on: st.in_game,
        },
        StripButton {
            key_cap: "F2",
            label1: "Status",
            label2: status_key,
            action: StripAction::StatusReturn,
            enabled: st.in_game,
            active_on: st.on_status,
        },
        StripButton {
            key_cap: "F3",
            label1: if st.on_map { "Close" } else { "Map" },
            label2: map_key,
            action: StripAction::ShowMap,
            enabled: (st.on_status || st.in_game || st.on_map) && st.can_map,
            active_on: st.on_map,
        },
        StripButton {
            key_cap: "F4",
            label1: if st.on_password { "Back" } else { "Password" },
            label2: if st.on_password { back_key } else { "P" },
            action: StripAction::Password,
            enabled: st.can_password || st.on_password,
            active_on: st.on_password,
        },
        StripButton {
            key_cap: "F5",
            label1: "Sound",
            label2: if st.sound_on { "On" } else { "Off" },
            action: StripAction::ToggleSound,
            enabled: true,
            active_on: st.sound_on,
        },
        StripButton {
            key_cap: "F6",
            label1: "Music",
            label2: if st.music_on { "On" } else { "Off" },
            action: StripAction::ToggleMusic,
            enabled: true,
            active_on: st.music_on && st.sound_on,
        },
        StripButton {
            key_cap: "F7",
            label1: "Kill",
            label2: kill_key,
            action: StripAction::KillRepton,
            enabled: st.in_game,
            active_on: false,
        },
        StripButton {
            key_cap: "F8",
            label1: "Restart",
            label2: "R",
            action: StripAction::Restart,
            enabled: true,
            active_on: false,
        },
        StripButton {
            key_cap: "F9",
            label1: if st.controller_connected { "Use" } else { "No Pad" },
            label2: if !st.controller_connected {
                ""
            } else if st.use_controller {
                "Keybd"
            } else {
                "Gamepad"
            },
            action: StripAction::ToggleController,
            enabled: st.controller_connected,
            active_on: st.controller_connected && st.use_controller,
        },
        StripButton {
            key_cap: "F10",
            label1: if st.fullscreen { "Window" } else { "Full" },
            label2: "Cmd-F",
            action: StripAction::ToggleFullscreen,
            enabled: true,
            active_on: st.fullscreen,
        },
        StripButton {
            key_cap: "F11",
            label1: "",
            label2: "",
            action: StripAction::Unused,
            enabled: false,
            active_on: false,
        },
        StripButton {
            key_cap: "F12",
            label1: if st.hires { "BBC" } else { "Hi-Res" },
            label2: "View",
            action: StripAction::ToggleHiRes,
            enabled: true,
            active_on: st.hires,
        },
    ]
}

pub fn button_at(mx: f32, my: f32) -> Option<usize> {
    if my < GAME_H as f32 || my >= (GAME_H + STRIP_H) as f32 || mx < 0.0 || mx >= WIN_W as f32 {
        return None;
    }
    let pad = 6usize;
    let slot_w = (WIN_W - pad * 2) / NUM_KEYS;
    let idx = ((mx as usize).saturating_sub(pad)) / slot_w.max(1);
    if idx < NUM_KEYS {
        Some(idx)
    } else {
        None
    }
}

pub fn render_strip(
    buf: &mut [u32],
    state: &StripState,
    hover: Option<usize>,
    pressed: Option<usize>,
) {
    render_strip_scaled(buf, WIN_W, GAME_H, 1, state, hover, pressed);
}

/// Render the 12-key function strip directly at 2× resolution (`1920 × 128`)
/// into the bottom strip region of the 2× Retina Hi-Res framebuffer (`1920 × 1664`)
/// with zero heap allocations per frame.
pub fn render_strip_2x(
    buf_2x: &mut [u32],
    state: &StripState,
    hover: Option<usize>,
    pressed: Option<usize>,
) {
    render_strip_scaled(buf_2x, WIN_W * 2, GAME_H * 2, 2, state, hover, pressed);
}

fn render_strip_scaled(
    buf: &mut [u32],
    stride: usize,
    y_base: usize,
    scale: usize,
    state: &StripState,
    hover: Option<usize>,
    pressed: Option<usize>,
) {
    let btns = build_buttons(state);
    let max_y = y_base + STRIP_H * scale;
    fill_rect_s(buf, stride, max_y, 0, y_base, WIN_W * scale, STRIP_H * scale, BG);
    fill_rect_s(buf, stride, max_y, 0, y_base, WIN_W * scale, scale, BORDER);

    let pad = 6usize;
    let slot_w = (WIN_W - pad * 2) / NUM_KEYS;

    for (i, b) in btns.iter().enumerate() {
        let bx = (pad + i * slot_w + 3) * scale;
        let bw = slot_w.saturating_sub(6) * scale;
        let by = y_base + 6 * scale;
        let bh = (STRIP_H - 12) * scale;

        let is_hovered = Some(i) == hover && b.enabled;
        let bg = if Some(i) == pressed {
            BTN_ACTIVE_HOVER
        } else if b.active_on {
            if is_hovered {
                BTN_ACTIVE_HOVER
            } else {
                BTN_ACTIVE
            }
        } else if is_hovered {
            BTN_HOVER
        } else {
            BTN_BG
        };
        let cap_col = if !b.enabled {
            CAP_DIM
        } else if is_hovered {
            CAP_RED_HOVER
        } else {
            CAP_RED
        };
        fill_rect_s(buf, stride, max_y, bx, by, bw, bh, bg);
        fill_rect_s(buf, stride, max_y, bx, by, bw, 14 * scale, cap_col);
        if is_hovered {
            // Crisp 1px bright outline so hovered keys (including active toggles) stand out clearly
            fill_rect_s(buf, stride, max_y, bx, by, bw, scale, HOVER_OUTLINE);
            fill_rect_s(buf, stride, max_y, bx, by + bh - scale, bw, scale, HOVER_OUTLINE);
            fill_rect_s(buf, stride, max_y, bx, by, scale, bh, HOVER_OUTLINE);
            fill_rect_s(buf, stride, max_y, bx + bw - scale, by, scale, bh, HOVER_OUTLINE);
        }

        let fg = if b.enabled { TEXT_WHITE } else { TEXT_DIM };
        let cx = bx + bw / 2;
        draw_text_centered_s(buf, stride, max_y, scale, b.key_cap, cx, by + 3 * scale, fg);
        if b.label2.is_empty() {
            if !b.label1.is_empty() {
                draw_text_centered_s(buf, stride, max_y, scale, b.label1, cx, by + 26 * scale, fg);
            }
        } else {
            draw_text_centered_s(buf, stride, max_y, scale, b.label1, cx, by + 20 * scale, fg);
            draw_text_centered_s(buf, stride, max_y, scale, b.label2, cx, by + 33 * scale, fg);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_rect_s(
    buf: &mut [u32],
    stride: usize,
    max_y: usize,
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    color: u32,
) {
    let x1 = (x0 + w).min(stride);
    let y1 = (y0 + h).min(max_y);
    if x0 >= x1 {
        return;
    }
    for y in y0..y1 {
        let base = y * stride;
        buf[base + x0..base + x1].fill(color);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_text_centered_s(
    buf: &mut [u32],
    stride: usize,
    max_y: usize,
    scale: usize,
    text: &str,
    cx: usize,
    y0: usize,
    color: u32,
) {
    let char_w = 8 * scale;
    let w = text.len() * char_w;
    let x0 = cx.saturating_sub(w / 2);
    for (i, ch) in text.bytes().enumerate() {
        let glyph = glyph_8x8(ch);
        let ch_color = if color == TEXT_WHITE {
            match ch {
                PS_CROSS => COL_PS_CROSS,
                PS_CIRCLE => COL_PS_CIRCLE,
                PS_TRIANGLE => COL_PS_TRIANGLE,
                PS_SQUARE => COL_PS_SQUARE,
                _ => color,
            }
        } else {
            color
        };
        let gx0 = x0 + i * char_w;
        for (r, &bits) in glyph.iter().enumerate() {
            if bits == 0 {
                continue;
            }
            let py0 = y0 + r * scale;
            if py0 >= max_y {
                break;
            }
            let py1 = (py0 + scale).min(max_y);
            for c in 0..8usize {
                if (bits & (0x80 >> c)) != 0 {
                    let px0 = gx0 + c * scale;
                    let px1 = (px0 + scale).min(stride);
                    if px0 < px1 {
                        for py in py0..py1 {
                            let row = py * stride;
                            buf[row + px0..row + px1].fill(ch_color);
                        }
                    }
                }
            }
        }
    }
}

/// Crisp BBC Micro-style 8×8 bitmap font + custom PlayStation button glyphs.
fn glyph_8x8(ch: u8) -> [u8; 8] {
    match ch {
        PS_CROSS => [0x81, 0xC3, 0x66, 0x3C, 0x3C, 0x66, 0xC3, 0x81],
        PS_CIRCLE => [0x3C, 0x66, 0xC3, 0xC3, 0xC3, 0xC3, 0x66, 0x3C],
        PS_TRIANGLE => [0x18, 0x3C, 0x24, 0x66, 0x42, 0xC3, 0xFF, 0x00],
        PS_SQUARE => [0xFF, 0xC3, 0xC3, 0xC3, 0xC3, 0xC3, 0xFF, 0x00],
        b'+' => [0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00, 0x00],
        b' ' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        b'(' => [0x0C, 0x18, 0x30, 0x30, 0x30, 0x18, 0x0C, 0x00],
        b')' => [0x30, 0x18, 0x0C, 0x0C, 0x0C, 0x18, 0x30, 0x00],
        b'-' => [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00],
        b'/' => [0x06, 0x0C, 0x18, 0x30, 0x60, 0xC0, 0x80, 0x00],
        b'0' => [0x3C, 0x66, 0x6E, 0x76, 0x66, 0x66, 0x3C, 0x00],
        b'1' => [0x18, 0x38, 0x18, 0x18, 0x18, 0x18, 0x7E, 0x00],
        b'2' => [0x3C, 0x66, 0x06, 0x1C, 0x30, 0x60, 0x7E, 0x00],
        b'3' => [0x3C, 0x66, 0x06, 0x1C, 0x06, 0x66, 0x3C, 0x00],
        b'4' => [0x0C, 0x1C, 0x3C, 0x6C, 0x7E, 0x0C, 0x0C, 0x00],
        b'5' => [0x7E, 0x60, 0x7C, 0x06, 0x06, 0x66, 0x3C, 0x00],
        b'6' => [0x1C, 0x30, 0x60, 0x7C, 0x66, 0x66, 0x3C, 0x00],
        b'7' => [0x7E, 0x66, 0x0C, 0x18, 0x18, 0x18, 0x18, 0x00],
        b'8' => [0x3C, 0x66, 0x66, 0x3C, 0x66, 0x66, 0x3C, 0x00],
        b'9' => [0x3C, 0x66, 0x66, 0x3E, 0x06, 0x0C, 0x38, 0x00],
        b'A' => [0x18, 0x3C, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00],
        b'B' => [0x7C, 0x66, 0x66, 0x7C, 0x66, 0x66, 0x7C, 0x00],
        b'C' => [0x3C, 0x66, 0x60, 0x60, 0x60, 0x66, 0x3C, 0x00],
        b'D' => [0x78, 0x6C, 0x66, 0x66, 0x66, 0x6C, 0x78, 0x00],
        b'E' => [0x7E, 0x60, 0x60, 0x78, 0x60, 0x60, 0x7E, 0x00],
        b'F' => [0x7E, 0x60, 0x60, 0x78, 0x60, 0x60, 0x60, 0x00],
        b'G' => [0x3C, 0x66, 0x60, 0x6E, 0x66, 0x66, 0x3E, 0x00],
        b'H' => [0x66, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00],
        b'I' => [0x3C, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00],
        b'J' => [0x1E, 0x0C, 0x0C, 0x0C, 0x6C, 0x6C, 0x38, 0x00],
        b'K' => [0x66, 0x6C, 0x78, 0x70, 0x78, 0x6C, 0x66, 0x00],
        b'L' => [0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x7E, 0x00],
        b'M' => [0x63, 0x77, 0x7F, 0x6B, 0x63, 0x63, 0x63, 0x00],
        b'N' => [0x66, 0x76, 0x7E, 0x7E, 0x6E, 0x66, 0x66, 0x00],
        b'O' => [0x3C, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00],
        b'P' => [0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60, 0x60, 0x00],
        b'Q' => [0x3C, 0x66, 0x66, 0x66, 0x6A, 0x6C, 0x36, 0x00],
        b'R' => [0x7C, 0x66, 0x66, 0x7C, 0x6C, 0x66, 0x66, 0x00],
        b'S' => [0x3C, 0x66, 0x60, 0x3C, 0x06, 0x66, 0x3C, 0x00],
        b'T' => [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
        b'U' => [0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00],
        b'V' => [0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00],
        b'W' => [0x63, 0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00],
        b'X' => [0x66, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x66, 0x00],
        b'Y' => [0x66, 0x66, 0x66, 0x3C, 0x18, 0x18, 0x18, 0x00],
        b'Z' => [0x7E, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x7E, 0x00],
        b'a' => [0x00, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x3E, 0x00],
        b'b' => [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x7C, 0x00],
        b'c' => [0x00, 0x00, 0x3C, 0x60, 0x60, 0x60, 0x3C, 0x00],
        b'd' => [0x06, 0x06, 0x3E, 0x66, 0x66, 0x66, 0x3E, 0x00],
        b'e' => [0x00, 0x00, 0x3C, 0x66, 0x7E, 0x60, 0x3C, 0x00],
        b'f' => [0x1C, 0x30, 0x7C, 0x30, 0x30, 0x30, 0x30, 0x00],
        b'g' => [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x3C],
        b'h' => [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00],
        b'i' => [0x18, 0x00, 0x38, 0x18, 0x18, 0x18, 0x3C, 0x00],
        b'j' => [0x0C, 0x00, 0x1C, 0x0C, 0x0C, 0x0C, 0x6C, 0x38],
        b'k' => [0x60, 0x60, 0x66, 0x6C, 0x78, 0x6C, 0x66, 0x00],
        b'l' => [0x38, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00],
        b'm' => [0x00, 0x00, 0x66, 0x7F, 0x7F, 0x6B, 0x63, 0x00],
        b'n' => [0x00, 0x00, 0x7C, 0x66, 0x66, 0x66, 0x66, 0x00],
        b'o' => [0x00, 0x00, 0x3C, 0x66, 0x66, 0x66, 0x3C, 0x00],
        b'p' => [0x00, 0x00, 0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60],
        b'q' => [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x06],
        b'r' => [0x00, 0x00, 0x7C, 0x66, 0x60, 0x60, 0x60, 0x00],
        b's' => [0x00, 0x00, 0x3E, 0x60, 0x3C, 0x06, 0x7C, 0x00],
        b't' => [0x30, 0x30, 0x7C, 0x30, 0x30, 0x36, 0x1C, 0x00],
        b'u' => [0x00, 0x00, 0x66, 0x66, 0x66, 0x66, 0x3E, 0x00],
        b'v' => [0x00, 0x00, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00],
        b'w' => [0x00, 0x00, 0x63, 0x6B, 0x7F, 0x7F, 0x36, 0x00],
        b'x' => [0x00, 0x00, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x00],
        b'y' => [0x00, 0x00, 0x66, 0x66, 0x66, 0x3E, 0x06, 0x3C],
        b'z' => [0x00, 0x00, 0x7E, 0x0C, 0x18, 0x30, 0x7E, 0x00],
        _ => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    }
}
