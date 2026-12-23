"""Record the live demo controller with a fixed seed, the CRT mask and the original sounds and music."""
from pathlib import Path
import argparse
import shutil
import subprocess
import tempfile
import wave
import numpy as np

root = Path(__file__).resolve().parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("output", type=Path)
parser.add_argument("--4:3", dest="standard", action="store_true", help="Use the original 4:3 view")
levels = parser.add_mutually_exclusive_group()
levels.add_argument("--level3", action="store_true", help="Start the recording in Level 3 with a fresh loadout")
levels.add_argument("--level2", action="store_true", help="Start the recording in Level 2 with a fresh loadout")
args = parser.parse_args()
ffmpeg = shutil.which("ffmpeg")
if not ffmpeg:
    import imageio_ffmpeg
    ffmpeg = imageio_ffmpeg.get_ffmpeg_exe()

RATE = 44100
TICK = RATE // 60

def sound(path):
    """Return the samples from an imported file at the recording's rate, with one column per channel."""
    with wave.open(path, "rb") as f:
        assert f.getsampwidth() == 2
        rate = f.getframerate()
        samples = np.frombuffer(f.readframes(f.getnframes()), dtype="<i2").reshape(-1, f.getnchannels()) / 32768
    if rate == RATE:
        return samples
    # The songs use a lower rate than the effects.
    old = np.arange(len(samples))
    new = np.arange(0, len(samples), rate / RATE)
    return np.stack([np.interp(new, old, channel) for channel in samples.T], axis=1)

def stereo(pan):
    return np.sqrt([1 - pan, pan])

with tempfile.TemporaryDirectory() as temp:
    video = Path(temp) / "run.mp4"
    options = ["--4:3"] if args.standard else []
    if args.level3:
        options.append("--level3")
    if args.level2:
        options.append("--level2")
    subprocess.run(["dotnet", "build", "-c", "Release"], cwd=root, check=True)
    command = ["dotnet", "run", "--no-build", "-c", "Release", "--", "--check", "--autoplay",
               "--stream", str(video), *options]
    # Leave the pipe unbuffered so reading the header consumes no bytes from the first frame.
    with subprocess.Popen(command, cwd=root, stdout=subprocess.PIPE, bufsize=0) as game:
        width, height = map(int, game.stdout.readline().split())
        size = "1280:960" if args.standard else "1920:1080"
        subprocess.run([ffmpeg, "-v", "error", "-stats", "-stats_period", "10", "-f", "rawvideo",
                        "-pixel_format", "bgra", "-video_size", f"{width}x{height}", "-framerate", "60",
                        "-i", "pipe:0", "-vf", f"scale={size}:flags=lanczos,setsar=1",
                        "-c:v", "libx264", "-preset", "veryfast", "-crf", "15", "-pix_fmt", "yuv420p",
                        str(video)], stdin=game.stdout, check=True)
        if game.wait():
            raise subprocess.CalledProcessError(game.returncode, command)
    count = int(video.with_suffix(".mp4.frames").read_text()) * TICK
    mix = np.zeros((count, 2))
    effects, songs, field = {}, [], []
    for cue in video.with_suffix(".mp4.cues").read_text(encoding="utf-8").splitlines():
        tick, kind, pan, gain, path = cue.split(maxsplit=4)
        entry = (int(tick) - 1) * TICK, float(pan), float(gain), path
        if kind == "effect":
            effects.setdefault(path, []).append(entry)
        else:
            (songs if kind == "music" else field).append(entry)
    if not songs and not effects:
        raise SystemExit("Run the game and import your Abuse disc first.")
    for path, plays in effects.items():
        # As in the game, a file that plays again cuts itself off.
        samples = sound(path)
        for (start, pan, gain, _), end in zip(plays, [p[0] for p in plays[1:]] + [count]):
            part = samples[:max(0, min(end, count) - start)]
            mix[start:start + len(part)] += part * gain * 0.8 * stereo(pan)
    fade = int(RATE * 0.35)
    for (start, _, gain, path), end in zip(songs, [s[0] for s in songs[1:]] + [count]):
        part = np.resize(sound(path), (end - start, 2)) * gain * stereo(0.5)
        ramp = np.linspace(0, 1, min(fade, len(part)))[:, None]
        part[:len(ramp)] *= ramp
        part[len(part) - len(ramp):] *= ramp[::-1]
        mix[start:end] += part
    # The force fields share one loop, with a new stereo gain on each simulation tick.
    phase, last_end, last = 0, -1, np.zeros(2)
    for start, pan, gain, path in field:
        if start != last_end:
            samples, phase, last = sound(path), 0, np.zeros(2)
        last_end = min(start + TICK, count)
        n = last_end - start
        level = gain * stereo(pan)
        mix[start:last_end] += np.take(samples, range(phase, phase + n), axis=0, mode="wrap") * np.linspace(last, level, n)
        phase, last = (phase + n) % len(samples), level
    mix[-RATE * 3 // 10:] *= np.linspace(1, 0, RATE * 3 // 10)[:, None]
    # The same limiter as OriginalSounds.cs.
    mix *= 1.35
    size = np.abs(mix)
    mix = np.where(size > 0.65, np.copysign(0.65 + 0.35 * np.tanh((size - 0.65) / 0.35), mix), mix)
    subprocess.run([ffmpeg, "-v", "error", "-y", "-i", str(video),
                    "-f", "s16le", "-ar", str(RATE), "-ac", "2", "-i", "pipe:0",
                    "-c:v", "copy", "-c:a", "aac", "-ar", "48000", "-b:a", "192k",
                    "-movflags", "+faststart", args.output],
                   input=(mix * 32767).astype("<i2").tobytes(), check=True)
