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
    private BloodPool m_pool;

    public AntRemains(Ant ant, int tick, bool flip, bool charred)
    {
        m_ant = ant;
        m_flip = flip;
        m_charred = charred;
        m_y = ant.Y;
        m_landedTick = ant.Grounded ? tick : -1;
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
            m_pool ??= new BloodPool(m_ant.X, m_y);
        if (m_charred) Smoulder(game, game.Tick - m_landedTick);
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

        if (m_ant.X - cameraX < -64 || m_ant.X - cameraX > Factory.Width + 64 ||
            m_y - cameraY is < -16 or > Factory.Height + 64) return;
        int index = Math.Clamp(age / 4, 0, Collapse.Length - 1);
        var sprite = m_charred ? Charred[index] : Collapse[index];
        if (!m_charred && m_ant.Blue) sprite = sprite.Alternate;
        int inset = age < 0 ? 0 : Factory.BootInset;
        int alpha = Math.Min(255, (HoldTicks + FadeTicks - age) * 255 / FadeTicks);
        var figure = lighting.AddFigure(m_ant.X, m_y, sprite.Height / 2, age >= 0 && m_fallTicks == 0, inset, alpha);
        sprite.DrawFigure(figure, ActorLighting.Centre, ActorLighting.Feet - sprite.Height, m_flip);
    }
}
