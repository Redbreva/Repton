# Repton and Repton Two (for macOS and the web) — v2.6

Remakes of **Superior Software's *Repton*, *Repton 2* and *Repton 3*** (1985–1986) for the BBC Micro, written in Swift. There are two versions, made from the same source:

- **macOS:** native Mac apps, ready to [download](https://github.com/Redbreva/Repton/releases/latest). They are built with **AppKit** and **AVFoundation**, use no third-party code and download nothing.
- **Web:** the same games in a browser, on a Mac, Windows or Linux computer. You build them yourself: see [Web/README.md](Web/README.md).

There are two games, each an app on the Mac (both are in one download) and a page on the web:

| Game | What is in it |
|---|---|
| **Repton** | *Repton* (12 screens, A–L) and *Repton 3*: Prelude, Toccata and Finale, the 15 screen sets of *Around the World*, *The Life of Repton* and *Repton Thru' Time*, and any BBC Repton 3 pack you add |
| **Repton Two** | *Repton 2*: one world of 16 linked screens (A–P), with transporters, jigsaw pieces and a saved world |

Dig through earth, collect every diamond and keep out from under the falling rocks. Monsters hatch from eggs and chase you, spirits follow the walls, and in Repton Two the whole world has to be cleared before the jigsaw on screen A is finished.

Play with the **BBC Micro picture and sound**, or switch at any time to a **Hi-Res picture** with drawn art and softer, modern sounds (`F12`).

## Gallery

| Repton title page (BBC) | Repton title page (Hi-Res) | Repton Two title page (Hi-Res) |
|---|---|---|
| ![Repton BBC title page](docs/00_bbc_title.png) | ![Repton Hi-Res title page](docs/00_hires_title.png) | ![Repton Two Hi-Res title page](docs/00_r2_hires_title.png) |

| Repton status screen (BBC) | Repton, screen A (BBC) | The map (BBC) |
|---|---|---|
| ![BBC status screen](docs/01_bbc_status.png) | ![Repton screen A](docs/02_bbc_repton1.png) | ![BBC map](docs/03_bbc_map.png) |

| Status screen (Hi-Res) | Repton 3: Prelude (Hi-Res) | Games, Packs and Level Select |
|---|---|---|
| ![Hi-Res status screen](docs/04_hires_status.png) | ![Prelude](docs/05_hires_prelude.png) | ![Level select](docs/06_hires_level_select.png) |

| Repton 3: Toccata (Hi-Res) | The map (Hi-Res) | Passwords (BBC) |
|---|---|---|
| ![Toccata](docs/07_hires_toccata.png) | ![Hi-Res map](docs/08_hires_map.png) | ![BBC passwords](docs/09_bbc_passwords.png) |

| Repton Two status screen (BBC) | Repton Two, screen A (BBC) | The world map (BBC) |
|---|---|---|
| ![Repton Two status](docs/11_r2_bbc_status.png) | ![Repton Two screen A](docs/17_r2_bbc_playing.png) | ![Repton Two BBC map](docs/13_r2_bbc_map.png) |

| Repton Two status screen (Hi-Res) | Repton Two, screen A (Hi-Res) | The world map (Hi-Res) |
|---|---|---|
| ![Repton Two Hi-Res status](docs/16_r2_hires_status.png) | ![Repton Two Hi-Res](docs/14_r2_hires_playing.png) | ![Repton Two Hi-Res map](docs/15_r2_hires_map.png) |

| A pack finished (Hi-Res) | Repton 2 finished (BBC) |
|---|---|
| ![Pack finished](docs/10_hires_finished.png) | ![Repton 2 finished](docs/12_r2_bbc_finished.png) |

## Downloads

| Release | What | Files |
|---|---|---|
| **v2.6** | Controller rumble (this code) | `Repton-v2.6-macOS-arm64.dmg` / `.zip` |
| **v2.5** | New Hi-Res Repton and monster | `Repton-v2.5-macOS-arm64.dmg` / `.zip` |
| **v2.4** | New title pages | `Repton-v2.4-macOS-arm64.dmg` / `.zip` |
| **v2.3** | Standard window and a remembered display | `Repton-v2.3-macOS-arm64.dmg` / `.zip` |
| **v2.2** | New Hi-Res scenery, Repton Two animation and controller pause | `Repton-v2.2-macOS-arm64.dmg` / `.zip` |
| **v2.1** | Restyled function-key strip: Repton.app and Repton Two.app | `Repton-v2.1-macOS-arm64.dmg` / `.zip` |
| **v2.0** | First native Swift apps | `Repton-v2.0-macOS-arm64.dmg` / `.zip` |
| **v1.0** | The earlier Rust apps, under the same names | `Repton-v1.0-Rust-macOS-arm64.zip` |

Both are on the [Releases](../../releases) page. The apps need a Mac with Apple silicon and macOS 14 or later. They are ad hoc signed, not notarised: the first time, right-click each app and choose **Open** (or allow it in **System Settings › Privacy & Security**).

## What's New in v2.6

- **Controller rumble**, in both games: when a rock lands near you (harder the closer it is), when an egg hatches a monster near you, when a transporter moves you and when you lose a life.
- **Web versions**: both games can now also be built to play in a browser (see [Web/README.md](Web/README.md)).

The games play exactly as before.

## What Was New in v2.5

- **New Hi-Res Repton and monster**, modelled in 3D: Repton as Superior Software's 1985 flyer drew him, with big eyes, a yellow T-shirt and blue trousers, and the monster as a scaly, fanged lizard with a plated yellow belly.
- **He walks the way he is going**: away from you up the screen and towards you down it, in place of the BBC's climbing pose, with proper steps in every direction.
- **New app icons** for both games, showing the new Repton.
- **Updated gallery**, showing the new characters.

The games play exactly as before, and the BBC picture is unchanged.

## What Was New in v2.4

- **A title page for each app**: the title, how to start and the best three scores (in Repton Two, how your saved world stands), over a game that plays itself. `F7` lists the controls and `F8` is a short briefing.
- **The original status page is one key away**: `F2` or `Return` opens it from the title page, and `F11` goes back.
- **New lettering** for both titles, and the same function-key strip as the other games in the series.

## What Was New in v2.3

- **Both windows match the other games in the series**: they open at the same size, larger on a big screen, keep their shape and stop shrinking at 640 × 520.
- **Each game remembers your display**: it starts in the BBC picture the first time, then in whichever you last chose with `F12`.
- **The picture fills a 4:3 screen**, as on the BBC: about 7% wider than before.
- **Updated gallery**, showing the new shape.

The games are unchanged.

## What Was New in v2.2

- **New Hi-Res scenery (`F12`)**: walls, earth, rocks, diamonds, safes, eggs, skulls and spirits redrawn in a miniature-diorama style, on a stone cavern backdrop with soft shadows. The walls keep each level's colours. Repton and the monsters keep their v2.1 look for now.
- **Repton Two**: Repton walks and climbs with full animation in Hi-Res, with new meteors and jigsaw pieces.
- **Losing the controller pauses the game** on the status screen, and a message says when it has reconnected; `Space` carries on.
- **Low-battery warning** for the controller.
- **New app icons** for both games.

The games play exactly as before: all 19 proof scripts give the same results, and new tests check that the Hi-Res scenery changes neither play nor sound.

## What Was New in v2.1

- **Restyled function-key strip**, in both games, to match the other games in the series (Manic Miner, Sentinel): red bevelled keys with rounded corners on a dark bar, the key name in cream and its labels in white. A key that is on (Sound, Music, Full screen, Hi-Res, the screen you are on) is blue, and a key that can't be used is dimmed.
- **Updated gallery**, showing the new strip.

The games play exactly as before: the keys sit at the same places on the strip, and every proof script gives the same game, with only the strip's picture changed.

## What Was New in v2.0

- **Native Swift apps**: two small apps with no Rust runtime, in one download. The picture keeps its shape as the window is resized (`F10` or `Cmd+F` for full screen).
- **Proven against v1.0**: for 129,100 scripted frames (48,150 of Repton and 80,950 of Repton Two, in 18 scripts) the Swift and Rust versions give identical logs: the game's state, every picture, every sound and the sound output, frame by frame. The scripts cover both pictures, all the menus, the password screen, a custom pack, the key strip and mouse, both kinds of controller, long random walks through Repton 1, Repton 3 and Repton 2, deaths, game overs and finishing.
- **Repton Two no longer gets stuck between tiles**: in v1.0, if Repton walked sideways into something that stopped him halfway across a tile, no key could move him again (only `Esc` got him out, at the cost of a life). Now pressing the opposite direction backs him out. This is the one deliberate change to how the games play.
- **New save folders**: saves now go in `~/Library/Application Support/Repton` and `…/Repton Two`. The first time each app starts, it copies your v1.0 saves across from `BBC Repton` and `BBC Repton 2` (if the new folder is empty). The old folders are left as they were.

## Key Features

- **Two pictures and two sound sets (`F12`)**: the BBC Micro's MODE 5 screen and sound chip, or a Hi-Res picture (1920 × 1664) with drawn sprites and title art and modern sounds.
- **Repton 1 and 18 Repton 3 packs in one app**: choose any game, pack and unlocked screen on the **Games, Packs and Level Select** screen (`P` or `F4`), by clicking or with the arrow keys, or type a password. Progress is saved for each pack.
- **Your own packs**: put any BBC Repton 3 screen file (9,760 bytes) in `~/Library/Application Support/Repton/packs/` and it appears under **Custom**.
- **Repton Two's world is saved**: when you go to the status screen, use a transporter or press `F4` (in play or on the status screen), the whole world is saved, every screen just as you left it. The map (`M`) shows any screen you have visited.
- **Controllers**: Xbox and PlayStation controllers work (`F9` switches between controller and keyboard) and rumble, for a rock landing near you, a hatching monster, a transporter or a lost life, and the key strip shows the right buttons for each.
- **Function keys**: every function key also has a button on the strip under the picture, which can be clicked.

## Controls

Every key and controller button is listed in [`CONTROLS.md`](CONTROLS.md).

- **Move**: arrow keys, or the BBC keys `Z` (left), `X` (right), `;` (up) and `/` (down)
- **Game**: `Space` play · `Enter` status screen · `M` map · `Esc` lose a life (if you are trapped) · `S` / `Q` sound on / off · `D` / `W` music on / off · `R` restart
- **Repton**: `P` passwords and level select · **Repton Two**: `P` (on the status screen) or `F4` saves the world
- **Function keys** (`F1`–`F12`, or click the strip under the picture): play · status · map · passwords or save · sound · music · lose a life · restart · controller · full screen · title page · BBC / Hi-Res
- **On the title page**: `Space` or `F1` play · `Enter` or `F2` status screen · `F7` controls · `F8` briefing

On a Mac keyboard you may need to hold `fn` for the function keys, and macOS may use some of them itself; the strip's buttons always work.

## User Guide

The illustrated user guide, `Repton_UserGuide.pdf`, is packed beside the apps in the release downloads.

It is built from `docs/guide/Repton_UserGuide.md` by `python3 docs/guide/build_guide.py` (it needs `wordcraft-cli`, and Swift to check the page layout). Edit the Markdown, not the PDF: the PDF is not kept in the repository, and `./package_release.sh` rebuilds it.

## Building & Testing

```bash
./run_tests.sh          # the proof tests (about 5 minutes)
./bundle_apps.sh        # ~/Developer/Builds/Repton/Repton.app and Repton Two.app
./package_release.sh 2.6   # dist/Repton-v2.6-macOS-arm64.dmg and .zip, with both apps
```

Everything builds outside iCloud Drive, in `~/Developer/Builds/Repton`. `docs/make_gallery.sh` renders the gallery pictures from the proof scripts with `repton-trace --png`.

### The web version

`Web` and `WebTwo` build the same games for a web browser, from the same source: see [Web/README.md](Web/README.md). They are not part of the Mac download, and the Mac apps don't need them.

## Project Structure

- [`Sources/ReptonCore/`](Sources/ReptonCore/): both games, with no window or sound code
  - `Game.swift`, `GameR3.swift`, `Repton3.swift`: Repton 1, the Repton 3 packs and their rules, the menus and passwords
  - `R2Data.swift`, `R2World.swift`: Repton 2's data and its 16-screen world
  - `Video.swift`, `HiRes.swift`, `R2HiRes.swift`, `MacFont.swift`: the BBC and Hi-Res pictures
  - `Audio.swift`, `Soundscape.swift`: the BBC sound chip and the Hi-Res sounds
  - `Driver.swift`, `R2Driver.swift`, `KeyStrip.swift`, `Pad.swift`: one frame of each game, the function-key strip and controllers
  - `Progress.swift`, `SaveLocation.swift`: saved progress, the save folders and copying v1.0's saves across
  - `Trace.swift`: the proof log and the key-script player
- [`Sources/ReptonShell/`](Sources/ReptonShell/): the Mac app shared by both games (window, drawing, sound, keys, mouse)
- [`Sources/ReptonApp/`](Sources/ReptonApp/), [`Sources/ReptonTwoApp/`](Sources/ReptonTwoApp/): the two apps
- [`Sources/ReptonTrace/`](Sources/ReptonTrace/): `repton-trace`, which prints the proof log
- [`Web/`](Web/), [`WebTwo/`](WebTwo/): the web versions of Repton and Repton Two
- [`Tests/`](Tests/): the proof tests and their key scripts, with the v1.0 Rust results pinned
- [`assets/`](assets/): the original games' data, the Repton 3 packs, the Hi-Res art and the app icons
- [`Blender/`](Blender/): the Hi-Res Repton and monster as 3D models. `Repton_characters.blend` opens with a sample of the poses, and `make_characters.py` builds and renders all of them; `to_game.py` shrinks them for `assets/sprites/pixar/`
- [`docs/`](docs/): the gallery; [`docs/guide/`](docs/guide/): the guide's source (see User Guide).

## Credits

- **Original games**: *Repton* (1985), *Repton 2* (1985) and *Repton 3* (1986) by **Tim Tyler** and **Matthew Atkinson**, published by **Superior Software** for the BBC Micro.
- **Repton 1**: the documented disassembly at [ajgbarnes/bbc-micro-repton](https://github.com/ajgbarnes/bbc-micro-repton).
- **Repton 2**: the disassembly and data at [gfoot/repton2disassembly](https://github.com/gfoot/repton2disassembly).
- **Repton 2 and 3 file formats**: [Decoding Repton](https://www.reptonresourcepage.co.uk/Downloads/Items/DecodingRepton.pdf) and the [Repton Resource Page](https://www.reptonresourcepage.co.uk/) by **Gerald J. Holdsworth**.
- **Repton 3 packs and rules**: [KRepton](https://github.com/martenjj/krepton) by **Jonathan Marten** and **Sandro Sigala** (GPL-2.0), used as a reference for reading BBC Repton 3 packs and for Repton 3's rules.
