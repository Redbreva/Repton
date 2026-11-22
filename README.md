# BBC Micro Repton (1985) — Native Rust Edition

A standalone, feature-complete native Rust conversion of **Superior Software's Repton** (originally written by Tim Tyler in 1985 for the BBC Micro), built directly from the documented 6502 disassembly at [ajgbarnes/bbc-micro-repton](https://github.com/ajgbarnes/bbc-micro-repton).

## Features
- **Authentic BBC Micro MODE 5 graphics**: All 4,160 bytes of original sprite/tile RAM, 32-column hardware-scrolled viewport (with 4:3 CRT aspect ratio), custom bitmap font, brick-built REPTON logo, pixel-dissolve screen transitions, mini-maps (Screens A–H), and the `"REPTON has been FINISHED"` completion banner.
- **Authentic BBC Micro SN76489 sound & music**: Real-time 4-channel SN76489 + MOS `SOUND`/`ENVELOPE` synthesis via CoreAudio (`cpal`), including the 52-note intro fanfare, 3-channel in-game music, diamond chimes, distance-scaled rock/egg falling noise, death crunch, monster crush, and low-time warning beeps.
- **All 12 original screens (A–L)** decoded from the original 5-bit compressed map bitstream, with authentic passwords, level palettes, rock/egg physics, egg hatching & chasing monsters, keys & safes, 6000 countdown timer, and 8-entry high score table.
- **Built-in 12-key Function Key Strip** (`F1`–`F12`) at the bottom of the game window (clickable with mouse or triggered via `F1`–`F12`), with `F12` reserved for a future **Hi-Res** toggle.

## Running on macOS (Apple Silicon / M3)

```bash
cargo run --release
```

Or run the compiled standalone binary directly:

```bash
./target/release/bbc_repton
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
| Enter Password (new game) | `P` | `F4` |
| Sound On / Off | `S` / `Q` | `F5` (toggle) |
| Music On / Off | `D` / `W` | `F6` (toggle) |
| Kill Repton (if trapped) | `ESCAPE` | `F7` |
| Restart Game | `R` | `F8` |
| Controller / Keyboard Toggle | — | `F9` *(Xbox & PS5 DualSense / DualShock)* |
| Hi-Res Toggle | — | `F12` *(reserved)* |

### Controller Controls (Xbox & PS5 DualSense / PS4 DualShock)

Supports both Bluetooth (via macOS `GameController.framework`) and USB (`gilrs`). Automatically switches to Controller mode when connected; toggle anytime with **`F9`** (or click `F9` on the strip).

- **D-Pad / Left Stick**: Move Repton
- **A / Cross**: Play / Resume / Close Map / Continue (`SPACE`)
- **B / Circle**: Status / Pause Screen (`RETURN`)
- **Start / Options**: Status / Pause (in game) or Play (on menus)
- **Y / Triangle**: Toggle Mini-Map (Screens A–H)
- **View / Share**: Kill Repton (`ESCAPE`)
