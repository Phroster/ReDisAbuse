# Building Disabuse

Use the .NET 8 SDK and clone the two submodules with the game.

```sh
git clone --recurse-submodules https://github.com/DeanTheCoder/Disabuse.git
cd Disabuse
dotnet run -c Release
```

For an existing checkout, run `git submodule update --init --recursive`. [DTC.Core](https://github.com/DeanTheCoder/DTC.Core) supplies the shared game code. [DTC.Installer](https://github.com/DeanTheCoder/DTC.Installer) builds the release packages.

## Run and record

Widescreen is the default. The 854×480 view shows more of the factory on either side at the same pixel scale as the original 640×480 view. To play in 4:3, run `dotnet run -c Release -- --4:3`. Add `--mute` after the argument separator for silence.

The collapsing floor uses simulated fire and smoke by default. To compare the effects, run `dotnet run -c Release -- --fire=hybrid` to mix in the original explosion frames, or use `--fire=sprites` for the original sprite effect.

To jump straight to Level 2, run `dotnet run -c Release -- --level2`. This skips the title and uses your last difficulty setting. Add `--autoplay` to watch the computer play Level 2 from a fresh start on Normal. The title demo plays both levels, carrying weapons and ammunition into Level 2.

The original Level 1 has no speed pickup. Run `dotnet run -c Release -- --speed` to put one on the first ramp, just left of the starting point. Once you've collected it, double-tap a horizontal movement key and hold the second press to sprint, or hold E. You can also try the pickup at the end of Training.

To start with cheats enabled, try `dotnet run -c Release -- --idkfa --iddqd`. Use either switch or both. They apply to the demo and every fresh start.

Run `dotnet run -c Release -- --check` for a scripted traversal and restart check. Add `--autoplay` to test the live demo controller through both levels, or `--autoplay --level2` to check Level 2 on its own.

Run `python capture.py run.mp4` to record both levels at 1920×1080 and 60 fps. Use `python capture.py --level2 run.mp4` for Level 2 alone. This requires NumPy and FFmpeg (or imageio-ffmpeg). The recorder uses the live demo controller with a fixed seed, streams each frame to FFmpeg and mixes stereo audio offline. Use `python capture.py --4:3 run.mp4` for 1280×960 at the same frame rate.

## Original sounds and music

Disabuse doesn't include the original effects and music, and release packages must never contain them. Players can [import them from their own disc](GUIDE.md#original-sounds-and-music). The code is in `src/Import`. It reads the disc image and its LHA archives, converts the effects and renders the General MIDI songs with the Roland instrument set that comes with Windows (`gm.dls`).

The converted files go in `Disabuse/Original` under local application data, next to the saves. `capture.py` always records the new sounds.

## Release packages

In GitHub Actions, choose **Installers** and then **Run workflow**. Enter a major.minor version and choose the platforms. Leave **Create a GitHub release** off for a test build. For a release, enable it to publish the selected packages together once the builds succeed.

| Platform | Output |
| --- | --- |
| Windows x64 | Inno Setup installer and portable ZIP |
| macOS | Separate Apple silicon and Intel DMGs |
| Linux x64 | Compressed tar archive |

To build locally, use Python 3 on the target OS and run `python Installer/pack.py --version 0.1` from the root. Windows requires Inno Setup 6. The packer updates the project version and writes the packages under `dist/`. The platform settings live in [packaging.json](packaging.json).

## Assets

The game builds with the assets in this repository.

The build embeds `Factory.art.gz`. To regenerate it, download [abuse-lib_2.00.orig.tar.gz](https://archive.debian.org/debian/pool/main/a/abuse-lib/abuse-lib_2.00.orig.tar.gz) and run `python pack_art.py abuse-lib_2.00.orig.tar.gz`. The script checks the archive's SHA-256 and compares each art file against its pinned [abuse-game Git blob ID](https://github.com/darealshinji/abuse-game/tree/e5d094aea480918767ed91f34a73be9e344702e3/data/art) before packing selected graphics, their palettes and the first two campaign maps from the archive.

Run `python make_audio.py` with NumPy to regenerate the synthesised effects. Keep `factory.wav`, `blast.wav`, `antcall.wav`, `antdeath.wav`, `discharge.wav`, `antshot.wav`, `turretshot.wav`, `grenade.wav`, `launch.wav` and `firebomb.wav` in `Sounds`. The game and recorder use the finished mix in `factory.wav`. The generator only rebuilds its dry turbine layer. The sample and shareware data credits are in the [README](README.md#credits).
