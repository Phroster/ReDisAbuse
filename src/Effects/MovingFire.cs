using System.Numerics;
using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// A small fire field in local coordinates. Only the hot part follows the
/// moving source. Separate smoke puffs stay where they were emitted.
/// </summary>
internal sealed class MovingFire(int seed)
{
    private const int Centre = 16, Base = 24;
    private readonly FireField m_field = new(2 * Centre + 1, Base + 15, seed);

    public void Travel(Vector2 velocity)
    {
        var direction = Vector2.Normalize(velocity);
        m_field.Step(-direction.X);
        m_field.Ignite(Centre - 6 * direction.X, Base - 6 * direction.Y, 3.4f, 0.4f);
        m_field.Ignite(Centre, Base, 5.1f, 0.95f);
    }

    public void Flicker(int tick)
    {
        m_field.Step();
        // Stagger three smaller tongues of fire over the ant's back.
        for (int i = -1; i <= 1; i++)
        {
            float phase = tick * 0.37f + i * 2.1f;
            float x = Centre + i * 6 + MathF.Sin(phase) * 2;
            float y = Base - 3 + MathF.Cos(phase * 0.61f) * 5;
            m_field.Ignite(x, y, 3.2f, 0.35f + MathF.Sin(phase * 0.73f) * 0.17f);
        }
    }

    public void Draw(PixelSurface frame, int x, int y, float intensity, bool travelling)
    {
        if (x < -32 || x >= frame.Width + 32 || y < -28 || y >= frame.Height + 48) return;
        frame.Glow(x, y, 30, 24, 0xff7813, (byte)(75 * intensity));
        for (int j = 1; j < m_field.Height - 1; j++)
        for (int i = 1; i < m_field.Width - 1; i++)
        {
            var (heat, smoke) = m_field[i, j];
            if (heat < 0.12f) continue;
            int dx = i - Centre, dy = j - Base;
            // A tight white core in flight. Let the flames climb up over a burning ant.
            float distance = travelling ? (dx * dx + dy * dy) / 96f
                : dx * dx / 225f + dy * dy / (dy < 0 ? 529f : 144f);
            float fade = Math.Clamp((1 - distance) * 1.6f, 0, 1);
            int alpha = (int)(intensity * fade * Math.Min(255, (heat - 0.12f) * 430));
            if (alpha < 2) continue;
            int colour = FloorFire.Colour(Math.Max(0.13f, heat * 0.66f), smoke);
            if (travelling && distance < 0.12f)
                colour = PixelSurface.Blend(colour, 0xfff9ce, (int)(238 * (1 - distance / 0.12f)));
            for (int py = y + 2 * dy; py < y + 2 * dy + 2; py++)
            for (int px = x + 2 * dx; px < x + 2 * dx + 2; px++)
            {
                if ((uint)px >= frame.Width || (uint)py >= frame.Height) continue;
                ref int pixel = ref frame.Pixels[py * frame.Width + px];
                pixel = PixelSurface.Blend(pixel, colour, alpha);
            }
        }
    }
}
