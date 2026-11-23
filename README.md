# BBC Micro Repton Collection — Repton + & Repton 2 (Native Rust Edition)

Two standalone, native Rust macOS conversions of **Superior Software's BBC Micro Repton trilogy** (1985–1986), sharing a common BBC Micro MODE 5 video, SN76489 + Hi-Res polyphonic audio, controller, and macOS window library (`src/lib.rs`):

| App | Games Included | Download (macOS Apple Silicon — v0.7) |
|---|---|---|
| **Repton +** (`BBC Repton.app`) | **Repton 1** (12 screens A–L) + **Repton 3** (**Prelude**, **Toccata**, **Finale** + custom BBC packs) | [Download `BBC_Repton_Plus_v0.7_macOS_AppleSilicon.zip`](https://github.com/Redbreva/BBC_Repton/releases/download/v0.7/BBC_Repton_Plus_v0.7_macOS_AppleSilicon.zip) |
| **Repton 2** (`BBC Repton 2.app`) | **Repton 2** (Standalone 16-screen persistent RPG world, Screens A–P) | [Download `BBC_Repton_2_v0.7_macOS_AppleSilicon.zip`](https://github.com/Redbreva/BBC_Repton/releases/download/v0.7/BBC_Repton_2_v0.7_macOS_AppleSilicon.zip) |

*(Or browse all releases on the [GitHub Releases](https://github.com/Redbreva/BBC_Repton/releases/tag/v0.7) page.)*

---

## App 1: Repton + (Repton 1 & Repton 3)

![Repton + Banner](assets/screens/repton_logo.png)

- **Classic Repton 1 (12 Screens, A–L)**: Byte-faithful 5-bit map decompression, rock/egg falling & rolling physics, egg hatching & chasing monsters, keys & safes, 6000 countdown timer, mini-maps, and authentic BBC Micro MODE 5 graphics & SN76489 sound.
- **Full Repton 3 Screens & Gameplay (Prelude, Toccata & Finale + Custom Packs)**:
  - **24 Built-in Repton 3 Screens**: **Prelude** (Easy), **Toccata** (Medium), and **Finale** (Hard), packaged as authentic 9,760-byte (`0x2620`) BBC Micro Repton 3 pack files in `assets/repton3/`.
  - **External BBC Repton 3 Pack Loader**: Drop any additional 9,760-byte BBC Micro Repton 3 binary pack file (such as *Around the World*, *The Life of Repton*, *Repton Thru' Time*, or custom editor packs) into `~/Library/Application Support/BBC Repton/packs/` and it appears automatically in the Pack Selector.
  - **All Repton 3 Mechanics**: Timebomb win condition, left-hand wall-following **Spirits** & **Cages** (Spirit + Cage → Diamond), cellular-automaton **Fungus**, paired **Transporters**, stationary lethal **Skulls**, bonus **Crowns** (+500 pts), **Time Capsules** (timer reset), decorative walls, and per-level 4-colour BBC palettes & custom 16×32 MODE 5 sprites.
- **Unified Packs, Passwords & Level Select (`P` / `F4`)**: Switch between **Repton 1**, **Prelude**, **Toccata**, **Finale**, and custom packs with clickable pack tabs (or `Left`/`Right` arrows), launch any unlocked screen with its Play (`▶`) button, or type/paste (`Cmd+V`) any password across all packs. Progress is saved independently per pack to `~/Library/Application Support/BBC Repton/progress.txt`.

![Repton + 4× Hi-Res Gameplay](assets/screenshots/hires_mode.jpg)

![Repton + Hi-Res Packs & Passwords Screen](assets/screenshots/hires_passwords.png)

---

## App 2: Repton 2 (Standalone 16-Screen World Quest)

![Repton 2 Banner](assets/screens/repton2_logo.png)

Because Repton 2 behaves like an interconnected RPG world where every change persists across rooms, it ships as its own dedicated standalone macOS app (`BBC Repton 2.app` / binary `bbc_repton2`) with a custom yellow-brick & translucent pink **`2`** app icon:

- **Persistent 16-Screen World Engine (Screens A–P)**: Holds all 16 interconnected 32×32 screens live in memory simultaneously so every dug earth tile, pushed boulder, unlocked safe, hatched monster, and used transporter stays changed as you teleport between rooms.
- **Authentic BBC Micro Repton 2 Data**: Decodes all 16 screens, 64 cross-screen transporters, 42 jigsaw puzzle pieces, per-screen palettes, rock-rolling curvedness, 4×8 MODE 5 subtile graphics, playing sprites, and 2-channel BBC Repton 2 music directly from `assets/repton2/repton2.bin`.
- **Global Objectives, Puzzle Assembly & Guardian Skulls**: Tracks remaining Diamonds, Earth, Monsters, Puzzle Pieces, and Transporters across all 16 screens simultaneously. Collected puzzle pieces dynamically assemble `"REPTON 2 IS ENDED"` on Screen A; clearing each global objective unlocks its Guardian Skull pair on Screen A; includes the Screen A outdoor meteor shower, Status Trigger, and Starport Finish.
- **Full World Save / Load & 16-Screen World Map**: Auto-saves your entire 16-screen world state to `~/Library/Application Support/BBC Repton 2/savegame.bin` (and on `F4`). Press `M` / `F3` for Hi-Res sprite or BBC Mode 5 Map Views, with `←`/`→` to inspect any visited screen and Screen A's 12×7 Puzzle Assembly Area outlined.

---

## Shared Features (Both Apps)

- **4× Hi-Res Mode (`F12`)**: Live-toggleable **2× Retina (`1920 × 1664`)** Hi-Res mode with `128×128` individual 3D/painted sprites, matching notched plaque title banners, and native macOS CoreText typography (`Avenir Next`).
- **Dual Audio Engines**: Authentic real-time 4-channel BBC SN76489 + MOS `SOUND`/`ENVELOPE` synthesis in BBC mode, switching seamlessly to a stereo 28-voice polyphonic warm synth + damped reverb in Hi-Res mode (`F12`).
- **Resizable Window, Full Screen (`F10` / `Cmd+F`) & Controller Support (`F9`)**: Aspect-ratio-locked resizing (`960:832`), clickable 12-key Function Key Strip (`F1`–`F12`) with dynamic Xbox and colour-coded PlayStation glyphs, and Bluetooth/USB support for Xbox & PS5 DualSense / PS4 DualShock controllers.

## Build from Source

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
| Mini-Map (`←`/`→` to browse visited screens in Repton 2) | `M` | `F3` |
| Packs & Passwords (`Repton +`) / Save World (`Repton 2`) | `P` | `F4` |
| Sound On / Off | `S` / `Q` | `F5` (toggle) |
| Music On / Off | `D` / `W` | `F6` (toggle) |
| Kill Repton (if trapped) | `ESCAPE` | `F7` *(in-game only)* |
| Restart Game / New World | `R` | `F8` |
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
- **Repton 2 & 3 Format Documentation**: [Decoding Repton](https://www.reptonresourcepage.co.uk/Downloads/Items/DecodingRepton.pdf) and the [Repton Resource Page](https://www.reptonresourcepage.co.uk/) by **Gerald J. Holdsworth**.
- **Repton 3 Level Packs & Mechanics Reference**: [KRepton](https://github.com/martenjj/krepton) by **Jonathan Marten** and **Sandro Sigala** (GPL-2.0) — used as reference for BBC Repton 3 pack decoding (`ImporterBBC`), Repton 3 edge-case tick rules, and the **Prelude**, **Toccata**, and **Finale** screen datasets.
