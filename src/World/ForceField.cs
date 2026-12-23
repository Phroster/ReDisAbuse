using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class ForceField
{
    private readonly int m_delay, m_top, m_bottom, m_pushTop;
    private int m_changed;
    public MapObject Sensor { get; }
    public int X { get; }
    public int CentreY => (m_top + m_bottom) / 2;
    public bool Active { get; private set; }

    public ForceField(MapObject source)
    {
        X = source.X;
        m_pushTop = source.Y;
        m_bottom = Map.FloorBelow(X, source.Y);
        // The editor marker hangs just below the ceiling. Extend only the arc
        // and its light, and leave free-standing fields in open rooms alone.
        m_top = source.Y;
        for (int y = source.Y - 1; y >= source.Y - LevelMap.TileHeight; y--)
        {
            if (!Map.Solid(X, y)) continue;
            m_top = y + 1;
            break;
        }
        Sensor = Map.Linked(source);
        while (Sensor.Kind == "GATE_DELAY")
        {
            m_delay += Sensor.Delay * 4;
            Sensor = Map.Linked(Sensor);
        }
    }

    internal void Save(BinaryWriter writer)
    {
        writer.Write(Active);
        writer.Write(m_changed);
    }

    internal void Load(BinaryReader reader)
    {
        Active = reader.ReadBoolean();
        m_changed = reader.ReadInt32();
    }

    public void Update(Factory game)
    {
        bool wasActive = Active;
        bool signal = game.Devices.Enabled(Sensor);
        if (signal == Active) m_changed = 0;
        else
        {
            if (m_changed == 0) m_changed = game.Tick;
            if (game.Tick - m_changed >= m_delay)
            {
                Active = signal;
                m_changed = 0;
                if (Active) game.Play("short", 0.34f, X);
            }
        }

        if (!Active || game.Level != Campaign || X < game.Camera - 64 || X > game.Camera + Factory.Width + 64 ||
            m_bottom < game.CameraY || m_top > game.CameraY + Factory.Height) return;

        // Spit sparks on power-up, then irregularly along the live arc.
        int seed = X * 397 + game.Tick;
        if (wasActive && (seed % 11 != 0 || ParticleNoise.RandomUnit(seed) > 0.45)) return;
        int y = m_top + (int)((m_bottom - m_top) * (0.08 + 0.84 * ParticleNoise.RandomUnit(seed + 1)));
        game.Sparks.Add(new SparkBurst(X, y, game.Tick, electrical: true));
    }

    // ff_push checks the player's feet. Ants and projectiles can pass through.
    public int? Push(double x, double feet)
    {
        if (!Active || feet < m_pushTop || feet > m_bottom + 40 || Math.Abs(x - X) >= 70) return null;
        return X + (x > X ? 70 : -70);
    }

    public LightSource Light => new(X, CentreY, 94, m_bottom - m_top + 18,
        new Vector3(0.37f, 0.48f, 1.05f));

    public void Draw(PixelSurface frame, int camera, int cameraY, int tick)
    {
        int x = X - camera, top = m_top - cameraY, bottom = m_bottom - cameraY;
        if (!Active || x < -40 || x >= frame.Width + 40 || top > frame.Height || bottom < 0) return;
        frame.Glow(x, (top + bottom) / 2, 27, bottom - top, 0x827eff, 102);
        int seed = X + tick / 3 * 431;
        for (int strand = 0; strand < 4; strand++)
        {
            int u = x;
            for (int y = top; y < bottom; y += 4)
            {
                int v = y + 4 >= bottom ? x : x + (int)(ParticleNoise.RandomUnit(seed++) * 13) - 6;
                int colour = strand switch { 3 => 0xd5e4ff, 2 => 0x8b93bf, _ => 0x474569 };
                frame.Line(u, y, v, Math.Min(y + 4, bottom), colour, strand == 3 ? 1 : 2);
                u = v;
            }
        }
        frame.Glow(x, top, 18, 12, 0x728aff, 168);
        frame.Glow(x, bottom, 18, 12, 0x728aff, 168);
    }
}
