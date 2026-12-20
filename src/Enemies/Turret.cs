using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// A wall-mounted spray gun follows its programmed arc, even if the player moves away.
/// </summary>
internal sealed class Turret
{
    private const int FrameTicks = 4;
    private static readonly Sprite Closed = Get("turret/closed");
    private static readonly Sprite[] Opening = Sequence("turret/open", 1, 2);
    private static readonly Sprite[] Aim = Sequence("turret/aim", 1, 24);
    private readonly MapObject m_mount;
    private int m_open, m_angle, m_timer;
    private bool m_forward;
    private int Bearing => (m_angle + 7) / 15 % Aim.Length;
    private int Period => FrameTicks * (m_mount.Delay + 1);

    public MapObject Trigger { get; }
    public int X => m_mount.X;
    public int Y => m_mount.Y - 30;
    public int TargetX { get; }
    public int TargetY { get; }
    public int Health { get; private set; }
    public TurretWreck Wreck { get; private set; }
    public bool Active => Health > 0 && m_open > 0;
    private bool Orange => m_mount.Variant == 1;
    public Sprite Image
    {
        get
        {
            var sprite = m_open == 0 ? Closed : m_open <= Opening.Length
                ? Opening[Opening.Length - m_open]
                : Aim[Bearing];
            return Orange ? sprite.Alternate : sprite;
        }
    }

    public Turret(MapObject mount)
    {
        m_mount = mount;
        Trigger = Map.Linked(mount);
        Health = mount.Health;
        m_angle = mount.StartAngle;
        // Some mounts straddle a solid tile. Aim at the exposed half of the housing.
        float centre = (mount.StartAngle + mount.EndAngle) * MathF.PI / 360;
        TargetX = X + (int)MathF.Round(16 * MathF.Cos(centre));
        TargetY = Y - (int)MathF.Round(16 * MathF.Sin(centre));
    }

    internal void Save(BinaryWriter writer)
    {
        writer.Write(Health);
        writer.Write(m_open);
        writer.Write(m_angle);
        writer.Write(m_timer);
        writer.Write(m_forward);
    }

    internal void Load(BinaryReader reader)
    {
        Health = reader.ReadInt32();
        m_open = reader.ReadInt32();
        m_angle = reader.ReadInt32();
        m_timer = reader.ReadInt32();
        m_forward = reader.ReadBoolean();
        Wreck = Health == 0 ? new TurretWreck(this, -1, out _) : null;
    }

    public EnemyShot Update(Factory game)
    {
        if (Health <= 0)
        {
            Wreck?.Update(game);
            return null;
        }
        bool enabled = game.Devices.Enabled(Trigger) && Math.Abs(game.X - X) < 900 &&
                       Math.Abs(game.Y - m_mount.Y) < 800;
        if (m_timer > 0 && --m_timer > 0) return null;
        if (!enabled || m_open <= Opening.Length)
        {
            if (!enabled && m_open == 0) return null;
            // Don't expand the housing through someone standing on the folded gun.
            if (enabled && m_open == Opening.Length && OverlapsPlayer((int)game.X, (int)game.Y, true))
                return null;
            m_open += enabled ? 1 : -1;
            m_timer = m_open <= Opening.Length ? FrameTicks : NextDelay(game.Tick, Period / 2);
            // The first downward sweep starts at its lower limit.
            m_forward = false;
            m_angle = m_mount.StartAngle;
            return null;
        }

        if (m_mount.Kind == "TRACK_GUN")
        {
            int angle = (int)Math.Round(Math.Atan2(Y - game.Y + 24, game.X - X) * 180 / Math.PI);
            m_angle = Math.Clamp((angle + 360) % 360, m_mount.StartAngle, m_mount.EndAngle);
        }
        int step = m_forward ? m_mount.AngleStep : -m_mount.AngleStep;
        m_angle = Math.Clamp(m_angle + step, m_mount.StartAngle, m_mount.EndAngle);
        m_timer = game.ShotDelay(NextDelay(game.Tick, Period / 4));
        if (m_angle == m_mount.StartAngle) m_forward = true;
        else if (m_angle == m_mount.EndAngle) m_forward = false;

        // Start at the visible barrel on the 15-degree artwork but fire at the exact map angle.
        float barrel = Bearing * MathF.Tau / Aim.Length;
        int x = X + (int)MathF.Round(MathF.Cos(barrel) * 32);
        int y = Y - (int)MathF.Round(MathF.Sin(barrel) * 24);
        float radians = m_angle * MathF.PI / 180;
        var direction = new Vector2(MathF.Cos(radians), -MathF.Sin(radians));
        // Keep sweeping, but suppress shots buried in the jamb or facing
        // straight into it. A distant wall still gets the normal impact.
        if (Map.Solid(x, y) || game.Devices.StopsShot(x, y))
        {
            // A rounded barrel tip can sit one pixel inside a sloping tile.
            x += Math.Sign(direction.X);
            y += Math.Sign(direction.Y);
            if (Map.Solid(x, y) || game.Devices.StopsShot(x, y)) return null;
        }
        if (!game.ClearPath(x, y, x + (int)(direction.X * 16), y + (int)(direction.Y * 16))) return null;
        return new EnemyShot(x, y, direction, Orange);
    }

    // Spread the first shots across a full cycle, then vary each interval around the map rate.
    private int NextDelay(int tick, int variation)
    {
        double noise = ParticleNoise.RandomUnit(m_mount.Id * 7919 + tick);
        return Period - variation + (int)(noise * (variation * 2 + 1));
    }

    public bool Blocks(int x, int feet) => Health > 0 && OverlapsPlayer(x, feet, m_open > Opening.Length);

    private bool OverlapsPlayer(int x, int feet, bool extended)
    {
        // Match LevelMap.Fits, with the gun centre as the origin.
        int left = x - X - 8, right = x - X + 8;
        int top = feet - Y - 48, bottom = feet - Y - 1;
        if (!extended)
            return right >= -26 && left <= 26 && bottom >= -20 && top <= 20;
        if (right < -36 || left > 36 || bottom < -30 || top > 30) return false;

        // All 24 aiming frames share the same octagonal housing. Test its four
        // bevels against the nearest corners of the player, ignoring barrel rotation.
        return (bottom + 30) * 26 >= (-10 - right) * 24 &&
               (bottom + 30) * 24 >= (left - 12) * 22 &&
               (30 - top) * 24 >= (-12 - right) * 20 &&
               (30 - top) * 24 >= (left - 12) * 16;
    }

    public bool Contains(int x, int y)
    {
        if (!Active || Math.Abs(x - X) > 38 || Math.Abs(y - Y) > 32) return false;
        var sprite = Image;
        int u = x - X + sprite.Anchor, v = y - m_mount.Y + sprite.Height - 2;
        return (uint)u < sprite.Width && (uint)v < sprite.Height && sprite.Opaque(u, v);
    }

    public void Damage(Factory game, int amount)
    {
        if (!Active) return;
        Health = Math.Max(0, Health - amount);
        if (Health > 0) return;
        var fire = new FloorFire(game.Devices.Terrain, X, Y, X, Y);
        fire.Ignite(X, Y, 6);
        game.Fires.Add(fire);
        game.ShakeCocoons(X, Y, 0.7f);
        game.Sparks.Add(new SparkBurst(X, Y, game.Tick));
        Wreck = new TurretWreck(this, game.Tick, out var casing);
        WallDebris.Shatter(game, this, casing);
        game.Play("blast", 0.85f, X);
    }
}
