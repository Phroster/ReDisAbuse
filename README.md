# ReDisAbuse

**All of *Abuse*, rebuilt in Rust.** The original 1996 game with its real engine, all 22 levels and its own sounds and music, under modern lighting, fire and smoke.

**No disc, no game.** You need your own *Abuse* CD or an ISO of it. This repository and its downloads contain no levels, sounds or music.

**[Download for Windows](https://github.com/Phroster/ReDisAbuse/releases/latest)** · [How to play](#how-to-play) · [Build it yourself](#build-it-yourself) · [Credits](CREDITS.md)

![A burning explosion lights up a shaft full of ants](img/explosion.png)

## What it is

ReDisAbuse puts three things together:

1. **The full open-source *Abuse*.** Crack dot Com released the engine's source code. This is a Rust port of [version 0.8](http://abuse.zoy.org/), and it runs the original scripts and levels from your disc. Every monster, weapon, switch and secret works as it did, because the original game decides what happens.
2. **Dean's graphics.** [Dean Edis (DeanTheCoder)](https://github.com/deanthecoder) made [Disabuse](https://github.com/deanthecoder/Disabuse), a C# remake with beautiful light and effects. They're ported here and work in every level.
3. **Our own work.** The disc import, the original sound mix and music, widescreen, smooth movement, gamepad support and everything that holds it together.

## How it differs from Disabuse

This started as a fork of Disabuse and is now a different game. We still follow Dean's updates.

| | Disabuse | ReDisAbuse |
| --- | --- | --- |
| **Written in** | C# | Rust |
| **Levels** | Levels 1 to 3 and a new training course | All 22 on the disc, from the original training to the ending |
| **Game logic** | Written anew for the remake | The original engine and scripts |
| **Sound effects** | New ones made for the remake | The originals, from your disc |
| **Music** | A new factory soundscape | The original songs, from your disc |
| **Graphics** | Dean's | Dean's, in every level, or the original 256 colours |
| **Saved games** | Its own | The same format as the original |
| **To play** | Nothing else needed | Your own *Abuse* CD or ISO |

Dean's training course, demo player, cheat codes and browser version aren't part of ReDisAbuse.

## The sound

Every sound is original, and nothing is added. The original scripts decide what plays and when, so nothing is missing either: the background sounds of each level, the ants, the lava, the doors, the robots.

- **The original mix.** Effects play at their own rate and fade with distance exactly as they did, with up to 32 at once.
- **The right songs.** The levels start the same songs as the DOS program, which I checked in the program on the disc.
- **Real instruments.** The songs are MIDI scores. They play with the Roland instruments that come with Windows.
- **Quiet where the original was quiet.** You and the ants make no footsteps. The big robots do.

## The graphics

![An ant bursts beside the player and paints the wall red](img/ants.png)

These all follow Dean's effects in Disabuse:

- Light and soft shadows from every lamp, shot and explosion
- Simulated fire, smoke and steam
- Blood, puddles, and guts that hang from the walls
- Guns that burst into pieces and leave smoking wrecks
- Robots that lose their armour, smoke and spark
- Glowing force fields, teleporters and beams
- A level report after each level, and a screen that melts away

![A juggernaut's grenade explodes behind the player](img/juggernaut.png)

![Force fields light up a corridor](img/force-fields.png)

Press **F3** at any time to see the original's 256 colours instead, and **F2** to switch the CRT look on or off.

## Faithful to the original

The open-source release comes with five recorded playthroughs, which hold a checksum of the game at every step. ReDisAbuse replays all five with the scripts they were made with, and all 4,686 checksums match. The engine moves exactly as the original did.

The game still runs at the original's 15 steps a second. Only the picture is smoother.

## How to play

1. [Download the ZIP](https://github.com/Phroster/ReDisAbuse/releases/latest), extract it and run `ReDisAbuse.exe`. You don't need to install anything. Windows may warn you the first time, because the program isn't signed.
2. Choose your ISO. If the CD is in the drive or mounted, pick `DISK3.DAT` on it. You can also drop the file onto the game.
3. Play. The game keeps its own copy, so you only do this once. It starts in full screen; press **F11** for a window.

Your copy, saved games and settings are in `%LOCALAPPDATA%\ReDisAbuse`. Nothing leaves your computer.

| | Keyboard and mouse | Gamepad |
| --- | --- | --- |
| **Move** | A / D or Left / Right | Left stick or D-pad |
| **Jump, climb up** | W, Up or Space | Up or the south button |
| **Climb down, use, save** | S or Down | Down |
| **Aim** | Mouse | Right stick |
| **Fire** | Left mouse button or right Ctrl | Right trigger or the west button |
| **Special power** | Right mouse button, Shift or E | Left trigger or the east button |
| **Change weapon** | Mouse wheel, `,` and `.`, or 1 to 8 | Shoulder buttons |
| **Pause** | P | Start |
| **Menu** | Esc | Select |
| **Help** | H or F1 | |
| **Volume** | V | |
| **CRT look** | F2 | |
| **Original colours** | F3 | |
| **Full screen** | F11 or Alt+Enter | |

With the speed power, you can also tap a direction twice and hold it to sprint.

## Build it yourself

Install [Rust](https://rustup.rs/) and Git, then:

```sh
git clone https://github.com/Phroster/ReDisAbuse.git
cd ReDisAbuse
cargo run --release
```

To start in a level, add its number, such as `cargo run --release -- --level=7`. Add `--mute` for silence.

- **Tests:** `cargo test --release` needs nothing else. `cargo run --release -- --check <your ISO> levels tour saves ending types looks songs` plays and draws every level.
- **Windows release:** `python tools/release.py` builds the ZIP.

I've only tested this on Windows. The code has paths for Mac and Linux, but nobody has tried them, and there would be no music, because the instruments come from Windows.

## Following Dean's updates

The graphics are up to date with Disabuse as of 21 December 2026 ([`bd6963c`](https://github.com/deanthecoder/Disabuse/commit/bd6963c5800394f55a894d7ba588c7aa904b7b68)). When Dean improves them, the changes are ported to `src/modern`. Each file there names the C# file it follows.

The version number follows Dean's too: ReDisAbuse 0.6 has the graphics of Disabuse 0.6.

## Earlier versions

ReDisAbuse began as Dean's C# game with the original sounds added. This version replaces it. The old code is still in this repository's history.

## Credits

- **Crack dot Com** made *Abuse* and gave its source code away.
- **Bobby Prince** wrote the music and sound effects. They aren't included here.
- **[Dean Edis](https://github.com/deanthecoder)** drew and wrote the modern graphics first. Star [Disabuse](https://github.com/deanthecoder/Disabuse) or [buy Dean a coffee](https://buymeacoffee.com/deanthecoder).
- **Sam Hocevar, Anthony Kruize and others** kept the original source alive.
- **[Phroster](https://github.com/Phroster)** made ReDisAbuse, with help from Claude Code.

[CREDITS.md](CREDITS.md) has the details and licences.
