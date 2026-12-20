"""Record the live demo controller with a fixed seed, the CRT mask and stereo sound."""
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

def sound(name, channels=1):
    with wave.open(str(root / "Sounds" / (name + ".wav")), "rb") as f:
        assert (f.getframerate(), f.getnchannels(), f.getsampwidth()) == (24000, channels, 2)
        return np.frombuffer(f.readframes(f.getnframes()), dtype="<i2").astype(float)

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
    count = int(video.with_suffix(".mp4.frames").read_text()) * 400
    bed = sound("factory", 2).reshape(-1, 2)
    mix = np.resize(bed, (count, 2)) * 0.42
    mix[:8400] *= np.linspace(0, 1, 8400)[:, None]
    loops = {name: sound(name) for name in ("field", "breath", "speed", "fan", "cleaner")}
    positions = {}
    for cue in video.with_suffix(".mp4.cues").read_text().splitlines():
        tick, name, pan, gain, *pitch = cue.split()
        start = (int(tick)-1) * 400
        if name in loops:
            # A continuous loop with one stereo gain sample per simulation tick.
            samples = loops[name]
            if name not in positions or positions[name][0] != start:
                phase, last_gain = 0, np.zeros(2)
            else:
                _, phase, last_gain = positions[name]
            end = min(start + 400, count)
            level = float(gain) * np.sqrt([1-float(pan), float(pan)])
            n = end - start
            if pitch:
                # Keep fractional sample position across pitch changes and wraps.
                step = float(pitch[0])
                offsets = phase + np.arange(n)*step
                idx = offsets.astype(int)
                frac = offsets - idx
                block = samples[idx % len(samples)]*(1-frac) + samples[(idx+1) % len(samples)]*frac
                phase += n*step
            else:
                block = samples[phase:phase+n]
                phase += n
            mix[start:end] += block[:, None] * np.linspace(last_gain, level, n)
            positions[name] = end, phase % len(samples), level
            continue
        samples = sound(name)
        if pitch and float(pitch[0]) != 1:
            offsets = np.arange(0, len(samples), float(pitch[0]))
            samples = np.interp(offsets, np.arange(len(samples)), samples)
        samples = samples[:count-start] * float(gain) * 0.8
        mix[start:start + len(samples)] += samples[:,None] * np.sqrt([1-float(pan), float(pan)])
    mix[-7200:] *= np.linspace(1, 0, 7200)[:,None]
    # Soften only the loudest peaks when several voices and blasts overlap.
    peaks = np.abs(mix) > 30000
    mix[peaks] = np.sign(mix[peaks]) * (30000 + 2767 * np.tanh((np.abs(mix[peaks]) - 30000) / 2767))
    subprocess.run([ffmpeg, "-v", "error", "-y", "-i", str(video),
                    "-f", "s16le", "-ar", "24000", "-ac", "2", "-i", "pipe:0",
                    "-c:v", "copy", "-c:a", "aac", "-ar", "48000", "-b:a", "192k",
                    "-movflags", "+faststart", args.output],
                   input=np.clip(mix, -32767, 32767).astype("<i2").tobytes(), check=True)
