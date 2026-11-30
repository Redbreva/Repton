//! BBC Micro Repton (1985, Tim Tyler / Superior Software) — Standalone Native Rust Edition.

pub use bbc_repton::{assets, audio, key_strip, pad, soundscape, video};
#[cfg(target_os = "macos")]
pub use bbc_repton::{gc_pad, mac_font, mac_icon, mac_objc, mac_window};

mod game;
mod game_r3;
mod hires;
mod progress;
mod repton3;

use std::time::{Duration, Instant};

#[cfg(not(target_os = "macos"))]
use minifb::MouseMode;
use minifb::{Key, KeyRepeat, MouseButton, ScaleMode, Window, WindowOptions};

use crate::audio::BbcAudio;
use crate::game::{InputState, ReptonGame};
use crate::hires::{HiResRenderer, HIRES_H, HIRES_W};
use crate::key_strip::{build_buttons, button_at, render_strip, render_strip_2x, StripAction};
use crate::pad::Pad;
use crate::video::{WIN_H, WIN_W};

const F_KEYS: [Key; 12] = [
    Key::F1,
    Key::F2,
    Key::F3,
    Key::F4,
    Key::F5,
    Key::F6,
    Key::F7,
    Key::F8,
    Key::F9,
    Key::F10,
    Key::F11,
    Key::F12,
];

fn main() {
    let mut window = Window::new(
        "REPTON + — BBC Micro Repton 1 & Repton 3 (Superior Software)",
        WIN_W,
        WIN_H,
        WindowOptions {
            resize: true,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .expect("Failed to open window");

    window.set_background_color(0, 0, 0);
    // Disable minifb's internal sleep so our single drift-free 50 Hz pacer owns frame timing
    window.set_target_fps(0);

    #[cfg(target_os = "macos")]
    {
        mac_icon::set_dock_icon();
        mac_window::configure_window(window.get_window_handle(), WIN_W as f64, WIN_H as f64);
    }

    let frame_dt = Duration::from_micros(20_000); // 50.00 Hz BBC Micro VSYNC cadence
    let audio = BbcAudio::start();
    let mut game = ReptonGame::new();
    let mut pad = Pad::new();

    // Lazy-initialise Hi-Res renderer & 2× Retina buffer on first F12 switch for instant startup
    let mut hires_renderer: Option<HiResRenderer> = None;
    let mut hires_mode = false;
    let mut fb_lo = vec![0u32; WIN_W * WIN_H];
    let mut fb_hi: Vec<u32> = Vec::new();

    let mut prev_mouse_down = false;
    let mut prev_fullscreen = false;
    let mut prev_cmd_f = false;
    let mut prev_cmd_v = false;
    let mut fs_fix_countdown: u8 = 0;
    let mut flash_btn: Option<(usize, u8)> = None;
    let mut next_tick = Instant::now() + frame_dt;

    while window.is_open() {
        let now = Instant::now();
        if now < next_tick {
            std::thread::sleep(next_tick - now);
            next_tick += frame_dt;
        } else if now.duration_since(next_tick) > frame_dt * 4 {
            // Re-anchor cleanly after macOS app sleep / resize drag stall
            next_tick = now + frame_dt;
        } else {
            next_tick += frame_dt;
        }

        #[cfg(target_os = "macos")]
        let fullscreen = mac_window::is_fullscreen(window.get_window_handle());
        #[cfg(not(target_os = "macos"))]
        let fullscreen = false;

        if prev_fullscreen && !fullscreen {
            fs_fix_countdown = 12;
        }
        prev_fullscreen = fullscreen;
        if fs_fix_countdown > 0 {
            fs_fix_countdown -= 1;
            #[cfg(target_os = "macos")]
            if !fullscreen && (fs_fix_countdown == 11 || fs_fix_countdown == 0) {
                mac_window::fix_after_fullscreen_exit(
                    window.get_window_handle(),
                    WIN_W as f64,
                    WIN_H as f64,
                );
            }
        }

        #[cfg(target_os = "macos")]
        let cmd_down = mac_window::is_cmd_held()
            || window.is_key_down(Key::LeftSuper)
            || window.is_key_down(Key::RightSuper);
        #[cfg(not(target_os = "macos"))]
        let cmd_down =
            window.is_key_down(Key::LeftSuper) || window.is_key_down(Key::RightSuper);

        #[cfg(target_os = "macos")]
        let cmd_f_now = mac_window::is_cmd_key_held(window.get_window_handle(), mac_window::K_VK_ANSI_F);
        #[cfg(not(target_os = "macos"))]
        let cmd_f_now = {
            let ctrl_down =
                window.is_key_down(Key::LeftCtrl) || window.is_key_down(Key::RightCtrl);
            cmd_down && !ctrl_down && window.is_key_down(Key::F)
        };
        let cmd_f_pressed = cmd_f_now && !prev_cmd_f;
        prev_cmd_f = cmd_f_now;

        #[cfg(target_os = "macos")]
        let cmd_v_now = mac_window::is_cmd_key_held(window.get_window_handle(), mac_window::K_VK_ANSI_V);
        #[cfg(not(target_os = "macos"))]
        let cmd_v_now = false;
        let cmd_v_pressed = cmd_v_now && !prev_cmd_v;
        prev_cmd_v = cmd_v_now;

        if cmd_f_pressed {
            dispatch_strip_action(
                StripAction::ToggleFullscreen,
                &window,
                &mut game,
                &mut pad,
                &audio,
                &mut hires_mode,
            );
            flash_btn = Some((9, 8));
        }

        let pad_input = pad.poll(
            matches!(game.mode, crate::game::GameMode::Playing),
            matches!(game.mode, crate::game::GameMode::PasswordEntry),
        );

        if game.is_text_entry() {
            if cmd_v_pressed {
                #[cfg(target_os = "macos")]
                if let Some(clip) = mac_window::read_clipboard_string() {
                    for ch in clip.trim().chars() {
                        if ch != '\n' && ch != '\r' {
                            game.push_text_char(ch);
                        }
                    }
                }
            } else if !cmd_down {
                handle_text_entry_keys(&window, &mut game, &audio);
            }
            if game.mode == crate::game::GameMode::PasswordEntry {
                let up = window.is_key_down(Key::Up)
                    || pad_input.as_ref().is_some_and(|p| p.up);
                let down = window.is_key_down(Key::Down)
                    || pad_input.as_ref().is_some_and(|p| p.down);
                let left = window.is_key_down(Key::Left)
                    || pad_input.as_ref().is_some_and(|p| p.left);
                let right = window.is_key_down(Key::Right)
                    || pad_input.as_ref().is_some_and(|p| p.right);
                let launch = pad_input.as_ref().is_some_and(|p| p.space_pressed);
                let cancel = window.is_key_pressed(Key::Escape, KeyRepeat::No)
                    || window.is_key_pressed(Key::F4, KeyRepeat::No)
                    || pad_input.as_ref().is_some_and(|p| p.escape_pressed);
                game.handle_password_nav(up, down, left, right, launch, cancel, &audio);
            }
            if window.is_key_pressed(Key::F10, KeyRepeat::No) {
                dispatch_strip_action(
                    StripAction::ToggleFullscreen,
                    &window,
                    &mut game,
                    &mut pad,
                    &audio,
                    &mut hires_mode,
                );
                flash_btn = Some((9, 8));
            }
            if window.is_key_pressed(Key::F12, KeyRepeat::No) {
                dispatch_strip_action(
                    StripAction::ToggleHiRes,
                    &window,
                    &mut game,
                    &mut pad,
                    &audio,
                    &mut hires_mode,
                );
                flash_btn = Some((11, 8));
            }
        } else {
            let kb_input = read_game_input(&window);
            let input = if let Some(pi) = pad_input {
                InputState {
                    up: pi.up,
                    down: pi.down,
                    left: pi.left,
                    right: pi.right,
                    space_pressed: pi.space_pressed || kb_input.space_pressed,
                    return_pressed: pi.return_pressed || kb_input.return_pressed,
                    escape_pressed: pi.escape_pressed || kb_input.escape_pressed,
                    map_pressed: pi.map_pressed || kb_input.map_pressed,
                    password_pressed: pi.password_pressed || kb_input.password_pressed,
                    restart_pressed: pi.restart_pressed || kb_input.restart_pressed,
                    sound_on_pressed: pi.sound_on_pressed || kb_input.sound_on_pressed,
                    sound_off_pressed: pi.sound_off_pressed || kb_input.sound_off_pressed,
                    music_on_pressed: pi.music_on_pressed || kb_input.music_on_pressed,
                    music_off_pressed: pi.music_off_pressed || kb_input.music_off_pressed,
                }
            } else {
                kb_input
            };
            game.tick_vsync(&input, &audio);

            let strip_st = game.strip_state(
                pad.connected,
                pad.use_controller,
                pad.active_style(),
                fullscreen,
                hires_mode,
            );
            let btns = build_buttons(&strip_st);
            for (idx, &k) in F_KEYS.iter().enumerate() {
                if window.is_key_pressed(k, KeyRepeat::No) && btns[idx].enabled {
                    dispatch_strip_action(
                        btns[idx].action,
                        &window,
                        &mut game,
                        &mut pad,
                        &audio,
                        &mut hires_mode,
                    );
                    flash_btn = Some((idx, 8));
                }
            }
        }

        #[cfg(target_os = "macos")]
        let fb_mouse = mac_window::mouse_in_content(window.get_window_handle())
            .and_then(|(mx, my, cw, ch)| map_mouse_to_fb(mx, my, cw, ch));
        #[cfg(not(target_os = "macos"))]
        let fb_mouse = {
            let (win_w, win_h) = window.get_size();
            window
                .get_mouse_pos(MouseMode::Discard)
                .and_then(|(mx, my)| map_mouse_to_fb(mx, my, win_w as f32, win_h as f32))
        };
        let hover = fb_mouse.and_then(|(fx, fy)| button_at(fx, fy));
        let hovered_col_tab =
            fb_mouse.and_then(|(fx, fy)| game.collection_tab_at(fx, fy, hires_mode));
        game.hovered_collection_tab = hovered_col_tab;
        let hovered_pack_tab =
            fb_mouse.and_then(|(fx, fy)| game.pack_tab_at(fx, fy, hires_mode));
        game.hovered_pack_tab = hovered_pack_tab;
        let hovered_pw_row =
            fb_mouse.and_then(|(fx, fy)| game.password_row_at(fx, fy, hires_mode));
        game.set_hovered_password_row(hovered_pw_row);

        let mouse_down = window.get_mouse_down(MouseButton::Left);
        if mouse_down && !prev_mouse_down {
            if let Some(col) = hovered_col_tab {
                game.select_browsing_collection(col);
            } else if let Some(tab) = hovered_pack_tab {
                game.select_browsing_pack(tab);
            } else if let Some(lvl) = hovered_pw_row {
                game.launch_level(game.browsing_pack_idx, lvl, &audio);
            } else if let Some(idx) = hover {
                let strip_st = game.strip_state(
                    pad.connected,
                    pad.use_controller,
                    pad.active_style(),
                    fullscreen,
                    hires_mode,
                );
                let btns = build_buttons(&strip_st);
                if btns[idx].enabled {
                    dispatch_strip_action(
                        btns[idx].action,
                        &window,
                        &mut game,
                        &mut pad,
                        &audio,
                        &mut hires_mode,
                    );
                    flash_btn = Some((idx, 8));
                }
            }
        }
        prev_mouse_down = mouse_down;

        let active_flash = if let Some((idx, rem)) = flash_btn {
            flash_btn = if rem > 1 { Some((idx, rem - 1)) } else { None };
            Some(idx)
        } else {
            None
        };

        let strip_st = game.strip_state(
            pad.connected,
            pad.use_controller,
            pad.active_style(),
            fullscreen,
            hires_mode,
        );
        let update_res = if hires_mode {
            if fb_hi.is_empty() {
                fb_hi.resize(HIRES_W * HIRES_H, 0);
            }
            let hr = hires_renderer.get_or_insert_with(HiResRenderer::new);
            hr.render(&game, &mut fb_hi);
            render_strip_2x(&mut fb_hi, &strip_st, hover, active_flash);
            window.update_with_buffer(&fb_hi, HIRES_W, HIRES_H)
        } else {
            game.screen.present(&mut fb_lo);
            render_strip(&mut fb_lo, &strip_st, hover, active_flash);
            window.update_with_buffer(&fb_lo, WIN_W, WIN_H)
        };
        if update_res.is_err() {
            break;
        }
    }
}

fn dispatch_strip_action(
    action: StripAction,
    window: &Window,
    game: &mut ReptonGame,
    pad: &mut Pad,
    audio: &BbcAudio,
    hires_mode: &mut bool,
) {
    match action {
        StripAction::ToggleController => pad.toggle_mode(),
        StripAction::ToggleFullscreen => {
            #[cfg(target_os = "macos")]
            mac_window::toggle_fullscreen(window.get_window_handle());
            #[cfg(not(target_os = "macos"))]
            let _ = window;
        }
        StripAction::ToggleHiRes => {
            *hires_mode = !*hires_mode;
            audio.set_hires(*hires_mode);
        }
        other => game.handle_strip_action(other, audio),
    }
}

/// Map window-space mouse coordinates into the `WIN_W × WIN_H` framebuffer space,
/// accounting for `ScaleMode::AspectRatioStretch` letterboxing / pillarboxing.
fn map_mouse_to_fb(mx: f32, my: f32, win_w: f32, win_h: f32) -> Option<(f32, f32)> {
    if win_w <= 0.0 || win_h <= 0.0 {
        return None;
    }
    let buf_aspect = WIN_W as f32 / WIN_H as f32;
    let win_aspect = win_w / win_h;
    let (ox, oy, rw, rh) = if buf_aspect > win_aspect {
        let rh = win_w / buf_aspect;
        (0.0, (win_h - rh) * 0.5, win_w, rh)
    } else {
        let rw = win_h * buf_aspect;
        ((win_w - rw) * 0.5, 0.0, rw, win_h)
    };
    let fx = (mx - ox) * (WIN_W as f32 / rw);
    let fy = (my - oy) * (WIN_H as f32 / rh);
    if fx >= 0.0 && fx < WIN_W as f32 && fy >= 0.0 && fy < WIN_H as f32 {
        Some((fx, fy))
    } else {
        None
    }
}

/// Map `minifb::Key` to its macOS virtual keycode so we can verify actual hardware key state
/// via CoreGraphics (`CGEventSourceKeyState`). Prevents ghost repeats or stuck keys whenever
/// macOS AppKit swallows `keyUp:` after any `Cmd+<key>` shortcut (`Cmd+V`, `Cmd+Z`, `Cmd+F`, etc.).
#[cfg(target_os = "macos")]
fn key_to_macos_vk(key: Key) -> Option<u16> {
    let vk = match key {
        Key::A => 0x00,
        Key::S => 0x01,
        Key::D => 0x02,
        Key::F => 0x03,
        Key::H => 0x04,
        Key::G => 0x05,
        Key::Z => 0x06,
        Key::X => 0x07,
        Key::C => 0x08,
        Key::V => 0x09,
        Key::B => 0x0B,
        Key::Q => 0x0C,
        Key::W => 0x0D,
        Key::E => 0x0E,
        Key::R => 0x0F,
        Key::Y => 0x10,
        Key::T => 0x11,
        Key::Key1 => 0x12,
        Key::Key2 => 0x13,
        Key::Key3 => 0x14,
        Key::Key4 => 0x15,
        Key::Key6 => 0x16,
        Key::Key5 => 0x17,
        Key::Key9 => 0x19,
        Key::Key7 => 0x1A,
        Key::Minus => 0x1B,
        Key::Key8 => 0x1C,
        Key::Key0 => 0x1D,
        Key::O => 0x1F,
        Key::U => 0x20,
        Key::I => 0x22,
        Key::P => 0x23,
        Key::L => 0x25,
        Key::J => 0x26,
        Key::K => 0x28,
        Key::Semicolon => 0x29,
        Key::Comma => 0x2B,
        Key::Slash => 0x2C,
        Key::N => 0x2D,
        Key::M => 0x2E,
        Key::Period => 0x2F,
        Key::Space => 0x31,
        Key::Backspace => 0x33,
        Key::Delete => 0x75,
        Key::Left => 0x7B,
        Key::Right => 0x7C,
        Key::Down => 0x7D,
        Key::Up => 0x7E,
        _ => return None,
    };
    Some(vk)
}

#[inline]
fn is_physically_held(key: Key) -> bool {
    #[cfg(target_os = "macos")]
    {
        if let Some(vk) = key_to_macos_vk(key) {
            return mac_window::is_vk_held(vk);
        }
    }
    let _ = key;
    true
}

#[inline]
fn key_down_real(window: &Window, key: Key) -> bool {
    window.is_key_down(key) && is_physically_held(key)
}

fn read_game_input(window: &Window) -> InputState {
    InputState {
        up: key_down_real(window, Key::Up) || key_down_real(window, Key::Semicolon),
        down: key_down_real(window, Key::Down) || key_down_real(window, Key::Slash),
        left: key_down_real(window, Key::Left) || key_down_real(window, Key::Z),
        right: key_down_real(window, Key::Right) || key_down_real(window, Key::X),

        space_pressed: window.is_key_pressed(Key::Space, KeyRepeat::No),
        return_pressed: window.is_key_pressed(Key::Enter, KeyRepeat::No),
        escape_pressed: window.is_key_pressed(Key::Escape, KeyRepeat::No),
        map_pressed: window.is_key_pressed(Key::M, KeyRepeat::No),
        password_pressed: window.is_key_pressed(Key::P, KeyRepeat::No),
        restart_pressed: window.is_key_pressed(Key::R, KeyRepeat::No),
        sound_on_pressed: window.is_key_pressed(Key::S, KeyRepeat::No),
        sound_off_pressed: window.is_key_pressed(Key::Q, KeyRepeat::No),
        music_on_pressed: window.is_key_pressed(Key::D, KeyRepeat::No),
        music_off_pressed: window.is_key_pressed(Key::W, KeyRepeat::No),
    }
}

fn handle_text_entry_keys(window: &Window, game: &mut ReptonGame, audio: &BbcAudio) {
    if window.is_key_pressed(Key::Enter, KeyRepeat::No) {
        game.submit_text(audio);
        return;
    }
    if (window.is_key_pressed(Key::Backspace, KeyRepeat::Yes) && is_physically_held(Key::Backspace))
        || (window.is_key_pressed(Key::Delete, KeyRepeat::Yes) && is_physically_held(Key::Delete))
    {
        game.backspace_text();
        return;
    }

    let shift = window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
    let keys = window.get_keys_pressed(KeyRepeat::Yes);
    for k in keys {
        if !is_physically_held(k) {
            continue;
        }
        if let Some(ch) = key_to_ascii(k, shift) {
            game.push_text_char(ch);
        }
    }
}

fn key_to_ascii(key: Key, shift: bool) -> Option<char> {
    let ch = match key {
        Key::A => if shift { 'A' } else { 'a' },
        Key::B => if shift { 'B' } else { 'b' },
        Key::C => if shift { 'C' } else { 'c' },
        Key::D => if shift { 'D' } else { 'd' },
        Key::E => if shift { 'E' } else { 'e' },
        Key::F => if shift { 'F' } else { 'f' },
        Key::G => if shift { 'G' } else { 'g' },
        Key::H => if shift { 'H' } else { 'h' },
        Key::I => if shift { 'I' } else { 'i' },
        Key::J => if shift { 'J' } else { 'j' },
        Key::K => if shift { 'K' } else { 'k' },
        Key::L => if shift { 'L' } else { 'l' },
        Key::M => if shift { 'M' } else { 'm' },
        Key::N => if shift { 'N' } else { 'n' },
        Key::O => if shift { 'O' } else { 'o' },
        Key::P => if shift { 'P' } else { 'p' },
        Key::Q => if shift { 'Q' } else { 'q' },
        Key::R => if shift { 'R' } else { 'r' },
        Key::S => if shift { 'S' } else { 's' },
        Key::T => if shift { 'T' } else { 't' },
        Key::U => if shift { 'U' } else { 'u' },
        Key::V => if shift { 'V' } else { 'v' },
        Key::W => if shift { 'W' } else { 'w' },
        Key::X => if shift { 'X' } else { 'x' },
        Key::Y => if shift { 'Y' } else { 'y' },
        Key::Z => if shift { 'Z' } else { 'z' },
        Key::Key0 => if shift { ')' } else { '0' },
        Key::Key1 => if shift { '!' } else { '1' },
        Key::Key2 => if shift { '"' } else { '2' },
        Key::Key3 => if shift { '#' } else { '3' },
        Key::Key4 => if shift { '$' } else { '4' },
        Key::Key5 => if shift { '%' } else { '5' },
        Key::Key6 => if shift { '^' } else { '6' },
        Key::Key7 => if shift { '&' } else { '7' },
        Key::Key8 => if shift { '*' } else { '8' },
        Key::Key9 => if shift { '(' } else { '9' },
        Key::Space => ' ',
        Key::Minus => '-',
        Key::Period => '.',
        Key::Comma => ',',
        Key::Slash => '/',
        Key::Semicolon => if shift { ':' } else { ';' },
        _ => return None,
    };
    Some(ch)
}
