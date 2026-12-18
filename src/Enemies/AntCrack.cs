using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// A sensor starts the whole brood, even if the player leaves its range.
/// </summary>
internal sealed class AntCrack
{
    private const int FrameTicks = 4;
    private static readonly Sprite[] Frames = Sequence("aisw", 2, 5);
    public static int CycleTicks => FrameTicks * Frames.Length;
    private readonly MapObject m_wall, m_sensor;
    private readonly int m_delay;
    private int m_start = -1, m_frame, m_released;

    public AntCrack(MapObject wall)
    {
        m_wall = wall;
        m_sensor = Map.Linked(wall);
        if (m_sensor.Kind == "GATE_DELAY")
        {
            m_delay = m_sensor.Delay * FrameTicks;
            m_sensor = Map.Linked(m_sensor);
        }
    }

    internal void Save(BinaryWriter writer)
    {
        writer.Write(m_start);
        writer.Write(m_frame);
        writer.Write(m_released);
    }

    internal void Load(BinaryReader reader)
    {
        m_start = reader.ReadInt32();
        m_frame = reader.ReadInt32();
        m_released = reader.ReadInt32();
    }

    public void Update(Factory game)
    {
        if (m_released == m_wall.SpawnCount) return;
        if (m_start < 0)
        {
            if (!m_sensor.Senses(game.X, game.Y) && !game.Devices.Terrain.Triggered(m_sensor)) return;
            m_start = game.Tick + m_delay;
        }
        int age = game.Tick - m_start - game.Devices.ReleaseDelay(m_wall, m_released);
        if (age < 0) return;
        int frame = age / FrameTicks;
        if (frame == m_frame) return;
        m_frame = frame;
        if (frame == 2)
            WallDebris.Emit(game, m_wall.X + m_wall.Direction * 8, m_wall.Y - 26, m_wall.Direction, m_released == 0);
        if (frame != 4) return;

        // The last frame is an empty split. Hand the emerging figure to the AI.
        game.Ants.Add(new Ant(m_wall, game.AntRandom, game.Ants.Count));
        m_released++;
    }

    public void Draw(PixelSurface frame, int x, int y, BreakableTerrain terrain)
    {
        if (m_frame is 2 or 3 || m_sensor.Kind == "DEATH_SENSOR" && !terrain.Triggered(m_sensor)) return;
        var sprite = Frames[m_frame];
        sprite.DrawFigure(frame, m_wall.X - x, m_wall.Y + 2 - y - sprite.Height, m_wall.Direction < 0);
    }

    public void AddFigure(LevelLighting lighting, int x, int y)
    {
        if (m_frame is not (2 or 3) || m_wall.X - x < -144 || m_wall.X - x > Factory.Width + 144 ||
            m_wall.Y - y < -120 || m_wall.Y - y > Factory.Height + 144) return;
        var sprite = Frames[m_frame];
        if (m_wall.Variant == 1) sprite = sprite.Alternate;
        var figure = lighting.AddFigure(m_wall.X, m_wall.Y + 2, sprite.Height / 2, false);
        sprite.DrawFigure(figure, ActorLighting.Centre, ActorLighting.Feet - sprite.Height, m_wall.Direction < 0);
    }
}
