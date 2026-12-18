using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.Factory;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// A shallow film of water on a metal floor panel. The outline and surface
/// texture stay fixed in world space while the reflected lamps move.
/// </summary>
internal sealed class WetPatch
{
    private const int Depth = 12;
    private readonly int m_left, m_floor, m_width;
    private readonly int m_ceiling, m_dripPeriod, m_fallTicks;
    private readonly byte[] m_wet, m_gloss;

    public WetPatch(int centre, int tileRow, int radius)
    {
        m_left = centre - radius;
        m_floor = Map.FloorBelow(centre, tileRow * LevelMap.TileHeight);
        m_width = radius * 2;
        m_ceiling = m_floor - 1;
        while (m_ceiling > 0 && !Map.Solid(centre, m_ceiling - 1)) m_ceiling--;
        m_dripPeriod = 98 + (int)(ParticleNoise.RandomUnit(centre) * 75);
        m_fallTicks = (int)Math.Ceiling(Math.Sqrt((m_floor + BootInset - m_ceiling) / 0.16));
        m_wet = new byte[m_width * Depth];
        m_gloss = new byte[m_wet.Length];
        for (int u = 0; u < m_width; u++)
        {
            int x = m_left + u;
            float offset = (u - radius) / (float)radius;
            float mid = 5.5f + MathF.Sin(x * 0.11f) + 0.7f * MathF.Sin(x * 0.27f);
            float extent = 5 * (1 - offset * offset) + MathF.Cos(x * 0.18f) + 0.6f * MathF.Sin(x * 0.49f);
            for (int v = 0; v < Depth; v++)
            {
                int i = v * m_width + u;
                float grain = (float)ParticleNoise.RandomUnit(x / 2 + 7919 * v);
                float edge = extent - Math.Abs(v - mid) + 1.6f * (grain - 0.5f);
                edge = Math.Min(edge, Math.Min(u, m_width - 1 - u) * 0.45f - 0.7f);
                m_wet[i] = (byte)(255 * Math.Clamp(edge + 0.5f, 0, 1));
                m_gloss[i] = (byte)(45 + 153 * grain + (edge < 1 ? 50 : 0));
            }
        }
    }

    public bool Contains(int x, int floor) => floor == m_floor && (uint)(x - m_left) < m_width &&
        m_wet[Factory.BootInset * m_width + x - m_left] > 0;

    // Read the freshly lit figure through its silhouette. Only the bottom of the
    // reflection fits between the boots and the front lip of the floor panel.
    public void Reflect(PixelSurface frame, PixelSurface figure, int x, int y, int inset, int cameraX, int cameraY, float strength)
    {
        // Compress two sprite rows into one row of water. As the figure
        // rises, the reflected boots move towards the near edge of the patch.
        const int compression = 2;
        int lift = m_floor - y;
        if (lift < 0 || lift >= (Depth - inset) * compression || x + ActorLighting.Centre <= m_left ||
            x - ActorLighting.Centre >= m_left + m_width) return;

        int left = m_left - cameraX, top = m_floor - cameraY;
        int feet = y + inset - cameraY;
        int start = Math.Max(0, -left), end = Math.Min(m_width, Width - left);
        for (int v = inset; v < Depth; v++)
        {
            int row = top + v;
            int height = (v - inset) * compression - lift;
            int source = feet - 1 - height;
            if (height < 0 || (uint)row >= Height || (uint)source >= Height) continue;
            int shift = v - inset < 2 ? 0 : (int)(ParticleNoise.RandomUnit(m_left + v) * 3) - 1;
            float fade = 1 - 0.45f * (v - inset) / (Depth - inset);
            for (int u = start; u < end; u++)
            {
                int i = v * m_width + u;
                if (m_wet[i] == 0) continue;
                int column = left + u + shift;
                int sx = m_left + u + shift - x + ActorLighting.Centre;
                if ((uint)column >= Width || (uint)sx >= figure.Width ||
                    figure.Pixels[(ActorLighting.Feet - 1 - height) * figure.Width + sx] == 0) continue;
                int alpha = (int)(m_wet[i] * (0.48f + m_gloss[i] * 0.0007f) * fade * strength);
                int index = row * Width + left + u;
                frame.Pixels[index] = PixelSurface.Blend(frame.Pixels[index], frame.Pixels[source * Width + column], alpha);
            }
        }
    }

    public void Draw(PixelSurface frame, Factory game, LevelLighting lighting)
    {
        int left = m_left - (int)game.Camera, top = m_floor - (int)game.CameraY;
        if (left >= Width || left + m_width <= 0 || top + Depth <= 0) return;
        int age = (game.Tick + m_left) % m_dripPeriod - m_fallTicks - 18;
        int x = m_left + m_width / 2;
        bool drip = m_floor - m_ceiling is > 32 and < 360 && !game.Devices.Terrain.Contains(x, m_floor - 1);
        if (drip && age < 0 && m_ceiling - (int)game.CameraY < Height)
        {
            // The bead hangs under the ceiling before gravity stretches it out.
            int fall = Math.Max(0, age + m_fallTicks);
            int y = m_ceiling + (int)(0.16 * fall * fall);
            if (!game.Devices.StopsShot(x, y))
            {
                int u = x - (int)game.Camera, v = y - (int)game.CameraY;
                int tail = Math.Min(6, fall / 5);
                int opacity = Math.Min(190, (age + m_fallTicks + 18) * 11);
                for (int i = -tail; i <= 1; i++)
                for (int j = 0; j < 2; j++)
                {
                    if ((uint)(u + j) >= Width || (uint)(v + i) >= Height) continue;
                    ref int p = ref frame.Pixels[(v + i) * Width + u + j];
                    p = PixelSurface.Blend(p, 0x78878b, (i < 0 ? opacity / 3 : opacity) >> j);
                }
            }
        }
        if (top >= Height) return;

        // Project each nearby lamp onto one strip, then break it up across the tread.
        Span<Vector3> reflection = stackalloc Vector3[m_width];
        lighting.FloorReflections(reflection, game, m_left, m_floor);

        for (int v = Math.Max(0, -top); v < Math.Min(Depth, Height - top); v++)
        {
            int shift = (int)(ParticleNoise.RandomUnit(m_left + v) * 9) - 4;
            for (int u = Math.Max(0, -left); u < Math.Min(m_width, Width - left); u++)
            {
                int i = v * m_width + u;
                if (m_wet[i] == 0) continue;
                int index = (top + v) * Width + left + u;
                int p = frame.Pixels[index];
                var glint = reflection[Math.Clamp(u + shift, 0, m_width - 1)] * m_gloss[i];
                int wet = PixelSurface.Blend(p, 0, 115);
                int rgb = Math.Min(255, (wet >> 16 & 255) + (int)glint.X) << 16 |
                          Math.Min(255, (wet >> 8 & 255) + (int)glint.Y) << 8 |
                          Math.Min(255, (wet & 255) + (int)glint.Z);
                frame.Pixels[index] = PixelSurface.Blend(p, rgb, m_wet[i]);
            }
        }
        if (drip && age is >= 0 and < 26) Ripple(frame, left, top, age);
    }

    private void Ripple(PixelSurface frame, int left, int top, int age)
    {
        // Refract the lit tread and lamp reflections. Sample a snapshot so the
        // two sides of the wave never pull in pixels already displaced this frame.
        int start = Math.Max(0, -left), end = Math.Min(m_width, Width - left);
        int first = Math.Max(0, -top), last = Math.Min(Depth, Height - top);
        Span<int> water = stackalloc int[m_width * Depth];
        for (int v = first; v < last; v++)
            frame.Pixels.AsSpan((top + v) * Width + left + start, end - start).CopyTo(water[(v * m_width + start)..]);

        for (int v = first; v < last; v++)
        for (int u = start; u < end; u++)
        {
            int dx = u - m_width / 2, dy = (v - BootInset) * 5;
            float distance = MathF.Sqrt(dx * dx + dy * dy);
            float phase = (distance - age * 0.88f) / 4;
            if (Math.Abs(phase) >= 1) continue;

            // The front and back of the crest bend the reflection in opposite directions.
            int direction = Math.Sign(phase);
            int sx = Math.Clamp(u + 3 * Math.Sign(dx) * direction, start, end - 1);
            int sy = Math.Clamp(v + Math.Sign(dy) * direction, first, last - 1);
            int i = v * m_width + u, sample = sy * m_width + sx;
            float strength = MathF.Abs(MathF.Sin(phase * MathF.PI)) * (1 - age / 26f);
            int alpha = (int)(Math.Min(m_wet[i], m_wet[sample]) * strength);
            frame.Pixels[(top + v) * Width + left + u] = PixelSurface.Blend(water[i], water[sample], alpha);
        }
    }
}
