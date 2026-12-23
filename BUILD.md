# Building Disabuse

Use the .NET 8 SDK and clone the two submodules with the game.

```sh
git clone --recurse-submodules https://github.com/DeanTheCoder/Disabuse.git
cd Disabuse
dotnet run -c Release
```

For an existing checkout, run `git submodule update --init --recursive`. [DTC.Core](https://github.com/DeanTheCoder/DTC.Core) supplies the shared game code. [DTC.Installer](https://github.com/DeanTheCoder/DTC.Installer) builds the release packages.

## Play in a browser

The browser build uses the .NET 10 SDK, WebAssembly and the same C# simulation and renderer as the desktop game. From the repository root, run

```sh
cd Browser
dotnet workload install wasm-tools
dotnet publish -c Release -o ../dist/browser
cd ..
python -m http.server 8080 --bind 127.0.0.1 --directory dist/browser/wwwroot
```

Open [localhost:8080](http://localhost:8080/) and click **Play** to enable sound. Checkpoints and difficulty stay in this browser for this site. The **Browser game** workflow publishes the same folder to GitHub Pages. In this fork it only runs when you start it by hand.

The page asks for the disc image as the desktop game does. It converts the sounds in the browser and keeps them, the image and the instruments in that browser's own database (`sounds.js`). Nothing is uploaded.

## Run and record

Widescreen is the default. The 854×480 view shows more of the factory on either side at the same pixel scale as the original 640×480 view. To play in 4:3, run `dotnet run -c Release -- --4:3`. Add `--mute` after the argument separator for silence.

The collapsing floor uses simulated fire and smoke by default. To compare the effects, run `dotnet run -c Release -- --fire=hybrid` to mix in the original explosion frames, or use `--fire=sprites` for the original sprite effect.

To start at Level 2 or 3, run `dotnet run -c Release -- --level2` or `dotnet run -c Release -- --level3`. This skips the title and uses your last difficulty setting. Add `--autoplay` for a fresh start on Normal. The title demo plays all three levels, carrying weapons and ammunition between them.

The original Level 1 has no speed pickup. Run `dotnet run -c Release -- --speed` to put one on the first ramp, just left of the starting point. Once you've collected it, double-tap a horizontal movement key and hold the second press to sprint, or hold E. You can also try the pickup at the end of Training.

To start with cheats enabled, try `dotnet run -c Release -- --idkfa --iddqd`. Use either switch or both. They apply to the demo and every fresh start.

Run `dotnet run -c Release -- --check` for a scripted traversal and restart check. Add `--autoplay` to test the live demo controller through all three levels. Add `--level2` or `--level3` alongside `--autoplay` to start the check later in the campaign.

Run `python capture.py run.mp4` to record the whole campaign at 1920×1080 and 60 fps. Use `python capture.py --level3 run.mp4` for the final level alone or `--level2` to record both later levels. This requires NumPy and FFmpeg (or imageio-ffmpeg). The recorder uses the live demo controller with a fixed seed, streams each frame to FFmpeg and mixes stereo audio offline. Use `python capture.py --4:3 run.mp4` for 1280×960 at the same frame rate.

## Original sounds and music

The repository has no sounds at all, and release packages must never contain the original ones. Players [import them from their own disc](GUIDE.md#your-abuse-disc), and the game stays locked until they do. The code is in `src/Import`. It reads the disc image and its LHA archives, converts the effects and renders the General MIDI songs with the Roland instrument set that comes with Windows (`gm.dls`).

The converted files go in `Disabuse/Original` under local application data, next to the saves. The game unlocks when every cue in `SoundImporter.cs` has a file there. Adding a cue locks the game for existing players until they import their disc again. A sound the game asks for without a cue stays silent.

`--check` runs without sound, so it doesn't need a disc. `capture.py` does, because it records the imported sounds and music.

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

The build embeds `Factory.art.gz`. To regenerate it, download [abuse-lib_2.00.orig.tar.gz](https://archive.debian.org/debian/pool/main/a/abuse-lib/abuse-lib_2.00.orig.tar.gz) and run `python pack_art.py abuse-lib_2.00.orig.tar.gz`. The script checks the archive's SHA-256 and compares each art file against its pinned [abuse-game Git blob ID](https://github.com/darealshinji/abuse-game/tree/e5d094aea480918767ed91f34a73be9e344702e3/data/art) before packing selected graphics, their palettes and all three campaign maps from the archive.

This fork removed the sounds made for Disabuse. The artwork credits are in the [README](README.md#credits).
