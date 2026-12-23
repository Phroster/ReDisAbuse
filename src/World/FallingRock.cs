using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// Level 1's BOLDER objects have zero horizontal velocity. Each has its own
/// sensor and four pictures, held for three script ticks apiece.
/// </summary>
internal sealed class FallingRock(MapObject source)
{
    private static readonly Sprite[] Frames = Sequence("bold", 1, 4);
    public MapObject Sensor { get; } = Map.Linked(source);
    private readonly int m_floor = Map.FloorBelow(source.X, source.Y);
    private int m_age, m_speed;
    private double m_y = source.Y;
    private Sprite Image => Frames[m_age / 12 % Frames.Length];
    public int X => source.X;
    public int Y => (int)m_y;
    public int CentreY => Y - 40;
    public int Top => Y - 72;
    public int Health { get; private set; } = source.Health;
    public bool Broken { get; private set; }
    public bool Released => m_age > 0 || Broken;

    public bool Contains(int x, int y)
    {
        int u = x - X + Image.Anchor, v = y - Y + Image.Height;
        return !Broken && (uint)u < Image.Width && (uint)v < Image.Height && Image.Opaque(u, v);
    }

    // Use a stable outline inside the four rotating silhouettes.
    public bool Blocks(int x, int feet) =>
        !Broken && Math.Abs(x - X) < 44 && feet > Top && feet - 48 < Y - 8;

    public void Damage(int amount) => Health = Math.Max(0, Health - amount);

    internal void Save(BinaryWriter writer)
    {
        writer.Write(Health);
        writer.Write(Broken);
        writer.Write(m_age);
        writer.Write(m_speed);
        writer.Write(m_y);
    }

    internal void Load(BinaryReader reader)
    {
        Health = reader.ReadInt32();
        Broken = reader.ReadBoolean();
        m_age = reader.ReadInt32();
        m_speed = reader.ReadInt32();
        m_y = reader.ReadDouble();
    }

    public void Update(Factory game)
    {
        if (Broken || !game.Devices.Enabled(Sensor)) return;
        if (Health == 0)
        {
            Broken = true;
            game.ShakeCocoons(X, CentreY, 0.9f);
            WallDebris.Emit(game, X, CentreY, 0, true, Image, sound: false);
            game.Sparks.Add(new SparkBurst(X, CentreY, game.Tick));
            game.Play("burst", 0.76f, X, original: "rock");
            var pieces = game.Devices.Fragments;
            pieces.Add(new RockFragment(X, Y, -4, -8));
            pieces.Add(new RockFragment(X, Y, 4, -9));
            pieces.Add(new RockFragment(X, Y, 2, -5));
            pieces.Add(new RockFragment(X, Y, -3, -5));
            pieces.Add(new RockFragment(X, Y, -1, 2));
            return;
        }

        if (Y == m_floor && m_speed == 0) return;
        int previous = Y;
        // Integrate a native velocity step over four 60 Hz updates.
        if (m_age++ % 4 == 0) m_speed++;
        m_y += m_speed * 0.5;
        if (m_y >= m_floor)
        {
            m_y = m_floor;
            if (m_speed > 3)
            {
                game.Dust.Add(new LandingDust(X, Y + Factory.BootInset, game.Tick, m_speed / 14f));
                game.Play("thump", m_speed / 18f, X, original: "boulder");
            }
            m_speed = Math.Min(0, 2 - m_speed);
            m_age = (m_age + 3) & ~3;
        }
        game.MoveWithRock(this, Y - previous);
        HurtNearby(game, X, Y, 38, 30);
    }

    internal static void HurtNearby(Factory game, int x, int y, int radius, int damage)
    {
        bool Close(double u, double v) =>
            (x - u) * (x - u) + (y - v) * (y - v) < radius * radius;
        if (Close(game.X, Math.Clamp(y, game.Y - 48, game.Y))) game.HurtPlayer();
        foreach (var ant in game.Ants)
            if (ant.Active && Close(ant.X, ant.CentreY)) ant.Damage(game, damage, x);
    }

    public void AddFigure(LevelLighting lighting)
    {
        var figure = lighting.AddFigure(X, Y, 40, Y == m_floor, Factory.BootInset, roundRadius: 38);
        Image.DrawFigure(figure, ActorLighting.Centre, ActorLighting.Feet - Image.Height, false);
    }
}
