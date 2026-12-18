<p>
  <a href="https://x.com/deanthecoder"><img src="https://img.shields.io/twitter/url/https/twitter.com/deanthecoder.svg?style=social&amp;label=Follow%20%40deanthecoder" alt="Follow @deanthecoder on X"></a>
  <a href="https://github.com/DeanTheCoder/Disabuse/stargazers"><img src="https://img.shields.io/github/stars/DeanTheCoder/Disabuse?style=social&amp;label=Star" alt="Star Disabuse on GitHub"></a>
  <a href="https://github.com/DeanTheCoder/Disabuse/releases"><img src="https://img.shields.io/badge/Releases-24292f?logo=github&amp;logoColor=white" alt="Disabuse releases"></a>
</p>

# Disabuse

**Remember firing backwards at a horde of ants whilst running for your life?**

I loved *Abuse*. I've rebuilt the first shareware level in C# for Windows, Mac and Linux, using the original map and pixel art. I wanted anyone who played it back in the day to think *“Hang on, did it always look this good?”*

I may have got a bit carried away with the explosions.

![The lights turn red and the floor explodes beneath the player and a pack of ants](img/floor.webp)

## What I added

- **Simulated fire and smoke.** Firebombs skip along the floor, setting fire to anything unfortunate enough to get in the way. Even the charred ants smoulder for a few seconds.
- **Dynamic lighting and shadows.** Plasma bolts light up the room as they fly past. Watch your shadow soften as it crosses a pane of glass, then sharpen again on the steel frame.
- **A new industrial soundtrack.** You can hear a lift whirring, the crackle of a nearby force field and, when things get desperate, your own breathing inside the helmet.
- **A bit of a mess.** Blood runs down the walls and pools on the floor. Walk through it and you'll leave a trail. Puddles reflect the action and wet footprints dry behind you.
- **A live demo.** Leave the game running and watch the computer play from start to finish. It knows where the secrets are, too.
- **Widescreen and CRT scanlines.** You can see further down the corridors. I've also smoothed the diagonals on the ramps and added a little shading where the walls meet the floor.

## Keep an eye on the ceiling

Look closely and you can see something moving inside each cocoon. Run underneath and they sway a little. Fire a rocket between them and they sway quite a lot.

![A rocket explodes between a row of hanging cocoons, sending them swinging](img/cocoons.webp)

## I only wanted a bit of steam

Each floor vent has its own little fluid simulation. Running past disturbs the steam, as does opening a door. Then I added fans, so of course they had to blow the steam about too.

![Two plumes of steam bend apart as the player runs underneath a ventilation fan](img/fan.webp)

## Play Disabuse

[Releases](https://github.com/DeanTheCoder/Disabuse/releases) · [Build from source](BUILD.md) · [Level 1 guide and secrets](GUIDE.md)

**Click or press a gameplay key to start.** Leave the title screen alone for eight seconds and the demo takes over. You can start your own run at any point. Head left off the starting ledge to get into the factory.

| Action | Keyboard and mouse |
| --- | --- |
| Move | Left / Right or A / D |
| Jump | Space, or W / Up away from the bottom lift stop |
| Ride a lift | Down / S at either stop, or Up / W to go back up |
| Save, use a switch, teleporter or exit | Down or S |
| Load last checkpoint / return to demo | F9 / Esc |
| Aim independently of movement | Move the mouse |
| Previous / next weapon | Scroll up / down or press `,` / `.` (no Shift) |
| Fire towards the crosshair | Left mouse button |
| Return to forward aim and shoot | Ctrl |
| Super speed after collecting the lightning bolt | Hold E or the right mouse button |
| Pause / restart | P / R |
| Toggle CRT | F2 |
| Full screen | Alt+Enter or Command+Enter on Mac |

The controller uses the D-pad or left stick, north or south to jump, Down to interact, west to shoot, left shoulder to cycle weapons and Start to pause. Hold the east button for super speed once you've picked it up.

Stand at a hand scanner and press **Down** or **S**. Two beeps confirm the save. If you die, the scanner rebuilds you with the health and ammo you had when you saved. The demo leaves your checkpoint alone.

<details>
<summary>Remember those DOOM cheats?</summary>

For a bit of DOOM nostalgia, type either code during play. Leave less than two seconds between letters. You'll hear a confirmation on the last keypress.

- **IDKFA** gives you all four weapons with 999 shots each. Type it again to refill them.
- **IDDQD** makes you invincible until you restart or load a checkpoint.

</details>

![The DIS in Disabuse flickers out, briefly revealing the original name](img/title.webp)

## Also worth a look

I gave [Golden Axe](https://github.com/DeanTheCoder/GoldenAxe) much the same treatment. That one has a fire-breathing dragon. And a frog.

## Credits

The level layout, player, ants, machinery and industrial tiles come from Crack dot Com's original *Abuse* shareware release.

The [developer's release statement](https://sources.debian.org/src/abuse/2.00-12/README) covers reuse of the shareware data and excludes the original WAV files. No original sound, music or retail-only data is included.

The collapsing floor uses [Astronomical Explosion by SamsterBirdies](https://freesound.org/people/SamsterBirdies/sounds/760509/) ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)). `Sounds/blast.wav` uses the full 12.3-second high-quality preview, levelled and converted to 24 kHz mono.

I built Disabuse with some help from OpenAI Codex.
