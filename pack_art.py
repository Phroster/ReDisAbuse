"""Pack the first two campaign maps and their artwork from Debian's original shareware archive."""
import gzip
import hashlib
import json
import math
from pathlib import Path
import struct
import sys
import tarfile

# https://archive.debian.org/debian/pool/main/a/abuse-lib/abuse-lib_2.00.orig.tar.gz
archive = Path(sys.argv[1])
if hashlib.sha256(archive.read_bytes()).hexdigest() != "263997a5e4ea70ac3d187de824c09b9a6b4ce778bbec5d8cf8372c54b34b81df":
    sys.exit("Expected the unmodified abuse-lib 2.00 shareware archive.")

# Git blob IDs at darealshinji/abuse-game e5d094aea480918767ed91f34a73be9e344702e3.
# These files are identical in the two distributions. No external programs or audio.
sources = {
    "fore/foregrnd": "9d556e83a30a4f2b3bee70af1384bfc6c89d0818",
    "back/intro": "09734e5b34c24fb13b8a3d1efae8a2389ce15f59",
    "chars/push": "0137c61629856b39ab1c648c7e329a39cb754d6f",
    "chars/block": "647a587a8d89dc02a1993d1aacb1feabbb1cb2c6",
    "chars/lava": "9afaa7542646bcb676d6dae90c1436ed1916c200",
    "chars/step": "8a7b6c43791c09a0a86f1e8e295773f0473c822c",
    "jug": "113f3c875e31e453e6942e830e5dd3b64eb160ca",
    "rob1": "1d18d4737709f94413637daf4ca870aef57efd2c",
    "ball": "685f6d8dbbb3f985571684cee8f822e317e265ce",
    "bold": "daf65941673a44c7187b6d402cb659a5ae5caeeb",
    "cop": "4952f857f409f81650a1ea00cdff74403b4bfc91",
    "coptop": "02f8a653f6d9ce697bbf4d0207b9106b7f776fb0",
    "chars/sect": "fe387585a88138d1c90d84487dcadb9d38b8abad",
    "tints/ant/blue": "5b011f366dd720ee0f886714a5dcda9a45a9384b",
    "ant": "bc3a0aeea5f9e6a379c1a5c727bb37e6f6820cfe",
    "gun2": "3fdb4bf59bf3a266a654a0d2422b4c8315b28ae5",
    "tints/guns/orange": "aee7d6ccd9fa265d203e64ce3662a2c596907f30",
    "door": "06c80b61b1fe53b82923d3254260044424199558",
    "misc": "5bf63e1b26b3074fb49f0f198a2c61c38e141427",
    "statbar": "c4099bb2ed2250e8c4b8663183e3b68e73c697d9",
    "chars/teleport": "cc61078fb401badac58017d9fb5fdaa8cf26fc68",
    "chars/door": "1a4d20c4b08878ff8567375b9d8ab4198e8ae273",
    "chars/tdoor": "5b48a10da84365c5db8652a67f08bd79e53fc6a7",
    "chars/ammo": "9d11ef28f48c3e33ae4031b532a0eec5ba38ea77",
    "exp1": "de1367deb2b2f5fac7e9fa81178516cfc3e29fa7",
    "chars/platform": "76fcf052b18613c2d3fcfff852c0dbca4088c65d",
    "fore/techno": "e0691595ce70141ad8f6c51c5bfef57bbfe86944",
    "fore/techno2": "3c0f6f37e5a475d29242e7578c308759d93f7172",
    "fore/techno3": "bdd4804ffb09ceda2e5906611d59b81c47cdc908",
    "back/city": "2a6cf858cb006599ac474b1f397f769c6e37931d",
    "fore/techno4": "ad576b7aa492be559f8ce0855e09a73702c5de8b",
}


def verified_art(name):
    data = tar.extractfile("abuse-lib-2.00.orig/unpacked/art/" + name + ".spe").read()
    if hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest() != sources[name]:
        sys.exit("Unexpected contents in " + name)
    return dict(entries(data))


def entries(data):
    if data[:8] != b"SPEC1.0\0":
        raise ValueError("Unknown SPE signature")
    pos = 10
    for _ in range(struct.unpack_from("<H", data, 8)[0]):
        kind, length = data[pos:pos+2]
        key = data[pos+2:pos+1+length].decode("ascii")
        size, offset = struct.unpack_from("<II", data, pos+3+length)
        yield key, (kind, data[offset:offset+size])
        pos += 11+length


with tarfile.open(archive) as tar:
    art = {name: verified_art(name) for name in sources}
    levels = []
    for number in (1, 2):
        data = tar.extractfile(f"abuse-lib-2.00.orig/unpacked/levels/level{number:02}.spe").read()
        levels.append({name: value for name, (_, value) in entries(data)})

# Index zero is transparent. Retain native pixel sizes and each figure's x anchor.
pack = bytearray(art["cop"]["palette"][1][2:])
pack.extend(art["tints/ant/blue"]["palette"][1][2:])
pack.extend(art["tints/guns/orange"]["palette"][1][2:])
if len(pack) != 3 * 768:
    raise ValueError("Expected a 256-colour palette")


def add(file, key, label):
    kind, data = art[file][key]
    w, h = struct.unpack_from("<HH", data)
    end = 4+w*h
    anchor = data[end+1] if kind == 21 else 0
    pack_sprite("ant/" + label if file == "ant" else label, w, h, anchor, data[4:end])


def pack_sprite(label, w, h, anchor, pixels):
    pack.extend(struct.pack("<B", len(label)) + label.encode("ascii"))
    pack.extend(struct.pack("<HHB", w, h, anchor))
    pack.extend(pixels)


def sequence(file, prefix, indices, label=None):
    for i in indices:
        add(file, f"{prefix}{i:04}.pcx", (label or prefix) + str(i))


def resting_body():
    # The four flight frames are quarter turns. Turn the last one a further
    # 30 degrees to put both ends on the floor, keeping the palette indices.
    data = art["cop"]["4dbn0004.pcx"][1]
    w, h = struct.unpack_from("<HH", data)
    radius = math.ceil(math.hypot(w, h) / 2)
    c = math.cos(math.radians(30))
    pixels = {}
    for y in range(-radius, radius):
        for x in range(-radius, radius):
            u = math.floor(w/2 + c*x - 0.5*y)
            v = math.floor(h/2 + 0.5*x + c*y)
            if 0 <= u < w and 0 <= v < h and data[4+v*w+u]:
                pixels[x, y] = data[4+v*w+u]
    xs, ys = zip(*pixels)
    cols, rows = range(min(xs), max(xs)+1), range(min(ys), max(ys)+1)
    body = bytes(pixels.get((x, y), 0) for y in rows for x in cols)
    pack_sprite("settled", len(cols), len(rows), 0, body)


def hud_icons():
    # All eight weapons share a curved backing plate. Mask out the common
    # pixels once, leaving just the four silhouettes for the new bezel.
    plates = [art["statbar"][f"bweap{i:04}.pcx"][1][4:] for i in range(1, 9)]
    for i, plate in enumerate(plates[:4]):
        pixels = bytearray()
        for y in range(8, 18):
            for x in range(9, 32):
                p = y*42+x
                shared = sum(other[p] == plate[p] for other in plates) >= 5
                pixels.append(0 if shared else plate[p])
        pack_sprite(f"weapon{i}", 23, 10, 0, pixels)
    for i in range(30):
        add("statbar", f"bnum{i:02}", f"digit{i}")


hud_icons()
sequence("cop", "stopped", range(1, 7))
sequence("cop", "4wlk", range(1, 11))
sequence("cop", "4jmp", range(3, 6))
sequence("cop", "4fst", range(1, 11))
sequence("cop", "bot2", range(7, 13), "fastIdle")
sequence("cop", "4fjp", range(2, 7))
sequence("cop", "4flh", [2])
# Head, arm, leg and body. The electrical set has no separate head.
for suffix in "nfea":
    for part in ("alb" if suffix == "e" else "halb"):
        sequence("cop", "4d" + part + suffix, range(1, 5))
resting_body()
for key in ("jump_up", "jump_down"):
    add("cop", key, key)
for prefix in ("4gma", "4gre", "4gro", "4gfi"):
    sequence("coptop", prefix, range(1, 25))
sequence("misc", "4gre", range(1, 9), "grenade")
add("misc", "fast", "speed")
add("gun2", "stopped", "turret/closed")
sequence("gun2", "csht", (1, 2), "turret/open")
sequence("gun2", "cspn", range(1, 25), "turret/aim")
sequence("chars/sect", "sect", range(1, 25))
sequence("bold", "bold", range(1, 5))
add("bold", "bsmall", "bsmall")
sequence("exp1", "fire", range(1, 8))
sequence("ant", "aisw", range(2, 7))
add("ball", "heart", "heart")
for key in ("bullets_small", "bullets_large", "grenade_small", "grenade_large", "rocket_small", "firebomb_small"):
    add("chars/ammo", key, key)
add("ant", "ant", "cocoon")
sequence("ant", "hang", (1, 2, 4))  # Frame 3 duplicates frame 1.
sequence("ant", "wait", range(1, 4))
add("ant", "afh10001.pcx", "flinchUp")
add("ant", "afh20001.pcx", "flinchDown")
sequence("ant", "adib", range(1, 17))
for prefix, count in (("awlk", 10), ("atrn", 5), ("affc", 2), ("acff", 4), ("awkc", 10), ("cfire", 3)):
    sequence("ant", prefix, range(1, count + 1))
sequence("ant", "asht", range(2, 6))
add("ant", "dive", "dive")
add("ant", "ajmp.pcx", "leap")
sequence("door", "door", range(1, 6), "portal")
sequence("chars/door", "door", range(1, 7))
for prefix in ("tdor", "cdor"):
    sequence("chars/tdoor", prefix, range(1, 8))
sequence("chars/teleport", "beam", range(1, 6))
add("chars/teleport", "close", "pad")
for key in ("end_port1", "end_port2", "console", "switch_off1", "switch_on1"):
    add("misc", key, key)
add("chars/platform", "small_on", "lift")


sequence("cop", "4lad", range(1, 11))
sequence("chars/lava", "lava", range(1, 16))
add("chars/block", "block.pcx", "block")
add("chars/step", "step", "step")
sequence("misc", "spri", [1, 4])
sequence("chars/push", "push", range(1, 6))
for i in (0, 1):
    add("misc", f"{i}_indicator", f"indicator{i}")
sequence("jug", "robo", range(1, 11))
sequence("jug", "rwlk", range(1, 14))
sequence("jug", "jugdie", range(1, 9))
sequence("rob1", "clen", range(1, 11))


steel, city = set(), set()


def pack_map(number, level):
    def grid(name):
        data = level[name]
        width, height = struct.unpack_from("<II", data)
        # Strip the automap's visited flag.
        return [[v & 0x7fff for v in row] for row in struct.iter_unpack(f"<{width}H", data[8:])]


    def column(name):
        data = level[name]
        fmt = ("b", "h", "i")[data[0]]
        return [v for v, in struct.iter_unpack("<" + fmt, data[1:])]


    def object_names():
        data = level["describe_names"]
        while data:
            yield data[1:data[0]].decode("ascii")
            data = data[1+data[0]:]


    fg, bg = grid("fgmap"), grid("bgmap")
    banks = {int(key): bank for bank in art if bank.startswith("fore/") for key in art[bank] if key.isdigit()}
    bounds = {}
    for tile in sorted(set().union(*fg)):
        bank = banks[tile]
        if tile not in steel:
            add(bank, str(tile), "steel" + str(tile))
            steel.add(tile)
        # 30x15 pixels, three flag bytes, then a closed list of boundary vertices.
        record = art[bank][str(tile)][1]
        width, height = struct.unpack_from("<HH", record)
        start = 4 + width * height + 3
        count = record[start]
        bounds[tile] = list(record[start+1:start+1+2*count])
    for tile in sorted(set().union(*bg) - {0}):
        if tile not in city:
            bank = "back/city" if str(tile) in art["back/city"] else "back/intro"
            add(bank, str(tile), "city" + str(tile))
            city.add(tile)

    names = list(object_names())
    links = {}
    for a, b in struct.iter_unpack("<ii", level["object_links"][5:]):
        links.setdefault(a, []).append(b)
    states = column("aistate")
    objects = [dict(Id=i, Kind=names[k], X=x*2, Y=y*2, State=states[i-1], Links=links.get(i, []))
               for i, (k, x, y) in enumerate(zip(column("type"), column("x"), column("y")), 1)]
    # SENSOR uses the two velocity fields as activation half-extents.
    # Each object owns a counted list of tagged, 32-bit Lisp variables.
    values = level["lvars"]
    off_x, off_y = column("xacel"), column("yacel")
    pos = 0
    for obj, hp, rx, ry, direction, variant, frame in zip(objects, column("hp"), column("xvel"),
            column("yvel"), column("direction"), column("aitype"), column("cur_frame"), strict=True):
        count, = struct.unpack_from("<H", values, pos)
        pos += 2
        if obj["Kind"] in ("ANT_CRACK", "GATE_DELAY"):
            if count != 1 or values[pos] != 2:
                raise ValueError(f"Unexpected variables on object {obj['Id']}")
            value, = struct.unpack_from("<i", values, pos+1)
            if obj["Kind"] == "ANT_CRACK":
                obj.update(SpawnCount=value, Direction=direction, Variant=variant)
            else:
                obj.update(Delay=value)
        if obj["Kind"] == "SPRAY_GUN":
            if count != 6 or any(values[pos+i*5] != 2 for i in range(count)) or variant not in (0, 1):
                raise ValueError(f"Unexpected spray gun {obj['Id']}")
            delay, _, start, end, step, _ = (v for _, v in struct.iter_unpack("<Bi", values[pos:pos+30]))
            obj.update(Health=hp, Variant=variant, Delay=delay, StartAngle=start, EndAngle=end, AngleStep=step)
        if obj["Kind"] == "TRACK_GUN":
            _, _, delay, _, _, _, _, start, end, angle = (v for _, v in struct.iter_unpack("<Bi", values[pos:pos+5*count]))
            obj.update(Health=hp, Variant=variant, Delay=delay, StartAngle=start, EndAngle=end, Frame=angle)
        if obj["Kind"] in ("SPRING", "BLOCK", "JUGGER", "ROB1", "STEP", "LAVA", "SMART_PLAT_SMALL"):
            obj.update(Health=hp, Direction=direction, Variant=variant, JumpY=ry)
        if obj["Kind"] in ("JUGGER", "ROB1"):
            obj.update(JumpX=rx, Frame=struct.unpack_from("<i", values, pos+5*count-4)[0])
            if obj["Kind"] == "JUGGER":
                obj.update(JumpX=struct.unpack_from("<i", values, pos+1)[0],
                           JumpY=struct.unpack_from("<i", values, pos+6)[0])
        pos += 5*count
        if obj["Kind"] in ("TRAP_DOOR2", "TRAP_DOOR3"):
            obj.update(Direction=direction)
        if obj["Kind"].startswith("HIDDEN_WALL"):
            obj.update(Health=hp, Frame=frame)
            if direction < 0:
                obj.update(Direction=direction)
        if obj["Kind"] == "SENSOR":
            index = obj["Id"] - 1
            obj.update(RangeX=rx*2, RangeY=ry*2, OffX=off_x[index]*2, OffY=off_y[index]*2)
        if obj["Kind"] in ("ANT_ROOF", "HIDDEN_ANT", "BOLDER"):
            obj["Health"] = hp
        if obj["Kind"] in ("ANT_ROOF", "HIDDEN_ANT", "SWITCH_DOOR") and number == 2:
            obj.update(Variant=variant, Direction=direction)
        if obj["Kind"] == "ANT_ROOF" and obj["State"] == 6:
            # These ants are already in flight when the room becomes active.
            obj.update(Direction=direction, JumpX=rx, JumpY=ry)
    if pos != len(values):
        raise ValueError("Unexpected trailing object variables")
    light_count, ambient = struct.unpack_from("<II", level["lights"])
    lights = [dict(X=x*2, Y=y*2, XShift=sx, YShift=sy, Inner=inner*2, Radius=outer*2, Kind=kind)
              for x, y, sx, sy, inner, outer, kind in struct.iter_unpack("<6iB", level["lights"][8:])]
    if len(lights) != light_count:
        raise ValueError("Unexpected light count")
    # Object and lamp links both start at one. SWITCH_DIMMER repurposes the
    # velocity columns as a signed radius change and a number of script ticks.
    for obj_id, lamp_id in struct.iter_unpack("<ii", level["light_links"][5:]):
        i = obj_id - 1
        obj = objects[i]
        if obj["Kind"] != "SWITCH_DIMMER" or not 1 <= lamp_id <= light_count:
            raise ValueError(f"Unexpected light link {obj_id} -> {lamp_id}")
        lights[lamp_id-1].update(SensorId=obj["Links"][0], Steps=column("yvel")[i],
                                 RadiusStep=-2*column("direction")[i]*column("xvel")[i])
    return dict(Ambient=ambient, Foreground=fg, Background=bg, Scroll=column("bg_scroll_rate"),
                Bounds=bounds, Objects=objects, Lights=lights)


maps = [pack_map(number, level) for number, level in enumerate(levels, 1)]
pack.append(0)
pack.extend(json.dumps(maps, separators=(",", ":")).encode("ascii"))
path = Path(__file__).with_name("Factory.art.gz")
path.write_bytes(gzip.compress(pack, mtime=0))
print(f"{len(sources)} verified art files, {len(steel)} foreground tiles, {len(maps)} maps. {path.stat().st_size:,} bytes.")
