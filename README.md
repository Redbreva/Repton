# Repton + — BBC Micro Repton 1 & Repton 3 (Native Rust Edition)

A standalone, native Rust macOS conversion of **Superior Software's BBC Micro Repton** (1985) **plus full Repton 3 screens and gameplay** — combining all 12 classic Repton 1 screens (`A–L`) with the 24 classic Repton 3 screens (**Prelude**, **Toccata**, and **Finale**, `A–H` each) plus support for loading external 9,760-byte BBC Micro Repton 3 level packs.

## Features
- **Classic Repton 1 (12 Screens, A–L)**: Byte-faithful 5-bit map decompression, rock/egg falling & rolling physics, egg hatching & chasing monsters, keys & safes, 6000 countdown timer, mini-maps, and authentic BBC Micro MODE 5 graphics & SN76489 sound.
- **Full Repton 3 Screens & Gameplay (Prelude, Toccata & Finale + Custom Packs)**:
  - **24 Built-in Repton 3 Screens**: **Prelude** (Easy), **Toccata** (Medium), and **Finale** (Hard), packaged as authentic 9,760-byte (`0x2620`) BBC Micro Repton 3 pack files in `assets/repton3/`.
  - **External BBC Repton 3 Pack Loader**: Drop any additional 9,760-byte BBC Micro Repton 3 binary pack file (such as *Around the World*, *The Life of Repton*, *Repton Thru' Time*, or custom editor packs) into `~/Library/Application Support/BBC Repton/packs/` and it appears automatically in the Pack Selector.
  - **All Repton 3 Mechanics**: Timebomb win condition, left-hand wall-following **Spirits** & **Cages** (Spirit + Cage → Diamond), cellular-automaton **Fungus**, paired **Transporters**, stationary lethal **Skulls**, bonus **Crowns** (+500 pts), **Time Capsules** (timer reset), decorative walls, and per-level 4-colour BBC palettes & custom 16×32 MODE 5 sprites.
- **4× Hi-Res Mode (`F12`)**: Live-toggleable **2× Retina (`1920 × 1664`)** Hi-Res mode with `128×128` individual sprite PNGs in `assets/sprites/` (including bespoke Hi-Res sprites for Spirits, Cages, Fungus, Transporters, Skulls, Timebombs, Crowns, Time Capsules, and Mirror Walls), illustrated banners in `assets/screens/`, and native macOS CoreText typography (`Avenir Next`).

![Repton + 4× Hi-Res Gameplay](assets/screenshots/hires_mode.jpg)

- **Unified Packs, Passwords & Level Select (`P` / `F4`)**: Switch between **Repton 1**, **Prelude**, **Toccata**, **Finale**, and custom packs with clickable pack tabs (or `Left`/`Right` arrows), launch any unlocked screen with its Play (`▶`) button, or type/paste (`Cmd+V`) any password across all packs. Progress is saved independently per pack to `~/Library/Application Support/BBC Repton/progress.txt`.

![Repton + Hi-Res Packs & Passwords Screen](assets/screenshots/hires_passwords.png)

- **Dual Audio Engines (Authentic BBC SN76489 & Hi-Res Warm Soundscape)**: Real-time 4-channel SN76489 + MOS `SOUND`/`ENVELOPE` synthesis in BBC mode, switching seamlessly to a stereo 28-voice polyphonic warm synth + damped reverb in Hi-Res mode (`F12`).
- **Interactive Mini-Map (`M` / `F3` / `Y` / `Triangle`)**: Works on Screens A–H of Repton 1 and all 8 screens of every Repton 3 pack, with a pulsing Repton position marker.
- **Resizable Window & Full Screen (`F10` / `Cmd+F`)**: Smooth aspect-ratio-locked window resizing (`960:832`), native macOS Full Screen toggle, and a clickable 12-key Function Key Strip (`F1`–`F12`) with dynamic Xbox and colour-coded PlayStation glyphs when Controller mode (`F9`) is active.

## Download & Running on macOS (Apple Silicon)

This repository builds **two standalone macOS apps** sharing the core BBC Micro audio, video, controller, and platform library (`src/lib.rs`):
- **`BBC Repton.app` (`Repton +`)**: Classic Repton 1 (A–L) + Repton 3 (**Prelude**, **Toccata**, **Finale** + custom BBC Repton 3 packs).
- **`BBC Repton 2.app` (`Repton 2`)**: Standalone persistent 16-screen RPG world engine (Screens A–P, 64 cross-screen transporters, 42 dynamic jigsaw puzzle pieces, 5 Guardian Skull pairs, Screen A meteor shower, full world Save/Load, and 16-screen World Mini-Map).

### Prebuilt macOS Apps (Recommended)
Download the latest release from the [GitHub Releases](https://github.com/Redbreva/BBC_Repton/releases/tag/v0.7) page:
- **Repton + (Repton 1 & Repton 3)**: `BBC_Repton_Plus_v0.7_macOS_AppleSilicon.zip` → unzip and move `BBC Repton.app` to `/Applications`.
- **Repton 2 (16-Screen World Quest)**: `BBC_Repton_2_v0.7_macOS_AppleSilicon.zip` → unzip and move `BBC Repton 2.app` to `/Applications`.

### Build from Source

```bash
# Run Repton + (Repton 1 & Repton 3)
cargo run --release

# Run Repton 2 (Standalone 16-Screen World Quest)
cargo run --release --bin bbc_repton2
```

Or build both standalone macOS app bundles:

```bash
./bundle_app.sh && open "BBC Repton.app"
./bundle_repton2.sh && open "BBC Repton 2.app"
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
| Mini-Map | `M` | `F3` |
| Packs, Passwords & Level Select | `P` | `F4` *(click Pack tabs or `←`/`→`; click `▶` to play)* |
| Sound On / Off | `S` / `Q` | `F5` (toggle) |
| Music On / Off | `D` / `W` | `F6` (toggle) |
| Kill Repton (if trapped) | `ESCAPE` | `F7` *(in-game only)* |
| Restart Game | `R` | `F8` |
| Controller / Keyboard Toggle | — | `F9` *(Xbox & PS5 DualSense / DualShock)* |
| Full Screen / Window Toggle | — | `F10` / `Cmd+F` |
| Hi-Res / BBC View Toggle | — | `F12` *(switches graphics & audio)* |

### Controller Controls (Xbox & PS5 DualSense / PS4 DualShock)

Supports both Bluetooth (via macOS `GameController.framework`) and USB (`gilrs`). Toggle anytime with **`F9`**:
- **D-Pad / Left Stick**: Move Repton *(and navigate Packs/Levels on `F4`)*
- **A / Cross**: Play / Resume / Close Map / Launch Level (`SPACE`)
- **B / Circle**: Status / Pause / Back (`RETURN` / `ESC`)
- **Y / Triangle**: Toggle Mini-Map
- **LB + RB / L1 + R1**: Kill Repton (`ESCAPE`) — press both shoulder buttons together

## Credits & Data Sources

- **Original Games**: *Repton* (1985), *Repton 2* (1985), and *Repton 3* (1986) by **Tim Tyler** & **Matthew Atkinson**, published by **Superior Software** for the BBC Micro.
- **Repton 1 Disassembly**: Built from the documented 6502 disassembly at [ajgbarnes/bbc-micro-repton](https://github.com/ajgbarnes/bbc-micro-repton).
- **Repton 2 Disassembly & Binary Data**: Built from the authentic BBC Micro disassembly and binary image at [gfoot/repton2disassembly](https://github.com/gfoot/repton2disassembly).
- **Repton 3 Format Documentation**: [Decoding Repton](https://www.reptonresourcepage.co.uk/Downloads/Items/DecodingRepton.pdf) and the [Repton Resource Page](https://www.reptonresourcepage.co.uk/) by **Gerald J. Holdsworth**.
- **Repton 3 Level Packs & Mechanics Reference**: [KRepton](https://github.com/martenjj/krepton) by **Jonathan Marten** and **Sandro Sigala** (GPL-2.0) — used as reference for BBC Repton 3 pack decoding (`ImporterBBC`), Repton 3 edge-case tick rules, and the **Prelude**, **Toccata**, and **Finale** screen datasets.
