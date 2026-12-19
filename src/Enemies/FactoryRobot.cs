using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// The cleaner advances in its original direction. Juggernauts alternate a
/// stationary delay or one walking cycle with an animated grenade throw.
/// </summary>
internal sealed class FactoryRobot(MapObject source)
{
    private static readonly Sprite[] Cleaner = Sequence("clen", 1, 10);
    private static readonly Sprite[] Walk = Sequence("rwlk", 1, 13);
    private static readonly Sprite[] Throw = Sequence("robo", 1, 10);
    private static readonly Sprite[] Death = Sequence("jugdie", 1, 8);
    private readonly bool m_hidden = source.Kind == "ROB1" && source.Frame != 0;
    private int m_direction = source.Direction;
    private int m_age, m_throw, m_dead, m_fall;
    private bool m_grounded;
    public int X { get; private set; } = source.X;
    public int Y { get; private set; } = source.Y;
    public int Health { get; private set; } = source.Health;
    public bool IsCleaner { get; } = source.Kind == "ROB1";
    public bool Active => Health > 0 && (!m_hidden || m_age > 0);
    public bool CanLockOn(MapDevices devices) => Active && (IsCleaner || Awake(devices));
    public int CentreY => Y - 40;
    public int BodyX => X + (Image.Width / 2 - Image.Anchor) * m_direction;
    public int Reach => IsCleaner ? 78 : 48;
    private int CleanerFrame => m_age / 4 % Cleaner.Length;
    private Sprite Image => Health == 0 ? Death[m_dead / 4] :
        IsCleaner ? Cleaner[CleanerFrame] :
        m_throw > 0 ? Throw[(m_throw - 1) / 4] :
        source.Frame == 0 ? Walk[m_age / 4 % Walk.Length] : Throw[0];

    // Damage wakes a juggernaut even before the player trips its sensor.
    // Health persists through attack cycles and checkpoint restores.
    private bool Awake(MapDevices devices) =>
        source.Links.Length == 0 || (!IsCleaner && Health < source.Health) || devices.Enabled(Map.Linked(source));

    public void Update(Factory game)
    {
        if (Health <= 0)
        {
            if (m_dead < Death.Length * 4) m_dead++;
            return;
        }
        if (m_age == 0 && !Awake(game.Devices)) return;
        if (Math.Abs(X - game.X) > 640 || Math.Abs(Y - game.Y) > 360) return;
        m_age++;
        // Every sixth script tick for the cleaner, and each footfall for a walking juggernaut.
        if (IsCleaner ? m_age % 24 == 0 : source.Frame == 0 && m_throw == 0 && m_age is 8 * 4 or 13 * 4)
            game.PlayOriginal(IsCleaner ? "cleaner" : "stomp", X, Y);
        if (Health < source.Health)
        {
            // A damaged motor leaks occasional wisps, building to a steady trail.
            double damage = 1.0 - (double)Health / source.Health;
            if (ParticleNoise.RandomUnit(game.Tick + source.Id * 101) < 0.1 + 0.65 * damage)
            {
                var puff = SmokePuff.Emit(BodyX - m_direction * 6, Y - 76, game.Tick, damage * 4);
                game.Smoke.Add(puff with
                {
                    Lifetime = puff.Lifetime + (int)(damage * 60),
                    Scale = puff.Scale * 1.25,
                    Opacity = puff.Opacity * 1.5,
                    Soot = puff.Soot + (1 - puff.Soot) * damage
                });
            }
        }
        m_fall = Math.Min(12, m_fall + 1);
        for (int i = 0; i < m_fall; i++)
        {
            m_grounded = Map.Solid(X, Y) || game.Devices.Terrain.Contains(X, Y);
            if (m_grounded)
            {
                m_fall = 0;
                break;
            }
            Y++;
        }
        if (!IsCleaner && m_throw > 0)
        {
            if (++m_throw == 17)
            {
                game.Explosives.Add(new SpecialShot(X, Y - 48,
                    new Vector2(m_direction * source.JumpX, source.JumpY) * 0.5f));
                game.Play("thump", 0.65f, X, original: "throw");
            }
            if (m_throw >= Throw.Length * 4) m_age = m_throw = 0;
            return;
        }
        if (!IsCleaner && source.Frame == 0) m_direction = game.X < X ? -1 : 1;
        if (m_grounded && (IsCleaner || source.Frame == 0))
        {
            int step = IsCleaner ? source.JumpX / 2 : 1;
            int next = X + step * m_direction;
            int nose = next + m_direction * 42;
            bool blocked = Math.Abs(game.Y - Y) < 52 && (game.X - BodyX) * m_direction is > 0 and < 82 &&
                           !Map.Fits((int)game.X + m_direction * 5, (int)game.Y);
            if (!blocked && !Map.Solid(nose, Y - 26) && !game.Devices.StopsShot(nose, Y - 26) &&
                (IsCleaner || Map.Solid(next, Y + 6)))
                X = next;
        }
        if (!IsCleaner && m_age >= (source.Frame == 0 ? Walk.Length : source.Variant) * 4)
            m_throw = 1;
    }

    public bool RollerHits(double x, double feet)
    {
        // rob1.spe gives only clen0001, 0005 and 0009 an attack rectangle.
        // Its x range is 52..73 about anchor 50, doubled in our world.
        if (!IsCleaner || m_age == 0 || !Active || CleanerFrame is not (0 or 4 or 8)) return false;
        double forward = (x - X) * m_direction;
        const int halfWidth = 14;
        return forward + halfWidth >= 4 && forward - halfWidth <= 46 &&
               feet > Y - Image.Height && feet - 52 < Y;
    }

    public bool Contains(int x, int y)
    {
        if (!Active || Math.Abs(x - X) > 106 || y > Y + Factory.BootInset || y < Y - 105) return false;
        var sprite = Image;
        int u = sprite.Anchor + (x - X) * m_direction;
        int v = y - Y - Factory.BootInset + sprite.Height;
        return (uint)u < sprite.Width && (uint)v < sprite.Height && sprite.Opaque(u, v);
    }

    public void Damage(Factory game, int amount)
    {
        if (!Active || amount <= 0) return;
        Health = Math.Max(0, Health - amount);
        if (Health != 0) return;
        var fire = new FloorFire(game.Devices.Terrain, X, CentreY, X, CentreY);
        fire.Ignite(X, CentreY, 8);
        game.Fires.Add(fire);
        game.Sparks.Add(new SparkBurst(X, CentreY, game.Tick));
        game.Play("burst", 0.74f, X);
    }

    public void AddFigure(LevelLighting lighting)
    {
        if (!Active && (IsCleaner || m_dead >= Death.Length * 4)) return;
        var image = Image;
        // Centre the wide cleaner on its silhouette rather than its off-centre pivot.
        int? alpha = m_hidden && m_age < 60 ? m_age * 255 / 60 : null;
        var frame = lighting.AddFigure(BodyX, Y, 40, m_grounded, Factory.BootInset, alpha);
        image.Draw(frame, ActorLighting.Centre - image.Width / 2, ActorLighting.Feet - image.Height, m_direction < 0);
    }

    internal void Save(BinaryWriter writer)
    {
        writer.Write(X);
        writer.Write(Y);
        writer.Write(Health);
        writer.Write(m_direction);
        writer.Write(m_age);
        writer.Write(m_throw);
        writer.Write(m_dead);
        writer.Write(m_fall);
    }

    internal void Load(BinaryReader reader)
    {
        X = reader.ReadInt32();
        Y = reader.ReadInt32();
        Health = reader.ReadInt32();
        m_direction = reader.ReadInt32();
        m_age = reader.ReadInt32();
        m_throw = reader.ReadInt32();
        m_dead = reader.ReadInt32();
        m_fall = reader.ReadInt32();
    }
}
