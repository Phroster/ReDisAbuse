# ReDisAbuse

**No disc, no game.** This is a fork of [Disabuse](https://github.com/deanthecoder/Disabuse) by [Dean Edis (DeanTheCoder)](https://github.com/deanthecoder), a C# remake of *Abuse*. **The game is Dean's work.** You get Dean's levels, graphics and effects with the sound and music of the original 1996 *Abuse*. They come from your own CD, and the game won't start until you give it one.

Up to date with Dean's version of 21 December 2026: all three shareware levels, the new training course, twin-stick controllers and the browser version.

## How it differs from Disabuse

| | Disabuse | ReDisAbuse |
| --- | --- | --- |
| **To play** | Nothing else needed | You need an *Abuse* CD or an image of one |
| **Sound effects** | New ones made for the remake | Only the originals, from your disc |
| **Music** | A new factory soundscape | The original songs, from your disc |
| **Levels, graphics, controls** | Dean's | The same |

- **Every sound is original.** Dean's sounds are gone. Where the original was quiet, such as footsteps, this version is quiet too.
- **Checked against the original scripts.** I compared each sound call in the CD's own scripts with this game. The background sounds of all three levels are back, along with the bubbling lava, the pulsing beam at the exit, the trap doors, the ants waiting on the ceiling, the sprint and the heartbeat when your health is low.
- **The right song on each level.** The title, training and Level 1 have their own songs. Levels 2 and 3 keep the song that's playing, as in the DOS game.
- **A built-in importer.** The game reads the disc image, unpacks it and converts everything itself. The files stay on your computer. The songs are MIDI scores, so they play with the instruments that come with Windows.

Dean's enemies all fire the same kind of shot, so they share the original plasma sound. In the DOS game some of them had grenades and rockets.

**This repository and its downloads contain no original sounds or music.**

## How to play

1. Start the game and choose **Insert Disc**.
2. Pick the `.iso` or `.bin` image of your *Abuse* CD. If the CD is in the drive or mounted, pick `DISK3.DAT` on it. You can also drop the image onto the window.

It takes a few seconds, and you only do it once. If a later version needs more from the disc, it asks again.

**Get it.** The version described here is in the source code for now. [Build it](BUILD.md) with the .NET 8 SDK. The [latest Windows download](https://github.com/Phroster/ReDisAbuse/releases/latest) is older. It's based on Disabuse 0.4 and has two levels.

**In a browser.** You can also [build the browser version](BUILD.md#play-in-a-browser). It asks for your disc image in the same way, and nothing leaves your computer. A web page can't use Windows' instruments by itself, so drop `gm.dls` from `Windows\System32\drivers` onto the game if you want the music.

I've only tested this on Windows. The effects should work on Mac and Linux, but the desktop version needs Windows for the music.

I've offered the importer to Dean as a [pull request](https://github.com/deanthecoder/Disabuse/pull/1), where it's an option and Dean's own sounds stay. Dean wants to spend more time on the alpha before adding audio features.

## Credits for this fork

- **[Dean Edis](https://github.com/deanthecoder)** made Disabuse. If you enjoy it, star [the original repository](https://github.com/deanthecoder/Disabuse) or [buy Dean a coffee](https://buymeacoffee.com/deanthecoder).
- **Crack dot Com** made the original *Abuse*.
- **Bobby Prince** created the original music and sound effects. They aren't included here.
- **[Phroster](https://github.com/Phroster)** added the original sound and music support, with help from Claude Code.

The credits for Disabuse's artwork are in [Dean's readme below](#credits). The sounds credited there are in Dean's version only.

---

*Everything below this line is Dean's own readme, unchanged. "I" means Dean, and the links lead to Dean's version of the game.*

<p>
  <a href="https://deanthecoder.github.io/Disabuse/"><img src="https://img.shields.io/badge/%E2%96%B6%20Play%20in%20your%20browser-ff8426?style=flat" alt="Play Disabuse in your browser"></a>
  <a href="https://x.com/deanthecoder"><img src="https://img.shields.io/twitter/url/https/twitter.com/deanthecoder.svg?style=social&amp;label=Follow%20%40deanthecoder" alt="Follow @deanthecoder on X"></a>
  <a href="https://github.com/DeanTheCoder/Disabuse/stargazers"><img src="https://img.shields.io/github/stars/DeanTheCoder/Disabuse?style=social&amp;label=Star" alt="Star Disabuse on GitHub"></a>
  <a href="https://github.com/DeanTheCoder/Disabuse/releases"><img src="https://img.shields.io/badge/Releases-24292f?logo=github&amp;logoColor=white" alt="Disabuse releases"></a>
</p>

# Disabuse

**Remember running for your life with a horde of ants on the ceiling?**

I'm rebuilding the shareware levels of *Abuse* in C# using the original maps and pixel art. You can [play all three levels in your browser](https://deanthecoder.github.io/Disabuse/) or download the game for Windows, Mac and Linux. Level 2 introduces grenade-throwing juggernauts. In Level 3 you get to find out how long you can hold off a swarm of ants while the floor gives way beneath you.

I may have got a bit carried away with the explosions.

![The lights turn red and the floor explodes beneath the player and a pack of ants](img/floor.webp)

[Watch the full playthrough on YouTube](https://youtu.be/xIJNhxHD84s) · All three levels · All seven secrets · 1080p60

## Well, that escalated quickly

I wanted the ants to splatter a bit when they died. Somehow I ended up writing a small cloth simulation for their intestines.

They stick to the walls, sag under gravity and wobble when you walk past.

Obviously.

![The player waits for the ants to crawl under the ceiling guns, switches them on, then switches them off and walks through the wobbling strands of guts](img/guts.webp)

## Mind the step

There's a knack to using firebombs here. Lob one over the edge, let it bounce into the pack and wait for the flames to die down before jumping in after it.

I'm still working on that last bit.

![Firebombs bounce into a pack of ants, setting them alight and leaving smoke hanging over the floor](img/firebombs.webp)

## Keep an eye on the ceiling

Look closely and you can see something moving inside each cocoon. Run underneath and they sway a little. Fire a rocket between them and they sway quite a lot.

![A rocket explodes between a row of hanging cocoons, sending them swinging](img/cocoons.webp)

## I only wanted a bit of steam

Each floor vent has its own little fluid simulation. Running past disturbs the steam, as does opening a door. Then I added fans, so of course they had to blow the steam about too.

![Two plumes of steam bend apart as the player runs underneath a ventilation fan](img/fan.webp)

## Nostalgia

I blame *DOOM* for the end-of-level screen. Once I'd got the kills, items, secrets and time counting up, complete with a satisfying thump as each counter stops, I couldn't really leave it there, could I?

![The Level Clear counters tick up, then the screen melts away in strips to reveal the next live demo](img/level-clear.webp)

And if your fingers still remember **IDKFA** and **IDDQD**, try typing them whilst you play. :)

<details>
<summary>I've forgotten what they do</summary>

- **IDKFA** gives you all four weapons with 999 shots each. Type it again to refill them.
- **IDDQD** makes you invincible until you restart or load a checkpoint.

Leave less than two seconds between letters. You'll hear a confirmation on the last keypress.

</details>

I spent hours watching *Golden Axe* in the arcade. That's why Disabuse has an **attract mode**. Leave it on the title screen and the computer will play through all three levels for you. It'll even show you where all seven secrets are hidden.

For the full effect, leave the CRT scanlines on and watch the title carefully. Every so often the **DIS** disappears for a couple of frames.

![The DIS in Disabuse flickers out, briefly revealing the original name before the difficulty and training menu fades in](img/title.webp)

I've also got a soft spot for the weapons in *Unreal Tournament*. I reckon a spinning disc ricocheting down those steel corridors could be a lot of fun. Especially if I can duck on the way back.

## Play Disabuse

[Releases](https://github.com/DeanTheCoder/Disabuse/releases) · [Build from source](BUILD.md) · [Campaign guide and Level 1 secrets](GUIDE.md)

**[Play in your browser](https://deanthecoder.github.io/Disabuse/)** with a keyboard and mouse or a controller. Click **Play** to enable sound. Your checkpoints and difficulty are saved in this browser on this device.

**Choose a difficulty with Left / Right or click the arrows.** Choose **Start Game** or **Training** with Up / Down, then press Enter or Space. You can also click either option. Leave the title alone for ten seconds and the demo takes over. Click or press a gameplay key during the demo to bring the menu back. Head left off the starting ledge to get into the factory.

**Training** is a short, original practice course. Jump the barrier, open the shutter, climb the ladder and ride the lift down. Save at the hand scanner before taking on the ants. Try the portal and rocket range, then grab the lightning bolt and sprint to the exit. Your training checkpoint lasts for one run and leaves your campaign saves intact.

Easy halves incoming damage and gives breakable walls a brief glint. Normal keeps the original balance. On Hard you take 50% more damage and enemies fire more often. The game remembers your last choice.

| Action | Keyboard and mouse |
| --- | --- |
| Move | Left / Right or A / D |
| Jump | W / Up away from a ladder or bottom lift stop |
| Climb a ladder | W / S or Up / Down, then move sideways to step off |
| Ride a lift | Down / S at either stop, or Up / W to go back up |
| Save, use a switch, teleporter or exit | Down or S |
| Load last checkpoint / confirm return to title | F9 / Esc |
| Aim independently of movement | Move the mouse |
| Previous / next weapon | Scroll up / down or press `,` / `.` (no Shift) |
| Fire towards the crosshair | Left mouse button |
| Super speed after collecting the lightning bolt | Double-tap Left, Right, A or D and hold the second press. You can also hold E or the right mouse button |
| Pause / restart | P / R |
| Toggle CRT | F2 |
| Full screen | Alt+Enter or Command+Enter on Mac |

**Windows touchpad tip.** If the crosshair briefly stops moving after you press a key, try setting **Touchpad sensitivity** to **Most sensitive** in Windows Settings or use an external mouse.

On a controller, move with the left stick or D-pad and **aim with the right stick**. Release the stick to keep aiming in that direction, even when you turn around. Hold **R2 / RT** or the west button (Square on PlayStation, X on Xbox) to fire. Use **L1 / LB** for the previous weapon and **R1 / RB** for the next.

Once you've collected the lightning bolt, hold **L2 / LT** or the east button to sprint. Use the north or south button to jump, Down to interact and Start to pause. Press **✕ on PlayStation, A on Xbox or Enter** to skip the end-of-level tally and continue.

Stand at a hand scanner and press **Down** or **S**. Two beeps confirm the save. If you die, the scanner rebuilds you with 100 health and the ammo you had when you saved. Each level has its own save. From the title or demo, **F9** loads the most recent one.

### If macOS blocks Disabuse on first launch

Only follow these steps if you downloaded Disabuse directly from [GitHub Releases](https://github.com/deanthecoder/Disabuse/releases/latest) and trust the download.

1. Open the DMG, drag Disabuse into **Applications**, then try opening it from there.
2. If macOS says it can't verify the developer or check Disabuse for malicious software, dismiss the alert.
3. Go to **System Settings → Privacy & Security**, scroll down to **Security** and click **Open Anyway** for Disabuse. Confirm the prompt and authenticate if asked.

If macOS says Disabuse **is damaged** or **will damage your computer**, don't override the warning. See [Apple's guide to opening apps safely](https://support.apple.com/en-gb/102445).

## What I added

- **Simulated fire and smoke.** Firebombs skip along the floor, setting fire to anything unfortunate enough to get in the way. Even the charred ants smoulder for a few seconds.
- **Dynamic lighting and shadows.** Plasma bolts light up the room as they fly past. Watch your shadow soften as it crosses a pane of glass, then sharpen again on the steel frame.
- **Little touches around the factory.** Dust drifts through the light. The ventilation fans all turn at different speeds, and you can hear the difference as you walk past. When the floor gives way, the green strips turn red and alarm lights sweep across the walls.
- **A new industrial soundtrack.** You can hear a lift whirring, the crackle of a nearby force field and, when things get desperate, your own breathing inside the helmet.
- **A bit of a mess.** Blood runs down the walls and pools on the floor. Walk through it and you'll leave a trail. Puddles reflect the action and wet footprints dry behind you.
- **A live demo.** Leave the game running and watch the computer play all three levels. It finds the secrets in Level 1 and takes its weapons and ammo through the rest of the campaign.
- **Widescreen and CRT scanlines.** You can see further down the corridors. I've also smoothed the diagonals on the ramps and added a little shading where the walls meet the floor.

## A bit of history

There are a few games from my childhood that have really stuck with me.

Seeing *Golden Axe* in the arcade for the first time was awesome. I used to spend hours just watching other people play it, rationing my coins so they'd last me the whole day. I recently had a go at [recreating Golden Axe](https://github.com/DeanTheCoder/GoldenAxe), adding a few effects of my own as a tribute to the original.

*Wolfenstein 3D* was the first game that made me feel as though I was actually **in** the game. I spent ages on [Wolfenshine](https://github.com/DeanTheCoder/Wolfenshine), seeing how far I could push the lighting and other effects whilst keeping the look and feel I remembered.

And then there was *Abuse*.

I remember playing the shareware version and being bowled over by how atmospheric it was. The artwork was gorgeous, the animation was so smooth for the time, and those sound effects! I think it was the first game I'd played where I moved with the keyboard and aimed with the mouse. I could run away from the baddies whilst still shooting at them. :)

Thankfully, Jonathan Clark, Dave Taylor and the team at Crack dot Com [released the source code and made the shareware artwork available for reuse](https://sources.debian.org/src/abuse/2.00-12/README/). It's quite something to be able to look through the code of a game you loved as a kid and find out how they did it.

I actually started Disabuse a long time ago and only recently came back to it. I've been coding for over 35 years now, so I've built up quite a library of code for real-time effects, from particle systems and lighting to fluid simulation. I've also spent a fair bit of time [writing shaders for the GPU on Shadertoy](https://www.shadertoy.com/user/dean_the_coder), so this project allows me to pull much of that together into a single project.

For Disabuse I wanted to see what I could do with a modern CPU. I wrote my own game engine from scratch in C#, without Unity, Unreal or Godot. I used the original *Abuse* code as a reference for how the game plays, and kept the original artwork with a few tweaks applied on the fly.

If you run past a vent and think *“Hang on, did the steam actually do that in the original?”* I'll consider that a win. :)

## What's next?

- **A suit upgrade, perhaps?** I liked the nanosuit in *Crysis*. Give me one rechargeable battery and a choice. Do I use it for extra armour, a burst of speed, or a few seconds of invisibility to sneak past the ants?
- **Sound effects.** I'd like to revisit the weapons and explosions in particular. I want to feel a bit more of the blast when that floor goes up.
- **A custom weapon.** I'm torn between that bouncing disc and something inspired by the *Unreal Tournament* Flak Cannon. There's a fairly obvious solution to that dilemma. :)

## Credits

The level layout, player, ants, machinery and industrial tiles come from Crack dot Com's original *Abuse* shareware release.

Crack dot Com's [release statement](https://sources.debian.org/src/abuse/2.00-12/README/) excludes Bobby Prince's original sound effects. Disabuse includes no original sound, music or retail-only data.

- **Factory ambience** — [Construction site by newlocknew](https://freesound.org/people/newlocknew/sounds/880644/) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). I slowed, filtered and crossfaded two excerpts over the turbine hum.
- **Ant voices** — [CVLTIV8R’s alien vocal](https://freesound.org/people/CVLTIV8R/sounds/803951/) layered with Breviceps’ [attack snarl](https://freesound.org/people/Breviceps/sounds/466830/) and [dragon growls](https://freesound.org/people/Breviceps/sounds/479380/) ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).
- **Player death** — I mixed [julianmateo_’s explosion](https://freesound.org/people/julianmateo_/sounds/522696/) with [JarredGibb’s impact](https://freesound.org/people/JarredGibb/sounds/217284/), [gristi’s metal smash](https://freesound.org/people/gristi/sounds/562198/), [RoozyDB’s gib](https://freesound.org/people/RoozyDB/sounds/504629/) and [Ryanz-Official’s splatter](https://freesound.org/people/Ryanz-Official/sounds/646569/). [SamsterBirdies’ scrap metal](https://freesound.org/people/SamsterBirdies/sounds/587443/) is in the blast and the bits of armour hitting the floor ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).
- **Weapon sounds** — I layered [Kurt’s gunshots](https://opengameart.org/content/gunshots) with [Kenney’s sci-fi sounds](https://opengameart.org/content/sci-fi-sounds), [SpringySpringo’s reloads](https://opengameart.org/content/gun-reload-sounds) and [rubberduck’s sci-fi effects](https://opengameart.org/content/50-cc0-sci-fi-sfx) ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).
- **Turrets** — I trimmed [qubodup’s Howitzer Artillery Gun Shot 03](https://freesound.org/people/qubodup/sounds/161341/) to half a second so the shots can overlap during a volley ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).
- **Collapsing floor** — [Astronomical Explosion by SamsterBirdies](https://freesound.org/people/SamsterBirdies/sounds/760509/) ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).

I built Disabuse with some help from OpenAI Codex, often pulling in my hand-written code from my other projects to help build this new one.

## Support

If you've enjoyed this project, you can [buy me a coffee](https://buymeacoffee.com/deanthecoder) and help fuel my next questionable programming decision. ☕
