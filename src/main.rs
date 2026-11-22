//! BBC Micro Repton (1985, Tim Tyler / Superior Software) — Standalone Native Rust Edition.

mod assets;
mod audio;
mod game;
#[cfg(target_os = "macos")]
mod gc_pad;
mod hires;
mod key_strip;
#[cfg(target_os = "macos")]
mod mac_font;
#[cfg(target_os = "macos")]
mod mac_icon;
#[cfg(target_os = "macos")]
mod mac_window;
mod pad;
mod soundscape;
mod video;

use std::time::{Duration, Instant};

use minifb::{Key, KeyRepeat, MouseButton, MouseMode, ScaleMode, Window, WindowOptions};

use crate::audio::BbcAudio;
use crate::game::{InputState, ReptonGame};
use crate::hires::{HiResRenderer, HIRES_H, HIRES_W};
use crate::key_strip::{build_buttons, button_at, render_strip, render_strip_2x, StripAction};
use crate::pad::Pad;
use crate::video::{WIN_H, WIN_W};

fn main() {
    let mut window = Window::new(
        "REPTON — Superior Software (1985 BBC Micro)",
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

    #[cfg(target_os = "macos")]
    {
        mac_icon::set_dock_icon();
        mac_window::configure_window(window.get_window_handle(), WIN_W as f64, WIN_H as f64);
    }

    // 50 Hz BBC Micro VSYNC cadence
    let frame_dt = Duration::from_micros(20_000);
    window.set_target_fps(50);

    let audio = BbcAudio::start();
    let mut game = ReptonGame::new();
    let mut pad = Pad::new();
    let mut hires_renderer = HiResRenderer::new();
    let mut hires_mode = false;
    let mut fb_lo = vec![0u32; WIN_W * WIN_H];
    let mut fb_hi = vec![0u32; HIRES_W * HIRES_H];

    let mut prev_mouse_down = false;
    let mut prev_fullscreen = false;
    let mut fs_fix_countdown: u8 = 0;
    let mut flash_btn: Option<(usize, u8)> = None;
    let mut next_tick = Instant::now();

    while window.is_open() {
        let now = Instant::now();
        if now < next_tick {
            std::thread::sleep(next_tick - now);
        }
        next_tick = Instant::now() + frame_dt;

        #[cfg(target_os = "macos")]
        let fullscreen = mac_window::is_fullscreen(window.get_window_handle());
        #[cfg(not(target_os = "macos"))]
        let fullscreen = false;

        // When exiting macOS Full Screen, re-sync contentView & MTKView frames so no white band appears
        if prev_fullscreen && !fullscreen {
            fs_fix_countdown = 12; // Re-sync across the end of the macOS exit animation (~240ms)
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

        // Poll connected Xbox / PS5 DualSense / DualShock controller
        let pad_input = pad.poll(game.mode);

        // Handle text input mode vs normal game/menu controls
        if game.is_text_entry() {
            handle_text_entry_keys(&window, &mut game, &audio);
            if window.is_key_pressed(Key::F11, KeyRepeat::No) {
                #[cfg(target_os = "macos")]
                mac_window::toggle_fullscreen(window.get_window_handle());
                flash_btn = Some((10, 8));
            }
            if window.is_key_pressed(Key::F12, KeyRepeat::No) {
                hires_mode = !hires_mode;
                audio.set_hires(hires_mode);
                flash_btn = Some((11, 8));
            }
        } else {
            let kb_input = read_game_input(&window);
            let input = if let Some(pi) = pad_input {
                // Keep controller movement active, while still allowing keyboard shortcut keys (M, P, R, etc.)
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

            // Handle F1..F12 keyboard presses mapped to the 12-key strip
            let f_keys = [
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
            let strip_st =
                game.strip_state(pad.connected, pad.use_controller, fullscreen, hires_mode);
            let btns = build_buttons(&strip_st);
            for (idx, &k) in f_keys.iter().enumerate() {
                if window.is_key_pressed(k, KeyRepeat::No) && btns[idx].enabled {
                    match btns[idx].action {
                        StripAction::ToggleController => pad.toggle_mode(),
                        StripAction::ToggleFullscreen => {
                            #[cfg(target_os = "macos")]
                            mac_window::toggle_fullscreen(window.get_window_handle());
                        }
                        StripAction::ToggleHiRes => {
                            hires_mode = !hires_mode;
                            audio.set_hires(hires_mode);
                        }
                        action => game.handle_strip_action(action, &audio),
                    }
                    flash_btn = Some((idx, 8));
                }
            }
        }

        // Mouse interaction with the bottom 12-key function strip (mapped for resized / fullscreen windows)
        let (win_w, win_h) = window.get_size();
        let hover = window
            .get_mouse_pos(MouseMode::Discard)
            .and_then(|(mx, my)| map_mouse_to_fb(mx, my, win_w as f32, win_h as f32))
            .and_then(|(fx, fy)| button_at(fx, fy));
        let mouse_down = window.get_mouse_down(MouseButton::Left);
        if mouse_down && !prev_mouse_down {
            if let Some(idx) = hover {
                let strip_st =
                    game.strip_state(pad.connected, pad.use_controller, fullscreen, hires_mode);
                let btns = build_buttons(&strip_st);
                if btns[idx].enabled {
                    match btns[idx].action {
                        StripAction::ToggleController => pad.toggle_mode(),
                        StripAction::ToggleFullscreen => {
                            #[cfg(target_os = "macos")]
                            mac_window::toggle_fullscreen(window.get_window_handle());
                        }
                        StripAction::ToggleHiRes => {
                            hires_mode = !hires_mode;
                            audio.set_hires(hires_mode);
                        }
                        action => game.handle_strip_action(action, &audio),
                    }
                    flash_btn = Some((idx, 8));
                }
            }
        }
        prev_mouse_down = mouse_down;

        let active_flash = if let Some((idx, rem)) = flash_btn {
            if rem > 1 {
                flash_btn = Some((idx, rem - 1));
            } else {
                flash_btn = None;
            }
            Some(idx)
        } else {
            None
        };

        // Render BBC MODE 5 (960×832) or 2× Retina Hi-Res (1920×1664) + 12-key function strip
        let strip_st = game.strip_state(pad.connected, pad.use_controller, fullscreen, hires_mode);
        if hires_mode {
            hires_renderer.render(&game, &mut fb_hi);
            render_strip_2x(&mut fb_hi, &strip_st, hover, active_flash);
            window
                .update_with_buffer(&fb_hi, HIRES_W, HIRES_H)
                .expect("Failed to update Hi-Res window framebuffer");
        } else {
            game.screen.present(&mut fb_lo);
            render_strip(&mut fb_lo, &strip_st, hover, active_flash);
            window
                .update_with_buffer(&fb_lo, WIN_W, WIN_H)
                .expect("Failed to update window framebuffer");
        }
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

fn read_game_input(window: &Window) -> InputState {
    InputState {
        // Authentic BBC keys (: / Z X) + Mac-friendly Semicolon + Arrow keys
        up: window.is_key_down(Key::Up) || window.is_key_down(Key::Semicolon),
        down: window.is_key_down(Key::Down) || window.is_key_down(Key::Slash),
        left: window.is_key_down(Key::Left) || window.is_key_down(Key::Z),
        right: window.is_key_down(Key::Right) || window.is_key_down(Key::X),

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
    if window.is_key_pressed(Key::Backspace, KeyRepeat::Yes)
        || window.is_key_pressed(Key::Delete, KeyRepeat::Yes)
    {
        game.backspace_text();
        return;
    }

    let shift = window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
    let keys = window.get_keys_pressed(KeyRepeat::Yes);
    for k in keys {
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
