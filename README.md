# BBC Micro Repton (1985) — Native Rust Edition

A standalone, feature-complete native Rust conversion of **Superior Software's Repton** (originally written by Tim Tyler in 1985 for the BBC Micro), built directly from the documented 6502 disassembly at [ajgbarnes/bbc-micro-repton](https://github.com/ajgbarnes/bbc-micro-repton).

## Features
- **Authentic BBC Micro MODE 5 graphics**: All 4,160 bytes of original sprite/tile RAM, 32-column hardware-scrolled viewport (with 4:3 CRT aspect ratio), custom bitmap font, brick-built REPTON logo, pixel-dissolve screen transitions, mini-maps (Screens A–H), and the `"REPTON has been FINISHED"` completion banner.
- **Authentic BBC Micro SN76489 sound & music**: Real-time 4-channel SN76489 + MOS `SOUND`/`ENVELOPE` synthesis via CoreAudio (`cpal`), including the 52-note intro fanfare, 3-channel in-game music (balanced at 50% volume relative to full-volume SFX), diamond chimes, distance-scaled rock/egg falling noise, death crunch, monster crush, and low-time warning beeps.
- **All 12 original screens (A–L)** decoded from the original 5-bit compressed map bitstream, with authentic passwords, level palettes, rock/egg physics, egg hatching & chasing monsters, keys & safes, 6000 countdown timer, and 8-entry high score table.
- **4× Hi-Res Mode (`F12`)**: Live-toggleable **2× Retina (`1920 × 1664`)** Hi-Res mode with `128×128` individual sprite PNGs in `assets/sprites/`, illustrated banners in `assets/screens/` inspired by the 1985 Superior Software Repton flyers, 3D Blinn-Phong raymarched character and object sprites (Repton, Monster, Rock, Safe, Key, Diamond, Eggs), and razor-sharp native macOS CoreText typography (`Avenir Next`).

![BBC Micro Repton 4× Hi-Res Mode](assets/screenshots/hires_mode.jpg)

- **Modern Polyphonic Warm Soundscape (Hi-Res Mode)**: Switching to Hi-Res mode (`F12`) seamlessly switches audio to a stereo 28-voice polyphonic synth driven by the original Repton score — featuring a warm singing lead, octave-lower lush harmony pad, deep analog bass, subtle evolving ambient bed, damped stereo reverb, and modernized stereo sound effects (music balanced at 50% volume, SFX at 100%).
- **Interactive Map View with Position Marker (`M` / `F3` / `Y` / `Triangle`)**: Accessible directly from in-game or the Status menu on Screens A–H, displaying a pulsing current-position marker for Repton in both Hi-Res and BBC modes and returning straight to gameplay when closed.
- **Resizable Window & Full Screen (`F10` / `Cmd+F`)**: Smooth macOS aspect-ratio-locked window resizing (`960:832`) plus `F10` / `Cmd+F` / `Ctrl+Cmd+F` native macOS Full Screen toggle with full mouse-mapped function strip support.
- **Native macOS App & Dock Icon**: Includes a custom 1024×1024 macOS icon (`assets/AppIcon.png` / `assets/AppIcon.icns`) set automatically in the Dock at runtime and packaged into `BBC Repton.app` via `./bundle_app.sh`.
- **Persistent Progress, Passwords & Level Select (`P` / `F4`)**: Automatically saves completed screens, discovered passwords, and the 8-entry high score table to `~/Library/Application Support/BBC Repton/progress.txt`. Pressing `P` or `F4` opens the unified Passwords screen (in both Hi-Res and BBC views) with manual password entry, a clickable Play (`▶`) button on every unlocked screen, pre-selection on the first uncompleted screen, and `ESC` / `F4` to exit cleanly.
- **Built-in 12-key Function Key Strip** (`F1`–`F12`) at the bottom of the game window (clickable with mouse or triggered via `F1`–`F12`), dynamically displaying Xbox or custom PlayStation button glyphs when Controller mode is active, including `F4` Passwords & Level Select, `F9` Controller/Keyboard toggle, `F10` Full Screen toggle, and `F12` Hi-Res/BBC View toggle.

## Download & Running on macOS (Apple Silicon / M3)

### Prebuilt macOS App (Recommended)
Download the latest release (`BBC_Repton_v0.5_macOS_AppleSilicon.zip`) from the [GitHub Releases](https://github.com/Redbreva/BBC_Repton/releases/tag/v0.5) page, unzip, and move `BBC Repton.app` to `/Applications`.

### Build from Source

```bash
cargo run --release
```

Or build the standalone macOS app bundle (`BBC Repton.app`):

```bash
./bundle_app.sh
open "BBC Repton.app"
```

## Controls

| Action | Authentic BBC Key | Modern / Strip Key |
|---|---|---|
| Move Up | `:` (or `;`) | `↑` |
| Move Down | `/` | `↓` |
| Move Left | `Z` | `←` |
| Move Right | `X` | `→` |
| Play / Resume | `SPACE` | `F1` |
| Pause / Status Screen | `RETURN` | `F2` |
| Mini-Map (Screens A–H) | `M` | `F3` |
| Passwords & Level Select | `P` | `F4` *(type password or click `▶` on any unlocked screen)* |
| Sound On / Off | `S` / `Q` | `F5` (toggle) |
| Music On / Off | `D` / `W` | `F6` (toggle) |
| Kill Repton (if trapped) | `ESCAPE` | `F7` *(in-game only)* |
| Restart Game | `R` | `F8` |
| Controller / Keyboard Toggle | — | `F9` *(Xbox & PS5 DualSense / DualShock)* |
| Full Screen / Window Toggle | — | `F10` / `Cmd+F` |
| Hi-Res / BBC View Toggle | — | `F12` *(switches graphics & audio)* |

### Controller Controls (Xbox & PS5 DualSense / PS4 DualShock)

Supports both Bluetooth (via macOS `GameController.framework`) and USB (`gilrs`). Automatically switches to Controller mode when connected; toggle anytime with **`F9`** (or click `F9` on the strip). Keyboard shortcut keys (`M`, `P`, `R`, `SPACE`, `RETURN`, etc.) remain active while using a controller.

- **D-Pad / Left Stick**: Move Repton *(D-Pad for crisp digital taps; Left Stick tuned with a `0.40` null zone, smoothing, axis dominance, and hold debounce)*
- **A / Cross**: Play / Resume / Close Map / Continue (`SPACE`)
- **B / Circle**: Status / Pause Screen (`RETURN`)
- **Start / Options**: Status / Pause (in game) or Play (on menus)
- **Y / Triangle**: Toggle Mini-Map (in-game & menu, Screens A–H)
- **LB + RB / L1 + R1**: Kill Repton (`ESCAPE`) — press both shoulder buttons together
