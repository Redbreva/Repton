---
title: Repton and Repton Two
subtitle: macOS Native Edition — Version 2.6
cover: ../05_hires_prelude.png
cover_alt: Repton 3 Prelude in Hi-Res mode
palette: 00513A 168A62 DDF2EA
---

Native macOS recreations of Superior Software’s 1985–86 BBC Micro classics **Repton**, **Repton 2**, and **Repton 3** as two companion apps, built in Swift with AppKit, AVFoundation, and GameController — zero external dependencies, and nothing is downloaded.

Dig through the earth collecting diamonds while rocks fall when undermined, eggs hatch pursuing monsters, and the clock ticks down. **Repton** includes the original game plus eighteen packs of Repton 3 screens; **Repton Two** offers one vast interconnected world of sixteen screens saved as you go. Switch at any time (**F12**) between **Hi-Res** drawn art and softer sounds, or the authentic **1985 BBC Micro** picture and sound chip.

# Background

## The Original Games

*Repton* was written by **Tim Tyler** and published by **Superior Software** for the BBC Micro and Acorn Electron in 1985. *Repton 2* followed later that year, uniting sixteen screens into one persistent world. *Repton 3*, by **Matthew Atkinson** and **Tim Tyler**, arrived in 1986 with timebombs, fungus, crowns, and a screen designer — followed by *Around the World in 40 Screens*, *The Life of Repton*, and *Repton Thru’ Time*.

## This Edition

Both apps run directly on the original BBC games’ screens, graphics data, and music. This edition adds **Hi-Res artwork and softer modern sounds**, all eighteen Repton 3 packs inside one **Games, Packs & Level Select** screen, a **red bevelled function-key strip**, mouse clicks, DualSense / Xbox controller support, automatic persistent world saves in Repton Two, and the ability to back out safely if Repton is caught halfway between two tiles in Repton Two.

\pagebreak

# Gallery

## Repton

| ![The title page, BBC picture](../00_bbc_title.png) | ![The title page in Hi-Res](../00_hires_title.png) | ![Passwords, BBC picture](../09_bbc_passwords.png) |
|---|---|---|
| ![The status screen, BBC picture](../01_bbc_status.png) | ![Repton 1, screen A](../02_bbc_repton1.png) | ![The map, BBC picture](../03_bbc_map.png) |
| ![The status screen in Hi-Res](../04_hires_status.png) | ![Repton 3: Prelude](../05_hires_prelude.png) | ![Games, Packs and Level Select](../06_hires_level_select.png) |
| ![Repton 3: Toccata](../07_hires_toccata.png) | ![The map in Hi-Res](../08_hires_map.png) | ![A pack finished](../10_hires_finished.png) |

## Repton Two

| ![The title page, BBC picture](../00_r2_bbc_title.png) | ![The title page in Hi-Res](../00_r2_hires_title.png) | ![Repton 2 finished, BBC picture](../12_r2_bbc_finished.png) |
|---|---|---|
| ![The status screen, BBC picture](../11_r2_bbc_status.png) | ![Screen A, BBC picture](../17_r2_bbc_playing.png) | ![The world map, BBC picture](../13_r2_bbc_map.png) |
| ![The status screen in Hi-Res](../16_r2_hires_status.png) | ![Screen A in Hi-Res](../14_r2_hires_playing.png) | ![The world map in Hi-Res](../15_r2_hires_map.png) |

\pagebreak

# Playing Repton & Repton Two

Both apps open on a **title page**, over a game that plays itself, with the best three scores (in Repton Two, how your saved world stands). Press **Space** to play, **F7** for the controls or **F8** for a short briefing.

The **status screen** shows your score, lives, current screen, and sound/music/map controls. **Enter** opens it, from the title page or during a game, which it pauses; **Space** carries on, and **F11** goes back to the title page. Press **F12** at any time to switch between **BBC Micro** and **Hi-Res**.

## Repton

- **Diamonds & Time:** Collect every diamond on the screen before the time runs out. Digging earth and collecting diamonds both score points.
- **Rocks, Eggs, Monsters & Keys:** Rocks fall when undermined and roll off curved objects (push them sideways if space allows; resting rocks above you are safe). Falling eggs crack open to hatch pursuing monsters — crush them with a rock for bonus points! Keys turn every safe on the screen into a diamond.
- **Repton 3 Extras:** Touch the **timebomb** after collecting all diamonds; trap wall-following **spirits** in cages to turn them into diamonds; avoid growing **fungus** and **skulls**; ride **transporters**; and grab **crowns** (bonus points) and **time capsules** (reset the clock).
- **Passwords & Level Select (P / F4):** Choose any unlocked screen with **↑** / **↓** and **Enter** (or click its row), switch packs with **←** / **→** (or click tabs in Hi-Res), or type/paste (**⌘V**) a screen password. **Esc** or **F4** closes the picker.
- **Custom Packs:** Drop any 9,760-byte BBC Repton 3 screen file into `~/Library/Application Support/Repton/packs` to appear under **Custom**.
- **The Map (M):** View the entire screen (in Repton 1, screens A to H). Press **M** or **Space** to return.

## Included Repton Packs

| Game | Packs (8 screens A–H each unless noted) |
|---|---|
| Repton 1 | Screens A to L |
| Repton 3 | Prelude, Toccata, Finale |
| Around the World | America, Arctic, Orient, Oceans, Africa |
| The Life of Repton | Baby, School, Teens, Work, OAP |
| Repton Thru’ Time | Prehistory, Egypt, Victoria, Now, Future |

## Repton Two

Repton 2 unites sixteen screens (**A to P**) into one persistent world joined by one-use transporters. Every change you make stays dug or fallen when you return.

- **Goal:** Clear every **diamond**, patch of **earth**, **monster**, all **42 jigsaw pieces**, and all **64 transporters** across all sixteen screens. Each completed count removes a pair of skulls blocking the finish on screen A.
- **Hazards:** Rocks, eggs, monsters, skulls, falling meteors on screen A, and wall-following spirits on the other screens.
- **Transporters & Respawning:** Each transporter works once. Losing a life respawns Repton where he last arrived by transporter. If trapped halfway between two tiles, simply press the opposite direction to back out.
- **Saving & World Map:** The world saves automatically when entering the status screen, using a transporter, or pressing **F4** (**P** on status screen). Losing your last life or pressing **R** (**F8**) starts a new world. Press **M** to inspect visited screens.

## Quick Tips

- Before digging beneath a rock, check where it will fall — dig from the side when possible.
- In Repton 3, watch the clock and leave the timebomb until last.
- In Repton Two, consult the map and status counters regularly to see what remains.
- If Repton is hopelessly trapped, press **Esc** (or **L1 + R1** / **LB + RB**) to lose a life instead of waiting for time to run out.

# The Screen & Function Keys

The scrolling playfield sits above a strip of **twelve red function keys**. Clicking any key does the same as pressing it; active keys such as Sound or Music light up in **blue**, and unavailable keys are dimmed.

## Function Keys

| Key | What It Does |
|---|---|
| F1 | Play, or carry on |
| F2 | Open the status screen (pause) |
| F3 | Open or close the map |
| F4 | Repton: passwords & level select · Repton Two: save the world |
| F5 | Sound on / off |
| F6 | Music on / off |
| F7 | Lose a life (if trapped) |
| F8 | Start a new game or new world |
| F9 | Switch between controller and keyboard |
| F10 | Full screen on / off |
| F11 | Back to the title page, from the status screen |
| F12 | BBC or Hi-Res picture and sounds |

On the title page **F7** opens the controls and **F8** the briefing.

On a Mac keyboard you may need **fn** for function keys; clicking the strip’s buttons always works.

# Controls & Game Controllers

## Keyboard

| Action | Keys |
|---|---|
| Move | **← → ↑ ↓**, or **Z** (left), **X** (right), **;** (up), **/** (down) |
| Play, or carry on | **Space** |
| Status screen (pause) | **Enter** |
| Map | **M** |
| Lose a life (if trapped) | **Esc** |
| Sound / Music on or off | **S** or **Q** · **D** or **W** |
| Restart (new game / new world) | **R** |
| Passwords (Repton) / Save (Repton Two) | **P** |

## Xbox and PlayStation Controllers

Connect a DualSense or Xbox controller by Bluetooth or USB — the game switches to it automatically and updates button hints on the strip (**F9** toggles between controller and keyboard). If a controller disconnects mid-game, the game pauses on the status screen; press **Space** to carry on with the keyboard, or reconnect it first.

| Action | Xbox | PlayStation |
|---|---|---|
| Move | D-pad or left stick | D-pad or left stick |
| Play, carry on, close map | A | Cross |
| Status screen | B | Circle |
| Map | Y | Triangle |
| Lose a life | LB + RB together | L1 + R1 together |

On the password screen, the D-pad picks the screen and pack, **A / Cross** starts it, and **B / Circle** goes back.

The controller rumbles, if it can, when a rock lands near you (harder the closer it is), when an egg hatches a monster near you, when a transporter moves you and when you lose a life. It does so only while the controller is the one in use.

# Display, Audio & Saves

- **BBC vs. Hi-Res (F12):** Switch at any time, even mid-screen, between the original 4-colour BBC Micro display with chip sound and music, and the Hi-Res drawn sprites with softer modern sounds. The first time you play, each game starts in the BBC picture; after that it starts in whichever you used last.
- **Mouse Support:** Click any function-key button, click a screen row in Repton’s password list, or click game and pack tabs in Hi-Res.
- **Window & Full Screen:** Resize freely with locked aspect ratio; press **F10**, **⌘F**, or the green window button for full screen.
- **Saves:** Repton saves progress and high scores in `~/Library/Application Support/Repton`, and Repton Two saves its world in `~/Library/Application Support/Repton Two`.

# Credits

- **Original games:** *Repton* (1985) and *Repton 2* (1985) by **Tim Tyler**; *Repton 3* (1986) by **Matthew Atkinson** and **Tim Tyler**, published by **Superior Software**.
- **macOS Edition:** Native Swift, AppKit, AVFoundation, and GameController build with zero external dependencies.
