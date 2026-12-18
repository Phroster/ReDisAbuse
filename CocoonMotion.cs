using DTC.Core.Gaming;
using static Disabuse.ActorLighting;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// A short damped pendulum fixed to the ceiling. Only the lit silhouette
/// moves, so the map sensor and the ant's release position stay put.
/// </summary>
internal sealed class CocoonMotion
{
    // The 64-pixel sprite has four rows buried in the ceiling and 20 blank rows at its foot.
    private const int NeckHeight = 60, BodyHeight = 40;
    private readonly int m_x, m_y;
    private readonly float m_phase, m_rate;
    private float m_angle, m_velocity;

    public CocoonMotion(MapObject spawn)
    {
        m_x = spawn.X;
        m_y = spawn.Y - BodyHeight;
        // Two ants can share one shell. They must draw in the same place.
        int seed = m_x + m_y * 8192;
        m_phase = (float)ParticleNoise.RandomUnit(seed) * MathF.Tau;
        m_rate = 0.86f + 0.28f * (float)ParticleNoise.RandomUnit(seed + 1);
    }

    public void Update(Factory game, double speed)
    {
        double dx = (game.X - m_x) / 52, dy = (game.Y - 30 - m_y) / 245;
        if (game.Walking && !game.InTransit && dy is > 0 and < 1 && Math.Abs(dx) < 1 &&
            game.ClearPath((int)game.X, (int)game.Y - 30, m_x, m_y))
        {
            double wake = (1 - dx * dx) * (1 - dy * dy);
            m_velocity += 0.0023f * (float)(speed / Factory.RunSpeed * wake * wake);
        }
        if (Math.Abs(m_velocity) < 0.0001f && Math.Abs(m_angle) < 0.001f)
        {
            m_angle = m_velocity = 0;
            return;
        }
        m_velocity = (m_velocity - m_angle * 0.011f * m_rate) * 0.953f;
        m_angle = Math.Clamp(m_angle + m_velocity, -0.32f, 0.32f);
    }

    public void Blast(Factory game, int x, int y, float strength)
    {
        int dx = m_x - x, dy = m_y - y;
        float falloff = 1 - (dx * dx + dy * dy) / (240f * 240);
        if (falloff <= 0 || !game.ClearPath(x, y, m_x, m_y)) return;
        float impulse = 0.05f * strength * falloff * (dx < 0 ? -1 : 1);
        m_velocity = Math.Clamp(m_velocity + impulse, -0.05f, 0.05f);
    }

    public void Draw(PixelSurface figure, Sprite sprite, int tick, float opening)
    {
        float angle = m_angle * (1 - opening);
        float sin = MathF.Sin(angle), cos = MathF.Cos(angle);
        float phase = m_phase + tick * 0.0225f * m_rate;
        float stir = MathF.Sin(phase * 1.7f + m_phase);
        float pulse = 0.5f + 0.5f * MathF.Sin(phase * 2.3f + stir);
        float cx = 15 + 4 * MathF.Sin(phase + 0.6f * stir);
        float cy = 26 + 5 * MathF.Cos(phase * 1.3f);

        // Inverse rotation about the neck, sampling the original pixels.
        // Unfolding frames straighten before the ant detaches.
        const int neck = Feet - NeckHeight;
        int margin = (int)MathF.Ceiling(NeckHeight * MathF.Abs(sin)) + 1;
        for (int j = neck - 8; j < Feet + 6; j++)
        for (int i = Centre - sprite.Anchor - margin; i < Centre - sprite.Anchor + sprite.Width + margin; i++)
        {
            int x = i - Centre, y = j - neck;
            int u = sprite.Anchor + (int)MathF.Round(x * cos - y * sin);
            int v = sprite.Height - NeckHeight + (int)MathF.Round(y * cos + x * sin);
            if ((uint)u >= sprite.Width || (uint)v >= sprite.Height || !sprite.Opaque(u, v) ||
                Map.Solid(m_x + x, m_y + BodyHeight + j - Feet)) continue;
            int pixel = sprite.Pixel(u, v);
            if (opening == 0)
            {
                // Two overlapping shadows flex under the shell. Keep the
                // attachment, outer rim and the painted highlights visible.
                float a = u - cx, b = v - cy;
                float body = 1 - a * a / 84 - b * b / (80 + pulse * 70);
                float limb = 1 - (a - stir * 5) * (a - stir * 5) / 19 - (b + 8) * (b + 8) / 65;
                float shade = Math.Max(body, limb * 0.82f);
                if (shade > 0)
                    pixel = PixelSurface.Blend(pixel, 0x090312, (int)(shade * (48 + 120 * pulse)));
            }
            figure.Pixels[j * figure.Width + i] = pixel;
        }
    }
}
