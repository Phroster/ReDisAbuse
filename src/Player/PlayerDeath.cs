using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class PlayerDeath
{
    private readonly List<DeathPart> m_parts = [];
    private DeathPart Body => m_parts[0];
    private readonly DeathKind m_kind;
    private readonly int m_x, m_y;
    private int m_slowTicks, m_poolTick, m_clatter;
    private BloodPool m_pool;
    public int Age { get; private set; }

    public PlayerDeath(Factory game, DeathKind kind)
    {
        m_kind = kind;
        m_x = (int)game.X;
        m_y = (int)game.Y - 32;
        char effect = kind switch
        {
            DeathKind.Electrical => 'e',
            DeathKind.Fire => 'f',
            DeathKind.Disintegration => 'a',
            _ => 'n'
        };
        void Launch(char part, int height, float vx, float vy)
        {
            int seed = game.Tick * 37 + m_x + 2 * m_parts.Count;
            vx *= 0.76f + (float)ParticleNoise.RandomUnit(seed) * 0.48f;
            vy *= 0.88f + (float)ParticleNoise.RandomUnit(seed + 1) * 0.24f;
            var piece = new DeathPart(part, effect, m_parts.Count,
                new Vector2(m_x, (int)game.Y - height), new Vector2(vx * game.Facing, vy));
            m_parts.Add(piece);
        }

        Launch('b', 12, 1.05f, -5.3f);
        Launch('a', 27, 3.1f, -4.7f);
        Launch('l', 4, -2.2f, -3.5f);
        Launch('a', 24, -3.6f, -4.1f);
        if (kind != DeathKind.Electrical) Launch('h', 43, -0.45f, -6.1f);

        game.Play("playerdeath", 0.85f, original: "death");
        if (kind != DeathKind.Normal)
            game.Play(kind == DeathKind.Fire ? "flare" : "short", 0.55f);
        game.Sparks.Add(new SparkBurst(m_x, m_y, game.Tick, organic: kind == DeathKind.Normal,
            electrical: kind is DeathKind.Electrical or DeathKind.Disintegration));
    }

    // The game clock receives real 60 Hz ticks. Only the first second skips alternate steps.
    public bool SkipStep() => m_slowTicks < 60 && ++m_slowTicks % 2 != 0;

    public void Update(Factory game)
    {
        Age++;
        if (m_kind == DeathKind.Disintegration && Age >= 39) return;
        // Freshly split pieces start at the impact frame and move on the next tick.
        int count = m_parts.Count;
        for (int i = 0; i < count; i++)
        {
            var piece = m_parts[i];
            float speed = piece.Move(game.Devices, Age);
            if (speed > 1.5f)
            {
                float gain = piece.Fragment ? 0.044f : 0.085f;
                game.Play("armour" + m_clatter++ % 3, Math.Min(0.67f, speed * gain) * 0.43f, piece.X);
                if (!piece.Fragment && m_kind != DeathKind.Disintegration)
                {
                    if (speed > 4) game.Sparks.Add(new SparkBurst(piece.X, piece.Y - 2, game.Tick, -Vector2.UnitY, organic: true));
                    if (speed > 3.5f) piece.Split(m_parts, i, speed, Age);
                }
            }
            if (m_kind == DeathKind.Fire && Age < 51 && Age % 4 == 0)
                game.Smoke.Add(SmokePuff.Emit(piece.X, piece.Y - 12, game.Tick, 2));
        }
        if (m_kind != DeathKind.Disintegration && Body.Resting && m_pool == null && Map.Solid(Body.X, Body.Y))
        {
            m_pool = new BloodPool(Body.X, Body.Y);
            m_poolTick = Age;
        }
        if ((m_kind is DeathKind.Electrical or DeathKind.Disintegration) && Age < 35 && Age % 3 == 0)
        {
            var part = m_parts[Age / 3 % m_parts.Count];
            game.Sparks.Add(new SparkBurst(part.X, part.Y - 8, game.Tick, electrical: true));
        }
        if (Age < 94 && Age % 3 == 0)
            game.Smoke.Add(SmokePuff.Emit(Body.X, Body.Y - 14, game.Tick, 2));
    }

    public void AddFigures(LevelLighting lighting)
    {
        foreach (var part in m_parts) part.AddFigure(lighting, m_kind, Age);
    }

    public void AddLights(Action<LightSource> add)
    {
        var colour = m_kind switch
        {
            DeathKind.Electrical => new Vector3(0.38f, 1.28f, 2.5f),
            DeathKind.Disintegration => new Vector3(0.35f, 1.84f, 1.34f),
            _ => new Vector3(2.62f, 1.12f, 0.28f)
        };
        if (Age < 12)
            add(new LightSource(m_x, m_y, 172, 154, colour * (1 - Age / 12f)));
        if (m_kind == DeathKind.Fire && Age < 68)
            foreach (var part in m_parts)
            {
                float glow = (0.52f - Age / 132f) * (part.Fragment ? 0.4f : 1);
                add(new LightSource(part.X, part.Y - 10, 98, 84, colour * glow));
            }
    }

    public void DrawPool(PixelSurface frame, Factory game, LevelLighting lighting) =>
        m_pool?.Draw(frame, game, lighting, Age - m_poolTick);
}
