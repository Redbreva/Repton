---
title: Repton and Repton Two
subtitle: macOS Native Edition, version 2.1
cover: ../02_bbc_repton1.png
cover_alt: Repton 1, screen A, BBC picture
palette: 00513A 168A62 DDF2EA
---

Native macOS recreations of Superior Software’s 1985–86 BBC Micro games Repton, Repton 2 and Repton 3, as two apps, built in Swift with AppKit, AVFoundation and GameController — zero external dependencies, and nothing is downloaded.

You dig Repton through the earth collecting diamonds, while rocks fall when the earth under them goes, eggs crack open to let out monsters, and there is never quite enough time. Repton has the first game and eighteen packs of Repton 3 screens; Repton Two has one world of sixteen linked screens, saved as you go. Play with the BBC Micro’s own picture and sound chip, or switch at any time to a Hi-Res picture with drawn art and softer, modern sounds.

NOTE: The games run on the originals' own data. The screens, the BBC graphics and the music come from the BBC games' files.

# Background

## The Original Games

Repton was written by Tim Tyler and published by Superior Software for the BBC Micro and Acorn Electron in 1985. Repton 2 followed later that year, joining all its screens into one big world. Repton 3, by Matthew Atkinson and Tim Tyler, came out in 1986 with a screen designer, timebombs, fungus and crowns, and was followed by more screen sets: Around the World in 40 Screens, The Life of Repton and Repton Thru' Time.

## This Edition

This version was first written in Rust, with the help of disassemblies of the original games. Those apps are on the GitHub page as release 1.0.

Version 2.0 is two native Mac apps in Swift. They were checked against the 1.0 Rust apps by running both from the same scripts, 129,100 frames in all, and comparing logs of the game, every picture and every sound: they are identical.

Some features were added that were not in the originals: the Hi-Res picture and sounds, all the packs in one app with a level-select screen, the function keys and their strip of buttons, mouse clicks, controllers, and a saved world in Repton Two.

Version 2.1 restyles the strip of function keys to match the other games in the series, with no change to how the games play.

Version 2.0 changes one thing about how the games play. In version 1.0, Repton could get stuck in Repton Two halfway between two tiles, and only losing a life got him out. Now you can back him out (see Stuck Between Tiles).

\pagebreak

# Gallery

## Repton

| ![The status screen, BBC picture](../01_bbc_status.png) | ![Repton 1, screen A](../02_bbc_repton1.png) | ![The map, BBC picture](../03_bbc_map.png) |
|---|---|---|
| ![The status screen in Hi-Res](../04_hires_status.png) | ![Repton 3: Prelude](../05_hires_prelude.png) | ![Games, Packs and Level Select](../06_hires_level_select.png) |
| ![Repton 3: Toccata](../07_hires_toccata.png) | ![The map in Hi-Res](../08_hires_map.png) | ![A pack finished](../10_hires_finished.png) |

\pagebreak

## Repton Two

| ![The status screen, BBC picture](../11_r2_bbc_status.png) | ![Screen A, BBC picture](../17_r2_bbc_playing.png) | ![The world map, BBC picture](../13_r2_bbc_map.png) |
|---|---|---|
| ![The status screen in Hi-Res](../16_r2_hires_status.png) | ![Screen A in Hi-Res](../14_r2_hires_playing.png) | ![The world map in Hi-Res](../15_r2_hires_map.png) |

\blank

# Getting Started

## Installing

1. Download **Repton-v2.1-macOS-arm64.dmg** (or the .zip) from the GitHub Releases page. The apps need a Mac with Apple silicon and macOS 14 or later.
2. Open the .dmg and drag **Repton** and **Repton Two** onto Applications.
3. The apps are signed but not notarised by Apple. The first time, right-click each one and choose **Open**, then confirm. If macOS still refuses, open **System Settings › Privacy & Security** and click **Open Anyway**.

## Your Saves

Repton keeps your progress and high scores in **~/Library/Application Support/Repton**, and Repton Two keeps its world in **~/Library/Application Support/Repton Two**.

If you played version 1.0, the first time each app starts it copies your old saves across from the **BBC Repton** and **BBC Repton 2** folders. It only does this if the new folder is empty, and it leaves the old folders as they were.

## The Status Screen

Both apps open on the status screen. It shows your score, your lives and the screen you are on, along with the keys for sound, music and the map. Press **Space** to play.

The games start in the BBC picture. Press **F12** to change to Hi-Res at any time.

\blank

# Playing Repton

## The Screen

The picture shows the part of the screen around Repton, and moves with him. Under the picture is a strip of twelve function keys. Each shows what it does and its current setting, and clicking it does the same as pressing its key. A key that is switched on, such as Sound or Music, is blue, and a key that can't be used at the moment is dimmed.

Press **Enter** at any time for the status screen, which pauses the game and shows your score, the time left and your password. Press **Space** to carry on.

## Diamonds and Time

Collect every diamond on the screen to finish it. Digging earth and collecting diamonds both score points.

There is a time limit, shown on the status screen. If it runs out, you lose a life.

## Rocks, Eggs and Monsters

- **Rocks** fall when the earth under them is gone, and roll off curved things. A falling rock kills Repton, but he is safe walking under one that is already resting. He can push a rock sideways if there is space for it.
- **Eggs** fall like rocks and crack when they land. A monster comes out and chases Repton.
- **Monsters** can be crushed by dropping a rock on them, for bonus points.
- **Keys** turn every safe on the screen into a diamond.

## Repton 3

Repton 3 screens have more to look out for.

- **The timebomb**: on most screens, collect every diamond and then touch the timebomb before the time runs out.
- **Spirits** follow the walls. Lead one into a cage and it turns into a diamond.
- **Fungus** grows slowly into empty space and earth. Touching it, or a **skull**, costs a life.
- **Transporters** move Repton to another place on the screen.
- **Crowns** are worth bonus points, and **time capsules** set the time back to the start.

## Passwords and Level Select

Each screen has a password, shown on the status screen. Press **P** (or **F4**) to open **Games, Packs and Level Select**.

- To play a screen you have already reached, choose it with **↑** and **↓** and press **Enter**, or click its row.
- To change pack, press **←** or **→**, or in Hi-Res click a game or pack tab at the top.
- To use a password, type it and press **Enter**. It works whichever pack is showing, and unlocks that screen. **Cmd+V** pastes one.
- **Esc** or **F4** goes back.

Progress is kept for each pack separately, so you can work through several at once.

## The Packs

| Game | Packs |
|---|---|
| Repton 1 | Screens A to L |
| Repton 3 | Prelude, Toccata, Finale |
| Around the World | America, Arctic, Orient, Oceans, Africa |
| The Life of Repton | Baby, School, Teens, Work, OAP |
| Repton Thru' Time | Prehistory, Egypt, Victoria, Now, Future |

Each Repton 3 pack has eight screens, A to H.

## Your Own Packs

Any BBC Repton 3 screen file (exactly 9,760 bytes) put in **~/Library/Application Support/Repton/packs** appears under **Custom** the next time the app starts.

## The Map

Press **M** to see the whole screen. In Repton 1 the map only works on screens A to H. Press **M** or **Space** to go back to the game.

## Lives and High Scores

The status screen shows how many lives you have left. You lose one when Repton is hit by a falling rock, caught by a monster, touches something deadly or runs out of time. If he is trapped, **Esc** loses a life on purpose.

When the last life has gone, a score high enough for the table earns a place in it: type your name and press **Enter**. The table is kept with your progress.

\blank

# Playing Repton Two

## One Big World

Repton 2 is one world of sixteen screens, A to P, joined by transporters. Everything you change stays changed: earth you dig stays dug and rocks stay where they fell, even when you come back much later.

## The Goal

To finish the game you must clear the whole world. The status screen counts what is left across all sixteen screens:

- every **diamond**,
- every patch of **earth**,
- every **monster**,
- all 42 **jigsaw pieces**,
- and all 64 **transporters**, each used once.

As each count reaches zero, a pair of skulls on screen A disappears. The jigsaw pieces you collect fit together on screen A, and the finish is on screen A too.

## Hazards

Rocks, eggs and monsters work as in Repton. Skulls cost a life if Repton touches one, and on screen A meteors fall from the sky. Spirits on the other screens follow the walls, and turn into diamonds in cages.

## Transporters

Walk into a transporter to go to another screen. Each one works only once. When Repton loses a life, he starts again where he last arrived by transporter (or where the game began).

## Saving the World

The world is saved when you go to the status screen, when you use a transporter, and when you press **F4** (or **P** on the status screen). "World Saved to Disk!" shows on the status screen. Next time the app starts, you carry on from the last save.

**R** (or **F8**) starts a new world.

NOTE: Losing your last life also starts a new world. Your saved world is replaced the next time the game saves.

## The Map

Press **M** to see the screen you are on, with Repton's place flashing. **←** and **→** show the other screens you have visited. Press **M** or **Space** to go back to the game, or **Enter** for the status screen.

## Stuck Between Tiles

In version 1.0, if Repton walked sideways into something that stopped him halfway across a tile, no key could move him again. In version 2.0, press the opposite direction and he backs out.

\pagebreak

# Controls

## The Keyboard

| Action | Keys |
|---|---|
| Move | **←** **→** **↑** **↓**, or **Z** (left), **X** (right), **;** (up), **/** (down) |
| Play, or carry on | **Space** |
| Status screen | **Enter** |
| Map | **M** |
| Lose a life (if trapped) | **Esc** |
| Sound on or off | **S** or **Q** |
| Music on or off | **D** or **W** |
| Restart (a new game or a new world) | **R** |
| Passwords and level select (Repton) | **P** |
| Save the world (Repton Two, on the status screen) | **P** |

## The Function Keys

| Key | What it does |
|---|---|
| F1 | Plays, or carries on |
| F2 | The status screen |
| F3 | Opens or closes the map |
| F4 | Repton: passwords and level select. Repton Two: saves the world |
| F5 | Sound on or off |
| F6 | Music on or off |
| F7 | Loses a life |
| F8 | A new game, or a new world |
| F9 | Switches between a controller and the keyboard |
| F10 | Full screen on or off |
| F11 | Not used |
| F12 | BBC or Hi-Res picture and sounds |

On a Mac keyboard you may need to hold **fn** for the function keys, and macOS may use some of them itself (for example, **F11** can show the desktop). The strip's buttons always work.

## Controllers

Xbox and PlayStation controllers work, connected by Bluetooth or USB. When one connects the game uses it, and the strip shows its buttons. **F9** switches between the controller and the keyboard.

| Action | Xbox | PlayStation |
|---|---|---|
| Move | D-pad or left stick | D-pad or left stick |
| Play, carry on, close the map | A | Cross |
| Status screen | B | Circle |
| Map | Y | Triangle |
| Lose a life | LB and RB together | L1 and R1 together |

On the password screen, the D-pad chooses the screen and pack, **A** or **Cross** starts it and **B** or **Circle** goes back.

## The Window

Drag the window to any size: the picture keeps its shape, with a border to fill any space. **F10**, **Cmd+F** or the green button in the title bar change to full screen and back.

\pagebreak

# Extras

## BBC or Hi-Res

**F12** switches between the two at any time, even in the middle of a screen. The BBC picture is the original's four-colour screen, with the sound chip's sounds and music. Hi-Res redraws everything with detailed sprites and title art at a much higher resolution, and uses softer, modern sounds.

## The Mouse

Everything on the function-key strip can be clicked. On the password screen in Repton you can click a screen's row to play it, and in Hi-Res click the game and pack tabs.

\blank

# Tips

- Before digging under a rock, think about where it will fall. Dig from the side.
- A rock dropped on a monster gets rid of it for good, and scores well.
- In Repton 3, keep an eye on the time and leave the timebomb until last.
- In Repton Two, use the map to plan a route, and check the status screen to see what is left to clear.
- If Repton is trapped with no way out, **Esc** costs a life but saves waiting for the time to run out.
