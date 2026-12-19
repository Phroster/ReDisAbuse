using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class AntRemains
{
    private static readonly Sprite[] Collapse = Sequence("adib", 1, 16);
    private static readonly Sprite[] Charred = Collapse.Select(sprite => sprite.Recolour(Charcoal)).ToArray();
    private const int HoldTicks = 30 * 60, FadeTicks = 3 * 60;
    private const int SmoulderTicks = 3 * 60;
    private const float Gravity = 0.32f;
    private readonly Ant m_ant;
    private int m_y, m_landedTick, m_fallTicks;
    private int m_nextWisp = 18;
    private float m_fraction;
    private readonly bool m_flip, m_charred;
    // The fifth collapse frame is the first fully sprawled pose.
    private const int SplitFrame = 4, FrameTicks = 4, CoreHalfWidth = 26;
    private readonly int m_impactOffset;
    private readonly int m_burstTick = -1;
    private DeathPart[] m_parts;
    private BloodPool m_pool;

    public AntRemains(Ant ant, Factory game, bool flip, bool charred, int impactOffset)
    {
        m_ant = ant;
        m_impactOffset = impactOffset;
        m_flip = flip;
        m_charred = charred;
        m_y = ant.Y;
        m_landedTick = ant.Grounded ? game.Tick : -1;
        if (!game.RollAntBurst()) return;

        m_burstTick = game.Tick;
        int x = ant.X, y = ant.CentreY;
        GutStrand.Burst(game.Strands, game, x, y);
        game.PlayBurst(ant);
        for (int side = -1; side <= 1; side += 2)
        {
            game.WallBlood.Spray(x + side * 8, y, game.Tick, side, true);
            game.Sparks.Add(new SparkBurst(x, y, game.Tick, new Vector2(side, -0.5f), organic: true));
        }

        var pieces = SpriteFragment.Split(Frame(1), null);
        m_parts = new DeathPart[pieces.Count];
        int seed = x * 397 + game.Tick;
        float Noise() => (float)ParticleNoise.RandomUnit(seed++);
        for (int i = 0; i < pieces.Count; i++)
        {
            var piece = pieces[i];
            int dx = flip ? -piece.OffsetX : piece.OffsetX;
            float vx = Math.Clamp((dx - impactOffset) * 0.15f, -5, 5) + Noise() * 4 - 2;
            var position = new Vector2(x + dx, ant.Y + piece.OffsetY);
            var velocity = new Vector2(vx, -2 - Noise() * 6);
            int spin = (vx < 0 ? -1 : 1) * (2 + (int)(Noise() * 3));
            m_parts[i] = new DeathPart(piece, position, velocity, 1, spin);
        }
    }

    // Use the same ash tones for both variants. Keep highlights on the shell
    // so it still has some relief in the darker corridors.
    private static int Charcoal(int pixel)
    {
        int r = pixel >> 16 & 255, g = pixel >> 8 & 255, b = pixel & 255;
        int shade = (2 * r + 2 * g + b) / 5;
        return PixelSurface.Blend(0x070608, 0x60554c, Math.Min(255, shade * shade / 32));
    }

    public void Update(Factory game)
    {
        int age = game.Tick - m_landedTick;
        if (m_landedTick >= 0 && age >= HoldTicks + FadeTicks) return;
        if (m_parts != null)
            foreach (var part in m_parts) part.Move(game.Devices, m_burstTick < 0 ? age : game.Tick - m_burstTick + 1);

        // The plate can give way even after the ant has finished collapsing.
        m_fraction += Gravity * (m_fallTicks++ + 0.5f);
        while (!Map.Solid(m_ant.X, m_y) && !game.Devices.Terrain.Contains(m_ant.X, m_y))
        {
            if (m_fraction < 1) return;
            m_y++;
            m_fraction--;
        }
        if (m_landedTick < 0) m_landedTick = game.Tick;
        m_fraction = m_fallTicks = 0;
        // Boot contacts need the same pool even when no frame is rendered.
        if (!m_ant.Recoiling && Map.Solid(m_ant.X, m_y))
            m_pool ??= new BloodPool(m_ant.X, m_y, m_burstTick >= 0);
        age = game.Tick - m_landedTick;
        if (m_parts == null && age >= SplitFrame * FrameTicks) Scatter(age);
        if (m_charred) Smoulder(game, age);
    }

    private Sprite Frame(int index) =>
        m_charred ? Charred[index] : m_ant.Blue ? Collapse[index].Alternate : Collapse[index];

    private void Scatter(int age)
    {
        var sprite = Frame(SplitFrame);
        DeathPart Launch(int start, int end)
        {
            var fragment = SpriteFragment.CutEdge(sprite, m_flip, start, end);
            int dx = fragment.OffsetX + sprite.Width / 2 - sprite.Anchor;
            if (m_flip) dx = -dx;
            int seed = m_ant.X * 397 + m_landedTick + dx;
            float Noise(int i) => (float)ParticleNoise.RandomUnit(seed + i);
            // Keep the hit relative to the ant through knockback and falls.
            float away = Math.Clamp((dx - m_impactOffset) / 40f, -1.6f, 1.6f);
            var velocity = new Vector2(away * (1.6f + Noise(0)), -2.6f - 1.5f * Noise(1));
            var position = new Vector2(m_ant.X + dx, m_y + fragment.OffsetY);
            int spin = (away == 0 ? Math.Sign(dx) : Math.Sign(away)) * (3 + (int)(4 * Noise(2)));
            return new DeathPart(fragment, position, velocity, age, spin);
        }

        m_parts = [Launch(0, sprite.Anchor - CoreHalfWidth),
            Launch(sprite.Anchor + CoreHalfWidth, sprite.Width)];
    }

    private void Smoulder(Factory game, int age)
    {
        if (age < m_nextWisp || age >= SmoulderTicks) return;

        // Let the shell settle, then thin out the plume as it cools.
        int seed = m_ant.X * 397 + game.Tick;
        double Noise() => ParticleNoise.RandomUnit(seed++);
        double heat = 1 - age / (double)SmoulderTicks;
        m_nextWisp = age + 6 + (int)(Noise() * 6);
        game.Smoke.Add(new SmokePuff(m_ant.X + 16 * Noise() - 8, m_y + Factory.BootInset - 15,
            game.Tick, 92 + (int)(Noise() * 30), Noise() * 14 - 7,
            0.54 + Noise() * 0.22, 0.59 * Math.Sqrt(heat), 0.18 + Noise() * 0.28));
    }

    public bool TouchesBlood(int x, int y, int tick) =>
        m_pool?.TouchesBoot(x, y, tick - m_landedTick) == true;

    public void DrawPool(PixelSurface frame, Factory game, LevelLighting lighting) =>
        m_pool?.Draw(frame, game, lighting, game.Tick - m_landedTick);

    public void AddBody(LevelLighting lighting, int cameraX, int cameraY, int tick)
    {
        int age = m_landedTick < 0 ? -1 : tick - m_landedTick;
        if (age >= HoldTicks + FadeTicks) return;

        int alpha = m_burstTick < 0 ? Math.Min(255, (HoldTicks + FadeTicks - age) * 255 / FadeTicks)
            : Math.Clamp((600 - (tick - m_burstTick)) * 3, 0, 255);
        if (m_parts != null)
            foreach (var part in m_parts)
                if (part.X - cameraX >= -32 && part.X - cameraX <= Factory.Width + 32 &&
                    part.Y - cameraY is >= -32 and <= Factory.Height + 32)
                    part.AddFigure(lighting, DeathKind.Normal, age, alpha);

        if (m_burstTick >= 0) return;
        if (m_ant.X - cameraX < -64 || m_ant.X - cameraX > Factory.Width + 64 ||
            m_y - cameraY is < -16 or > Factory.Height + 64) return;
        int index = Math.Clamp(age / FrameTicks, 0, Collapse.Length - 1);
        var sprite = Frame(index);
        int inset = age < 0 ? 0 : Factory.BootInset;
        var figure = lighting.AddFigure(m_ant.X, m_y, sprite.Height / 2, age >= 0 && m_fallTicks == 0, inset, alpha,
            m_parts == null ? 48 : CoreHalfWidth + 3);
        int top = ActorLighting.Feet - sprite.Height;
        if (m_parts == null)
            sprite.DrawFigure(figure, ActorLighting.Centre, top, m_flip);
        else
            sprite.Draw(figure, ActorLighting.Centre - CoreHalfWidth, top, m_flip,
                sprite.Anchor - CoreHalfWidth, CoreHalfWidth * 2);
    }
}
