"""Builds the Windows release: python tools/release.py

The ZIP in dist/ holds the program, a short guide, the credits and the licences of the libraries.
Nothing in it comes from the original disc.
"""
import hashlib
import json
import os
import re
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-msvc"
BUILD = ROOT / "target" / "release-zip"

GUIDE = """ReDisAbuse {version}

1. Run ReDisAbuse.exe. Windows may warn you the first time, because the program isn't signed.
2. Choose your own Abuse CD: an ISO file, or DISK3.DAT on the disc itself.
   You can also drop the file onto the game. You only do this once.
3. Press H in the game for help, and F11 to leave or enter full screen.

You need the original disc. This download contains no levels, sounds or music.

Source code, controls and everything else: https://github.com/Phroster/ReDisAbuse
"""


def build():
    # The paths of the libraries would otherwise carry the name of whoever builds this into the program.
    # The C runtime goes in as well, so that nobody has to install it.
    flags = [f"--remap-path-prefix={Path.home()}=home", f"--remap-path-prefix={ROOT}=redisabuse",
             "-Ctarget-feature=+crt-static"]
    env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
    subprocess.run(["cargo", "build", "--release", "--locked", "--target", TARGET, "--target-dir", str(BUILD)],
                   cwd=ROOT, env=env, check=True)
    return BUILD / TARGET / "release" / "ReDisAbuse.exe"


def packages():
    text = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET],
                          cwd=ROOT, check=True, capture_output=True, encoding="utf8").stdout
    data = json.loads(text)
    used = {node["id"] for node in data["resolve"]["nodes"]}
    found = [p for p in data["packages"] if p["id"] in used]
    version = next(p["version"] for p in found if p["name"] == "redisabuse")
    # Cargo wants three numbers. The releases have two, like those of Disabuse.
    return version.removesuffix(".0"), sorted((p for p in found if p["name"] != "redisabuse"), key=lambda p: p["name"])


def licences(found):
    """The licence of each library, with every text once."""
    texts, rows = {}, []
    for p in found:
        folder = Path(p["manifest_path"]).parent
        numbers = []
        for file in sorted(folder.iterdir()):
            if file.is_file() and re.match(r"(licen[sc]e|copying|copyright|notice|unlicense)", file.name, re.I):
                text = file.read_text("utf8", "replace").replace("\r\n", "\n").strip()
                numbers.append(texts.setdefault(text, len(texts) + 1))
        note = f"texts {', '.join(map(str, sorted(set(numbers))))}" if numbers else "no text in the package"
        rows.append(f"{p['name']} {p['version']}: {p['license']} ({note}) {p['repository'] or ''}".rstrip())
    parts = ["ReDisAbuse uses the Rust standard library (MIT OR Apache-2.0) and these libraries.", "\n".join(rows)]
    parts += [f"{'=' * 20} {number} {'=' * 20}\n\n{text}" for text, number in texts.items()]
    return "\n\n".join(parts) + "\n"


def main():
    version, found = packages()
    program = build().read_bytes()
    name = Path.home().name
    if any(name.encode(code) in program for code in ("utf8", "utf-16-le")):
        sys.exit(f"The program contains the user name {name}")
    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    out = dist / f"ReDisAbuse-{version}-win-x64-portable.zip"
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        z.writestr("ReDisAbuse/ReDisAbuse.exe", program)
        z.writestr("ReDisAbuse/README.txt", GUIDE.format(version=version).replace("\n", "\r\n"))
        z.writestr("ReDisAbuse/CREDITS.md", (ROOT / "CREDITS.md").read_bytes())
        z.writestr("ReDisAbuse/LICENSES.txt", licences(found))
    print(out, f"{out.stat().st_size / 1e6:.1f} MB", hashlib.sha256(out.read_bytes()).hexdigest())


main()
