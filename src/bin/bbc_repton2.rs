//! BBC Micro Repton 2 (1985, Tim Tyler / Superior Software) — Standalone Native Rust App.
//!
//! Separate standalone application sharing platform, audio, video, controller, and
//! function-key strip modules from the `bbc_repton` library crate, powered by a dedicated
//! persistent 16-screen RPG world engine (`src/bin/repton2/`).

mod repton2;

use std::time::{Duration, Instant};

#[cfg(not(target_os = "macos"))]
use minifb::MouseMode;
use minifb::{Key, KeyRepeat, MouseButton, ScaleMode, Window, WindowOptions};

use bbc_repton::audio::BbcAudio;
use bbc_repton::key_strip::{build_buttons, button_at, render_strip, render_strip_2x, StripAction};
#[cfg(target_os = "macos")]
use bbc_repton::{mac_icon, mac_window};
use bbc_repton::pad::Pad;
use bbc_repton::video::{WIN_H, WIN_W};

use crate::repton2::hires::{R2HiResRenderer, HIRES_H, HIRES_W};
use crate::repton2::world::{R2Input, Repton2Game};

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
        "REPTON 2 — Superior Software (1985 BBC Micro)",
        WIN_W,
        WIN_H,
        WindowOptions {
            resize: true,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        },
    )
    .expect("Failed to open Repton 2 window");

    window.set_background_color(0, 0, 0);
    window.set_target_fps(0);

    #[cfg(target_os = "macos")]
    {
        mac_icon::set_dock_icon_repton2();
        mac_window::configure_window(window.get_window_handle(), WIN_W as f64, WIN_H as f64);
    }

    let frame_dt = Duration::from_micros(20_000); // 50 Hz BBC Micro VSYNC
    let audio = BbcAudio::start();
    let mut game = Repton2Game::new();
    let mut pad = Pad::new();

    let mut hires_renderer: Option<R2HiResRenderer> = None;
    let mut hires_mode = false;
    let mut fb_lo = vec![0u32; WIN_W * WIN_H];
    let mut fb_hi: Vec<u32> = Vec::new();

    let mut prev_mouse_down = false;
    let mut prev_fullscreen = false;
    let mut prev_cmd_f = false;
    let mut fs_fix_countdown: u8 = 0;
    let mut flash_btn: Option<(usize, u8)> = None;
    let mut next_tick = Instant::now() + frame_dt;

    while window.is_open() {
        let now = Instant::now();
        if now < next_tick {
            std::thread::sleep(next_tick - now);
            next_tick += frame_dt;
        } else if now.duration_since(next_tick) > frame_dt * 4 {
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
        let cmd_down = window.is_key_down(Key::LeftSuper) || window.is_key_down(Key::RightSuper);

        #[cfg(target_os = "macos")]
        let cmd_f_down = cmd_down && mac_window::is_vk_held(0x03); // kVK_ANSI_F
        #[cfg(not(target_os = "macos"))]
        let cmd_f_down = cmd_down && window.is_key_down(Key::F);

        if cmd_f_down && !prev_cmd_f {
            dispatch_action(
                StripAction::ToggleFullscreen,
                &window,
                &mut game,
                &mut pad,
                &audio,
                &mut hires_mode,
            );
            flash_btn = Some((9, 8));
        }
        prev_cmd_f = cmd_f_down;

        let pad_input = pad.poll(matches!(game.mode, crate::repton2::world::R2Mode::Playing), false);

        let kb = R2Input {
            up: window.is_key_down(Key::Up) || window.is_key_down(Key::Semicolon),
            down: window.is_key_down(Key::Down) || window.is_key_down(Key::Slash),
            left: window.is_key_down(Key::Left) || window.is_key_down(Key::Z),
            right: window.is_key_down(Key::Right) || window.is_key_down(Key::X),
            space_pressed: window.is_key_pressed(Key::Space, KeyRepeat::No),
            return_pressed: window.is_key_pressed(Key::Enter, KeyRepeat::No),
            escape_pressed: window.is_key_pressed(Key::Escape, KeyRepeat::No),
            map_pressed: window.is_key_pressed(Key::M, KeyRepeat::No),
            save_pressed: window.is_key_pressed(Key::P, KeyRepeat::No),
            restart_pressed: window.is_key_pressed(Key::R, KeyRepeat::No),
            sound_on_pressed: window.is_key_pressed(Key::S, KeyRepeat::No),
            sound_off_pressed: window.is_key_pressed(Key::Q, KeyRepeat::No),
            music_on_pressed: window.is_key_pressed(Key::D, KeyRepeat::No),
            music_off_pressed: window.is_key_pressed(Key::W, KeyRepeat::No),
            left_pressed: window.is_key_pressed(Key::Left, KeyRepeat::No),
            right_pressed: window.is_key_pressed(Key::Right, KeyRepeat::No),
        };
        let input = if let Some(pi) = pad_input {
            R2Input {
                up: pi.up,
                down: pi.down,
                left: pi.left,
                right: pi.right,
                space_pressed: pi.space_pressed || kb.space_pressed,
                return_pressed: pi.return_pressed || kb.return_pressed,
                escape_pressed: pi.escape_pressed || kb.escape_pressed,
                map_pressed: pi.map_pressed || kb.map_pressed,
                save_pressed: pi.password_pressed || kb.save_pressed,
                restart_pressed: pi.restart_pressed || kb.restart_pressed,
                sound_on_pressed: kb.sound_on_pressed,
                sound_off_pressed: kb.sound_off_pressed,
                music_on_pressed: kb.music_on_pressed,
                music_off_pressed: kb.music_off_pressed,
                left_pressed: kb.left_pressed,
                right_pressed: kb.right_pressed,
            }
        } else {
            kb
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
                dispatch_action(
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

        let mouse_down = window.get_mouse_down(MouseButton::Left);
        if mouse_down && !prev_mouse_down {
            if let Some(idx) = hover {
                if btns[idx].enabled {
                    dispatch_action(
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
            let hr = hires_renderer.get_or_insert_with(R2HiResRenderer::new);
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

fn dispatch_action(
    action: StripAction,
    window: &Window,
    game: &mut Repton2Game,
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
