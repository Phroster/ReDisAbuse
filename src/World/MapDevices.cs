using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class MapDevices
{
    private static readonly Sprite ClosedGate = Get("door6");
    public readonly MapObject[] Portals = OfKind("TP_DOOR", "TELE2");
    public readonly MapObject[] Gates = OfKind("SWITCH_DOOR");
    public readonly MapObject[] Switches = OfKind("SWITCH", "SWITCH_ONCE");
    public readonly FactoryRobot[] Robots = OfKind("JUGGER", "ROB1").Select(o => new FactoryRobot(o)).ToArray();
    public readonly Turret[] Turrets = OfKind("SPRAY_GUN", "TRACK_GUN").Select(o => new Turret(o)).ToArray();
    public readonly ForceField[] Fields = OfKind("FORCE_FIELD").Select(o => new ForceField(o)).ToArray();
    public readonly FallingRock[] Rocks = OfKind("BOLDER").Select(o => new FallingRock(o)).ToArray();
    public readonly List<RockFragment> Fragments = [];
    public readonly SwitchedLight[] Dimmers = Map.Lights.Where(l => l.SensorId != 0).Select(l => new SwitchedLight(l)).ToArray();
    private readonly MapObject[] m_sensors;
    private readonly MapObject[] m_logic = Map.Number >= 2 ? SignalOrder() : [];
    public readonly (MapObject Start, MapObject End)[] Ladders = BuildLadders();
    public readonly MapObject[] Steps = OfKind("STEP");
    public readonly MapObject[] Pushers = OfKind("PUSHER");
    public readonly MapObject[] Lava = OfKind("LAVA");
    private readonly MapObject[] m_springs = OfKind("SPRING");
    public readonly MapLift[] Lifts = OfKind("SMART_PLAT_SMALL").Select(o => new MapLift(o)).ToArray();
    public readonly AntCrack[] Cracks = OfKind("ANT_CRACK").Select(o => new AntCrack(o)).ToArray();
    public readonly Pickup[] Pickups;
    private readonly Dictionary<int, Pickup> m_pickupsById;
    private readonly MapObject[] m_antMovers = Map.Objects.Where(o =>
        o.Kind == "SWITCH_MOVER" && o.Links.Length > 1 && Map.Linked(o, 1).Kind == "ANT_ROOF").ToArray();
    private readonly MapObject m_mover = Map.Objects.SingleOrDefault(o =>
        o.Kind == "SWITCH_MOVER" && o.Links.Length > 1 && Map.Linked(o, 1).Kind == "TELE2");
    private readonly MapObject m_station, m_packSensor, m_padSensor;
    private readonly MapObject[] Stations = OfKind("RESTART_POSITION");
    public readonly BreakableTerrain Terrain;
    public readonly MapObject Exit = Map.Find("NEXT_LEVEL");
    private readonly int[] m_frames = new int[Map.Objects.Length + 1];
    private readonly int[] m_openedAt = new int[Map.Objects.Length + 1];
    private readonly bool[] m_enabled = new bool[Map.Objects.Length + 1];
    private int m_gateTick = -1;
    /// <summary>The original gave each of these its own sound. The new ones share a relay.</summary>
    public List<(string Cue, MapObject Source)> Cues { get; } = [];
    private readonly int[][] m_releases = new int[Map.Objects.Length + 1][];

    public MapDevices(Random random, FloorFireMode fireMode, bool speedPickup)
    {
        Terrain = new BreakableTerrain(fireMode);
        m_sensors = Map.Number >= 2 ? OfKind("SENSOR") : Turrets.Select(gun => gun.Trigger).Where(o => o.Kind == "SENSOR")
            .Concat(Fields.Select(f => f.Sensor)).Concat(Rocks.Select(r => r.Sensor)).Distinct().ToArray();
        var items = OfKind("HEALTH", "POWER_FAST", "MBULLET_ICON5", "MBULLET_ICON20",
            "GRENADE_ICON2", "GRENADE_ICON10", "ROCKET_ICON2", "FBOMB_ICON1");
        // Level 1 has no speed pickup. The optional test one sits on the opening ramp.
        if (speedPickup && Map == Campaign) items = [.. items, new MapObject(0, "POWER_FAST", 240, 190, 0, [])];
        Pickups = items.Select(o => new Pickup(o, Terrain)).ToArray();
        m_pickupsById = Pickups.ToDictionary(p => p.Id);
        // The station and the inverted pickup sensor feed the mover's AND gate.
        if (m_mover != null)
        {
            var gate = Map.Linked(m_mover);
            m_station = Map.Linked(gate);
            m_packSensor = Map.Linked(Map.Linked(gate, 1));
            m_padSensor = Map.Objects.Single(o => o.Kind == "SENSOR" && o.Links.Contains(m_mover.Id));
        }
        // Shuffle each sensor's group once per wave. A minimum gap keeps even
        // opposing walls from releasing a pair on the same tick.
        var ambushes = Map.Objects.Where(o => o.Links.Length > 0 &&
            o.Kind is "ANT_CRACK" or "ANT_ROOF" or "HIDDEN_ANT").GroupBy(o => o.Links[0]);
        foreach (var group in ambushes)
        {
            var sources = group.ToArray();
            foreach (var source in sources)
                m_releases[source.Id] = new int[Math.Max(1, source.SpawnCount)];

            int delay = random.Next(4);
            int waves = sources.Max(o => m_releases[o.Id].Length);
            for (int wave = 0; wave < waves; wave++)
            {
                random.Shuffle(sources);
                foreach (var source in sources)
                {
                    var releases = m_releases[source.Id];
                    if (wave >= releases.Length) continue;
                    if (wave > 0)
                        delay = Math.Max(delay, releases[wave - 1] + AntCrack.CycleTicks + random.Next(2, 11));
                    releases[wave] = delay;
                    delay += random.Next(5, 10);
                }
            }
        }
    }

    private static (MapObject, MapObject)[] BuildLadders()
    {
        // Stacked runs share a landing. Join them before applying the grab
        // tolerance, otherwise the upper run pulls the player up a few rungs.
        var runs = new List<(MapObject Start, MapObject End)>();
        foreach (var start in OfKind("LADDER").Where(o => o.Links.Length > 0).OrderBy(o => o.Y))
        {
            var end = Map.Linked(start);
            int above = runs.FindIndex(r => Math.Abs(r.End.Y - start.Y) <= 12 &&
                Math.Abs(r.Start.X - start.X) <= 8 && Math.Abs(r.End.X - end.X) <= 8);
            if (above < 0) runs.Add((start, end));
            else runs[above] = (runs[above].Start, end);
        }
        return runs.ToArray();
    }

    // The editor stores links in both directions for some markers. Follow only
    // logical inputs, evaluating each gate before its dependants.
    private static MapObject[] SignalOrder()
    {
        var seen = new HashSet<int>();
        var ordered = new List<MapObject>();
        foreach (var obj in Map.Objects) Visit(obj);
        return ordered.ToArray();

        void Visit(MapObject obj)
        {
            if (obj.Kind != "DEATH_SENSOR" && !obj.Kind.StartsWith("GATE_", StringComparison.Ordinal)) return;
            if (!seen.Add(obj.Id)) return;
            foreach (int id in obj.Links) Visit(Map.Objects[id - 1]);
            ordered.Add(obj);
        }
    }

    private void UpdateLogic(int tick)
    {
        foreach (var obj in m_logic)
        {
            int high = 0;
            foreach (int id in obj.Links)
                if (m_enabled[id]) high++;
            bool value = obj.Kind switch
            {
                "DEATH_SENSOR" => PickupsCollected(obj),
                "GATE_AND" => high == obj.Links.Length,
                "GATE_NOT" => high == 0,
                "GATE_XOR" => high == 1,
                "GATE_OR" or "GATE_DELAY" => high > 0,
                _ => throw new InvalidDataException(obj.Kind)
            };
            if (obj.Kind == "GATE_DELAY")
            {
                // The original delay counts 15 Hz script frames on either edge.
                ref int elapsed = ref m_frames[obj.Id];
                if (value == Enabled(obj)) elapsed = 0;
                else if (++elapsed < 4 * obj.Delay) continue;
                else elapsed = 0;
            }
            if (value && !Enabled(obj)) m_openedAt[obj.Id] = tick;
            m_enabled[obj.Id] = value;
        }
    }

    public bool Blowing(MapObject jet) => jet.Links.Length == 0 || Enabled(Map.Linked(jet));

    public MapObject SpringAt(double x, double feet)
    {
        foreach (var pad in m_springs)
        {
            if (Frame(pad) > 0 || Math.Abs(x - pad.X) > 26 || feet < pad.Y - 12 || feet > pad.Y + 36) continue;
            m_frames[pad.Id] = 15;
            return pad;
        }
        return null;
    }

    public MapObject StationAt(double x, double y)
    {
        foreach (var station in Stations)
            if (Math.Abs(station.X - x) < 46 && Math.Abs(station.Y - y) < 64) return station;
        return null;
    }

    internal void Save(BinaryWriter writer)
    {
        writer.Write(m_gateTick);
        for (int i = 0; i < m_frames.Length; i++)
        {
            writer.Write(m_frames[i]);
            writer.Write(m_openedAt[i]);
            writer.Write(m_enabled[i]);
        }
        Terrain.Save(writer);
        foreach (var pickup in Pickups) pickup.Save(writer);
        foreach (var crack in Cracks) crack.Save(writer);
        foreach (var lift in Lifts) lift.Save(writer);
        foreach (var robot in Robots) robot.Save(writer);
        foreach (var turret in Turrets) turret.Save(writer);
        foreach (var rock in Rocks) rock.Save(writer);
        foreach (var field in Fields) field.Save(writer);
        foreach (var light in Dimmers) writer.Write(light.Elapsed);
    }

    internal void Load(BinaryReader reader)
    {
        m_gateTick = reader.ReadInt32();
        for (int i = 0; i < m_frames.Length; i++)
        {
            m_frames[i] = reader.ReadInt32();
            m_openedAt[i] = reader.ReadInt32();
            m_enabled[i] = reader.ReadBoolean();
        }
        if (m_mover != null && Enabled(m_mover)) RedirectPortal();
        Terrain.Load(reader);
        foreach (var pickup in Pickups) pickup.Load(reader);
        foreach (var crack in Cracks) crack.Load(reader);
        foreach (var lift in Lifts) lift.Load(reader);
        foreach (var robot in Robots) robot.Load(reader);
        foreach (var turret in Turrets) turret.Load(reader);
        foreach (var rock in Rocks) rock.Load(reader);
        foreach (var field in Fields) field.Load(reader);
        foreach (var light in Dimmers) light.Elapsed = reader.ReadInt32();
    }

    private void RedirectPortal()
    {
        int index = Array.FindIndex(Portals, p => p.Id == m_mover.Links[1]);
        Portals[index] = Portals[index] with { X = m_mover.X, Y = m_mover.Y };
        m_enabled[m_mover.Id] = true;
    }

    public int ReleaseDelay(MapObject source, int wave = 0) =>
        source.Links.Length == 0 ? 0 : m_releases[source.Id][wave];

    private static MapObject[] OfKind(params string[] kinds) => Map.Objects.Where(o => kinds.Contains(o.Kind)).ToArray();

    public int Frame(MapObject obj) => m_frames[obj.Id];
    public bool StartedOpening(MapObject obj, int tick) => tick > 0 && m_openedAt[obj.Id] == tick;
    public bool Enabled(MapObject obj) => m_enabled[obj.Id];

    public (int Found, int Total) Secrets()
    {
        // Three panels unlock linked sections. The rocket cache has a single
        // wide wall instead. The fifth secret is the redirected firebomb pad.
        int found = m_mover != null && Enabled(m_mover) ? 1 : 0, total = m_mover == null ? 0 : 1;
        foreach (var piece in Terrain.Sections)
        {
            if (piece.Trigger != null || !piece.OpensPassage && !piece.IsWideWall)
                continue;
            total++;
            if (piece.Broken) found++;
        }
        return (found, total);
    }

    public int SwitchAge(MapObject button, int tick) => Enabled(button) ? tick - m_openedAt[button.Id] : -1;

    public FactoryRobot RobotAt(int x, int y)
    {
        foreach (var robot in Robots)
            if (robot.Contains(x, y)) return robot;
        return null;
    }

    public Turret TurretAt(int x, int y)
    {
        foreach (var gun in Turrets)
            if (gun.Contains(x, y)) return gun;
        return null;
    }

    public FallingRock RockAt(int x, int y)
    {
        foreach (var rock in Rocks)
            if (Math.Abs(rock.X - x) <= 60 && rock.Contains(x, y)) return rock;
        return null;
    }

    public MapObject Portal(int id)
    {
        foreach (var portal in Portals)
            if (portal.Id == id) return portal;
        throw new ArgumentException($"Unknown portal {id}.");
    }

    // Taking the pack before redirecting the pad locks out the firebomb cache.
    public bool ReservedForPortal(Pickup item) =>
        m_mover != null && !Enabled(m_mover) && m_packSensor.Links.Contains(item.Id);

    // The pods in the starting passage wait for both packs to be taken.
    public bool PickupsCollected(MapObject sensor)
    {
        if (sensor.Kind != "DEATH_SENSOR" || sensor.Links.Length == 0) return false;
        foreach (int id in sensor.Links)
            if (!m_pickupsById.TryGetValue(id, out var item) || !item.Collected) return false;
        return true;
    }

    // The gate retracts upwards. Shots and light pass under the same moving edge.
    public int LowerEdge(MapObject gate) => gate.Y - (Frame(gate) switch
    {
        0 => 0,
        1 => 28,
        2 => 44,
        3 => 92,
        4 => 102,
        _ => 120
    });

    public bool StopsShot(int x, int y)
    {
        if (Terrain.Contains(x, y)) return true;
        foreach (var gate in Gates)
            if (x >= GateLeft(gate) && x < GateLeft(gate) + ClosedGate.Width &&
                y >= gate.Y - ClosedGate.Height && y < LowerEdge(gate))
                return true;
        foreach (var lift in Lifts)
            if (lift.Over(x) && y >= lift.Y && y < lift.Y + 18)
                return true;
        return false;
    }

    private const int PlayerReach = 34;

    private static int GateLeft(MapObject gate) =>
        gate.X - (gate.Direction < 0 ? ClosedGate.Width - ClosedGate.Anchor : ClosedGate.Anchor);

    // The shutter extends farther right than left. Use the same edges for
    // actors approaching the door and for the check before it closes.
    private static bool InDoorway(MapObject gate, int x, int feet, int reach)
    {
        int left = GateLeft(gate);
        return x + reach > left && x - reach < left + ClosedGate.Width &&
               feet > gate.Y - ClosedGate.Height && feet < gate.Y + 42;
    }

    public int ClearOfDoors(int x, int feet, int reach)
    {
        foreach (var gate in Gates)
        {
            if (Frame(gate) == 5 || !InDoorway(gate, x, feet, reach)) continue;
            int left = GateLeft(gate);
            return x < left + ClosedGate.Width / 2 ? left - reach : left + ClosedGate.Width + reach;
        }
        return x;
    }

    public MapLift LiftUnder(double x, double feet)
    {
        foreach (var lift in Lifts)
            if (lift.Under(x, feet)) return lift;
        return null;
    }

    public bool Blocks(int x, int feet)
    {
        foreach (var gun in Turrets)
            if (gun.Blocks(x, feet)) return true;
        foreach (var rock in Rocks)
            if (rock.Blocks(x, feet)) return true;
        if (Terrain.Contains(x - 8, feet - 1) || Terrain.Contains(x + 8, feet - 1) ||
            Terrain.Contains(x - 8, feet - 24) || Terrain.Contains(x + 8, feet - 24) ||
            Terrain.Contains(x - 8, feet - 48) || Terrain.Contains(x + 8, feet - 48)) return true;
        return ClearOfDoors(x, feet, PlayerReach) != x;
    }

    public bool Update(int tick, double x, double y, bool use, List<Ant> ants)
    {
        bool clunk = false;
        Cues.Clear();
        foreach (var pad in m_springs)
            if (Frame(pad) > 0) m_frames[pad.Id]--;
        // A short trip through the trigger starts the trap. Its reset area is much larger.
        foreach (var sensor in m_sensors)
            m_enabled[sensor.Id] = Enabled(sensor)
                ? Math.Abs(x - sensor.X) <= sensor.OffX && Math.Abs(y - sensor.Y) <= sensor.OffY
                : sensor.Senses(x, y);
        bool Near(MapObject obj, int range) => Math.Abs(x - obj.X) < range && Math.Abs(y - obj.Y) < 64;
        if (use && m_station != null && Near(m_station, 46) && !Enabled(m_station))
        {
            m_enabled[m_station.Id] = true;
            clunk = true;
        }
        // Move the actual return pad once, leaving the shared level data untouched.
        if (m_station != null && Enabled(m_station) && !Enabled(m_mover) && m_padSensor.Senses(x, y) && !PickupsCollected(m_packSensor))
            RedirectPortal();
        if (use && Map.Number >= 2 && StationAt(x, y) is { } station)
            m_enabled[station.Id] = true;
        MapObject button = null;
        if (use)
            foreach (var candidate in Switches)
                if (Near(candidate, 46) && (button == null || Math.Abs(candidate.X - x) < Math.Abs(button.X - x)))
                    button = candidate;
        if (button != null && (button.Kind != "SWITCH_ONCE" || !Enabled(button)))
        {
            m_enabled[button.Id] = !Enabled(button);
            m_openedAt[button.Id] = tick;
            Cues.Add(("switch", button));
            clunk = true;
        }
        UpdateLogic(tick);
        foreach (var mover in m_antMovers)
        {
            if (Enabled(mover) || !Enabled(Map.Linked(mover))) continue;
            m_enabled[mover.Id] = true;
            m_openedAt[mover.Id] = tick;
            foreach (var ant in ants) ant.MovePod(mover);
        }
        if (tick % 4 != 0) return clunk;
        foreach (var portal in Portals)
            if (portal.Kind == "TP_DOOR")
                Animate(portal, Near(portal, 110), 4);

        foreach (var door in Gates)
        {
            var trigger = Map.Linked(door);
            if (Map.Number >= 2)
            {
                if (Enabled(trigger) || Frame(door) != 5 || !Occupied(door))
                    Animate(door, Enabled(trigger), 5);
                continue;
            }
            if (trigger.Kind == "SWITCH_ONCE")
            {
                Animate(door, Enabled(trigger), 5);
                continue;
            }
            if (trigger.Kind == "GATE_XOR")
            {
                bool open = Enabled(Map.Linked(trigger)) ^ Enabled(Map.Linked(trigger, 1));
                if (!open && Frame(door) == 5 && Occupied(door)) continue;
                Animate(door, open, 5);
                continue;
            }

            // The four tunnel doors share a chain of delay gates and a sensor.
            int delay = 0;
            while (trigger.Kind == "GATE_DELAY")
            {
                trigger = Map.Linked(trigger);
                delay += 12;
            }
            if (m_gateTick < 0 && Near(Map.Linked(trigger), 80)) m_gateTick = tick;
            Animate(door, m_gateTick >= 0 && tick - m_gateTick >= delay, 5);
        }
        return clunk;

        bool Occupied(MapObject door)
        {
            if (InDoorway(door, (int)x, (int)y, PlayerReach)) return true;
            foreach (var ant in ants)
                if (ant.Active && InDoorway(door, ant.X, ant.Y, Ant.DoorReach)) return true;
            return false;
        }

        void Animate(MapObject obj, bool open, int last)
        {
            if (open && Frame(obj) == 0)
            {
                m_openedAt[obj.Id] = tick;
                Cues.Add((obj.Kind == "TP_DOOR" ? "portalopen" : "door", obj));
                clunk = true;
            }
            else if (!open && Frame(obj) == last)
                Cues.Add((obj.Kind == "TP_DOOR" ? "portalclose" : "door", obj));
            m_frames[obj.Id] = Math.Clamp(Frame(obj) + (open ? 1 : -1), 0, last);
        }
    }
}
