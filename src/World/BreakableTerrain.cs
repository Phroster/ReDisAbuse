using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// Walls, ceiling panels and floor plates share a collision grid and damage model.
/// Linked sections wait for their sensor even when neighbouring blocks explode.
/// </summary>
internal sealed class BreakableTerrain
{
    private const int FrameTicks = 4;
    private static readonly Sprite[] Fire = Sequence("fire", 1, 7);
    private readonly BreakableSection[] m_sections;
    private readonly TrapDoor[] m_traps = Map.Objects.Where(o => o.Kind is "TRAP_DOOR2" or "TRAP_DOOR3")
        .Select(o => new TrapDoor(o)).ToArray();
    public ReadOnlySpan<BreakableSection> Sections => m_sections;
    private readonly BreakableSection[,] m_tiles = new BreakableSection[Map.Foreground.Length, Map.Foreground[0].Length];
    private readonly BreakableSection[] m_byId = new BreakableSection[Map.Objects.Length + 1];
    private readonly List<FloorFire> m_fires = [];
    private readonly int[] m_gateTicks = new int[Map.Objects.Length + 1];
    private readonly Dictionary<int, int> m_warnings = [];
    private BreakableSection m_hint;
    private int m_hintX, m_hintY;
    private const int HintPeriod = 150;
    private int m_lastBlast = -60;
    private readonly FloorFireMode m_mode;

    public BreakableTerrain(FloorFireMode mode)
    {
        m_mode = mode;
        m_sections = Map.Objects.Where(Supported).Select(o => new BreakableSection(o)).ToArray();
        foreach (var piece in m_sections)
        {
            m_byId[piece.Id] = piece;
            for (int y = piece.Top; y < piece.Top + piece.CollisionHeight; y += LevelMap.TileHeight)
            for (int x = piece.Left; x < piece.Left + piece.Width; x += LevelMap.TileWidth)
                m_tiles[y / LevelMap.TileHeight, x / LevelMap.TileWidth] = piece;
        }
    }

    internal void Save(BinaryWriter writer)
    {
        foreach (var piece in m_sections) piece.Save(writer);
        foreach (var trap in m_traps) writer.Write(trap.Frame);
        foreach (int tick in m_gateTicks) writer.Write(tick);
        writer.Write(m_warnings.Count);
        foreach (var (top, tick) in m_warnings)
        {
            writer.Write(top);
            writer.Write(tick);
        }
    }

    internal void Load(BinaryReader reader)
    {
        foreach (var piece in m_sections) piece.Load(reader);
        foreach (var trap in m_traps) trap.Frame = reader.ReadInt32();
        for (int i = 0; i < m_gateTicks.Length; i++) m_gateTicks[i] = reader.ReadInt32();
        int count = reader.ReadInt32();
        for (int i = 0; i < count; i++) m_warnings.Add(reader.ReadInt32(), reader.ReadInt32());
    }

    private static bool Supported(MapObject item)
    {
        if (item.Kind == "BLOCK") return true;
        if (!item.Kind.StartsWith("HIDDEN_WALL", StringComparison.Ordinal)) return false;
        if (item.Links.Length == 0) return true;
        var trigger = Map.Linked(item);
        return trigger.Kind == "DEATH_SENSOR" ||
               trigger.Kind == "GATE_DELAY" && Map.Linked(trigger).Kind is "SENSOR" or "SWITCH_ONCE";
    }

    public bool Contains(int x, int y)
    {
        if (SectionAt(x, y) != null) return true;
        foreach (var trap in m_traps)
            if (trap.Contains(x, y)) return true;
        return false;
    }

    private BreakableSection SectionAt(int x, int y)
    {
        if ((uint)x >= Map.Width || (uint)y >= Map.Height) return null;
        var piece = m_tiles[y / LevelMap.TileHeight, x / LevelMap.TileWidth];
        return piece is { Broken: false } && y >= piece.Surface ? piece : null;
    }

    public void Hit(int x, int y, int tick, int damage = PlasmaBolt.Damage) => SectionAt(x, y)?.Damage(damage, tick);

    public int WarningAge(int top, int tick) => m_warnings.TryGetValue(top, out int start) ? tick - start : -1;

    public bool Triggered(MapObject sensor) => sensor.Kind == "DEATH_SENSOR" &&
        sensor.Links.Length == 1 && m_byId[sensor.Links[0]] is { Broken: true };

    private bool Ready(BreakableSection piece, Factory game)
    {
        var trigger = piece.Trigger;
        if (trigger == null) return game.Tick >= piece.BreakAt;
        if (trigger.Kind != "GATE_DELAY") return Triggered(trigger);
        return SignalAge(trigger, game) >= 0;
    }

    // Resolve the chain from the switch to the floor, then from the floor to the hatch.
    private int SignalAge(MapObject trigger, Factory game)
    {
        if (Map == LevelTwo || trigger.Kind == "SWITCH_ONCE") return game.Devices.SwitchAge(trigger, game.Tick);
        ref int due = ref m_gateTicks[trigger.Id];
        if (due != 0) return game.Tick - due;
        var source = Map.Linked(trigger);
        // Arm the remote delay within a screen's height of the relay. Otherwise
        // the entire blast happens off screen while the player is still falling.
        if (source.Kind == "SWITCH_ONCE" && Math.Abs(game.Y - trigger.Y) > Factory.Height) return -1;
        bool armed = source.Kind == "SENSOR"
            ? game.Death == null && source.Senses(game.X, game.Y)
            : SignalAge(source, game) >= 0;
        if (!armed) return -1;
        due = game.Tick + trigger.Delay * FrameTicks;
        return game.Tick - due;
    }

    // Allocate one local simulation per connected group, and only when it breaks.
    private void StartFire(BreakableSection first)
    {
        var group = new List<BreakableSection> { first };
        for (int i = 0; i < group.Count; i++)
            foreach (var other in m_sections)
                if (group[i].Touches(other) && !group.Contains(other)) group.Add(other);

        var fire = new FloorFire(this, group.Min(s => s.Left), group.Min(s => s.Top),
            group.Max(s => s.Left + s.Width), group.Max(s => s.Top + s.Height));
        foreach (var section in group) section.Fire = fire;
        m_fires.Add(fire);
    }

    public void Update(Factory game)
    {
        if (game.Difficulty == Difficulty.Easy && game.Tick % HintPeriod == 60)
            PickHint(game);
        foreach (var trap in m_traps) trap.Update(game, SignalAge(trap.Trigger, game));
        bool firstPiece = true;
        foreach (var piece in m_sections)
        {
            if (piece.Broken) continue;
            bool ready = Ready(piece, game);
            // Only the tread sections have an inset surface. A shot can start
            // the collapse before the player ever reaches the linked sensor.
            if (piece.Surface > piece.Top && (ready ||
                piece.Trigger is { Kind: "GATE_DELAY" } relay && m_gateTicks[relay.Id] != 0))
                m_warnings.TryAdd(piece.Top, game.Tick);
            if (!ready) continue;
            if (m_mode != FloorFireMode.Sprites && piece.Fire == null) StartFire(piece);
            piece.Break(game.Tick);
            game.ShakeCocoons(piece.CentreX, piece.CentreY, 0.65f);
            piece.Fire?.Ignite(piece);
            WallDebris.Emit(game, piece.CentreX, piece.CentreY, 0, firstPiece, piece.Image, sound: false,
                hot: piece.Fire != null);
            firstPiece = false;
            // The recording already contains the whole chain reaction.
            // The original booms once per section, so let those overlap.
            if (game.Tick - m_lastBlast >= (OriginalSounds.Available ? 8 : 60) &&
                piece.CentreX - game.Camera >= -100 && piece.CentreX - game.Camera <= Factory.Width + 100 &&
                piece.CentreY - game.CameraY is >= -90 and <= Factory.Height + 90)
            {
                game.Play("blast", 1, piece.CentreX);
                m_lastBlast = game.Tick;
            }
            foreach (var other in m_sections)
                if (!other.Broken) other.Damage(BlastDamage(piece, other.X, other.Y, other.Height), game.Tick);
            foreach (var ant in game.Ants)
            {
                if (!ant.Active) continue;
                int damage = BlastDamage(piece, ant.X, ant.Y, ant.Pose(game.Tick).Height);
                if (damage > 0) ant.Damage(game, damage, piece.CentreX);
            }
        }
        foreach (var fire in m_fires) fire.Update();
    }

    // Original radius falloff, measured to the nearer of the top and bottom anchors.
    private static int BlastDamage(BreakableSection source, int x, int y, int height)
    {
        int radius = source.Large ? 110 : 50;
        int dx = Math.Abs(source.CentreX - x) / 2;
        int cy = source.Y - source.Height / 2;
        int dy = Math.Min(Math.Abs(cy - y), Math.Abs(cy - y + height)) / 2;
        int distance = dx + dy - Math.Min(dx, dy) / 2;
        return Math.Max(0, radius - distance) * (source.Large ? 120 : 60) / radius;
    }

    public void Draw(PixelSurface frame, int x, int y, AmbientOcclusion occlusion)
    {
        foreach (var trap in m_traps) trap.Draw(frame, x, y, occlusion);
        foreach (var piece in m_sections)
        {
            if (piece.Broken || piece.Left >= x + frame.Width || piece.Left + piece.Width <= x ||
                piece.Top >= y + frame.Height || piece.Top + piece.Height <= y) continue;
            var sprite = piece.Image;
            occlusion.AddFixture(sprite, piece.Left, piece.Top);
            sprite.Draw(frame, piece.Left - x, piece.Top - y, piece.Flip);
        }
    }

    // Catch one metal edge at a time, even on a wall built from many panels.
    private void PickHint(Factory game)
    {
        m_hint = null;
        double nearest = double.MaxValue;
        foreach (var piece in m_sections)
        {
            if (piece.Broken || piece.Trigger != null || piece.BreakAt != int.MaxValue) continue;
            double x = piece.CentreX - game.Camera, y = piece.CentreY - game.CameraY;
            if (x < 0 || x >= Factory.Width || y < 0 || y >= Factory.Height) continue;
            double distance = Math.Abs(piece.CentreX - game.X) + Math.Abs(piece.CentreY - (game.Y - 30));
            if (distance >= nearest) continue;
            m_hint = piece;
            nearest = distance;
        }
        if (m_hint == null) return;

        // Use a bright texel in the actual wall art and hold it through the pulse.
        var sprite = m_hint.Image;
        int best = 0;
        for (int y = 4; y < sprite.Height - 4; y += 2)
        for (int x = 4; x < sprite.Width - 4; x += 2)
        {
            int pixel = sprite.Pixel(x, y);
            if (pixel == 0) continue;
            int score = (pixel >> 8 & 255) + (int)(60 * ParticleNoise.RandomUnit(game.Tick + y * sprite.Width + x));
            if (score <= best) continue;
            best = score;
            m_hintX = m_hint.Left + (m_hint.Flip ? sprite.Width - 2 - x : x);
            m_hintY = m_hint.Top + y;
        }
        if (best == 0) m_hint = null;
    }

    public void DrawHints(PixelSurface frame, int x, int y, int tick)
    {
        int age = tick % HintPeriod - 60;
        if (age is < 0 or >= 22 || m_hint == null || m_hint.Broken || m_hint.BreakAt != int.MaxValue) return;
        float pulse = age < 6 ? age / 6f : (22 - age) / 16f;
        pulse *= pulse;
        int u = m_hintX - x, v = m_hintY - y;
        frame.Glow(u, v, 12, 8, 0x9bcfff, (byte)(54 * pulse));
        frame.Glow(u, v, 2 + (int)(8 * pulse), 2, 0xc6edff, (byte)(154 * pulse));
        frame.Glow(u, v, 2, 2 + (int)(4 * pulse), 0xf4ffff, (byte)(125 * pulse));
    }

    public void AddLights(int tick, Action<LightSource> add)
    {
        if (m_mode != FloorFireMode.Sprites)
        {
            foreach (var fire in m_fires) fire.AddLights(add);
            return;
        }
        foreach (var piece in m_sections)
        {
            int age = tick - piece.BreakAt;
            if (!piece.Broken || age >= Fire.Length * FrameTicks) continue;
            float power = 1 - age / (float)(Fire.Length * FrameTicks);
            add(new LightSource(piece.CentreX, piece.CentreY, 123, 110, new Vector3(1.1f, 0.46f, 0.12f) * power));
        }
    }

    public void DrawFire(PixelSurface frame, int x, int y, int tick, LevelLighting lighting)
    {
        foreach (var fire in m_fires) fire.Draw(frame, x, y, m_mode == FloorFireMode.Hybrid, lighting);
        if (m_mode == FloorFireMode.Simulation) return;
        foreach (var piece in m_sections)
        {
            int age = tick - piece.BreakAt;
            if (!piece.Broken || age >= Fire.Length * FrameTicks) continue;
            int opacity = Math.Min(168, (Fire.Length * FrameTicks - age) * 18);
            if (m_mode == FloorFireMode.Hybrid)
            {
                // Stagger the original flashes over the moving gas.
                age += (piece.Left / 60 + piece.Top / 30) % FrameTicks;
                opacity = Math.Clamp((22 - age) * 10, 0, 96);
            }
            if (opacity == 0) continue;
            var sprite = Fire[age / FrameTicks];
            int cx = piece.CentreX - x, cy = piece.CentreY - y;
            if (piece.Large)
            {
                sprite.Draw(frame, cx - 30 - sprite.Anchor, cy + 16 - sprite.Height / 2, opacity: opacity);
                sprite.Draw(frame, cx + 30 - sprite.Anchor, cy - 16 - sprite.Height / 2, true, opacity: opacity);
            }
            else sprite.Draw(frame, cx - sprite.Anchor, cy - sprite.Height / 2, opacity: opacity);
        }
    }
}
