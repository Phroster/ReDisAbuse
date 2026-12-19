using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// Each two-pixel cell fills once. Its arrival time and colour stay fixed in world space.
/// </summary>
internal sealed class BloodPool
{
    private const int DryTicks = 15 * 60;
    private readonly int m_radius;
    private readonly int m_x, m_floor, m_lastArrival;
    private readonly List<(int X, int Y, int Arrival, int Colour, float Gloss)> m_cells = [];

    public BloodPool(int x, int floor, bool burst = false)
    {
        m_radius = burst ? 94 : 68;
        m_x = x;
        m_floor = floor;
        int seed = x * 397 + floor;
        float Noise(int offset) => (float)ParticleNoise.RandomUnit(seed + offset);
        float phase = Noise(0) * MathF.Tau;

        // Follow the tread both ways, stopping at a wall or a drop.
        for (int side = -1; side <= 1; side += 2)
        {
            int y = floor;
            for (int u = side < 0 ? -2 : 0; Math.Abs(u) < m_radius; u += 2 * side)
            {
                int next = Map.FloorBelow(x + u, y - 2);
                if (next > y + 2 || Map.Solid(x + u, next - 1)) break;
                y = next;
                int column = u + m_radius;
                float centre = 6.5f + 1.8f * MathF.Sin(phase + u * 0.11f) + 1.5f * (Noise(column / 8 + 400) - 0.5f);
                float width = 5.1f + MathF.Sin(phase + u * 0.22f) + Noise(column / 6) * 1.5f;
                for (int v = 0; v < 14; v += 2)
                {
                    int index = column * 17 + v;
                    float dx = u / (burst ? 84f : 60f), dy = (v + 1 - centre) / width;
                    float edge = dx * dx + dy * dy + 0.23f * (Noise(index) - 0.5f);
                    if (edge > 1 && Noise(index + 1) > 0.08f) continue;
                    // Small outlying drops land early. The main pool seeps out more slowly.
                    int arrival = edge > 1
                        ? 15 + (int)(Noise(index + 2) * 24)
                        : 18 + (int)(Math.Max(0, edge) * (burst ? 160 : 260) + 14 * Noise(index + 2));
                    m_lastArrival = Math.Max(m_lastArrival, arrival);
                    float shade = Noise(column / 4 + 71 * v) * 0.5f + 0.35f * Math.Abs(dy);
                    int colour = PixelSurface.Blend(0x25050c, 0x8c101c, Math.Min(255, (int)(shade * 255)));
                    float grain = Noise(index + 3);
                    m_cells.Add((x + u, y + v, arrival, colour, 8 + 82 * grain * grain));
                }
            }
        }
    }

    public bool TouchesBoot(int x, int y, int age)
    {
        if (Math.Abs(m_x - x) > m_radius + 8 || Math.Abs(m_floor - y) > m_radius || age >= m_lastArrival + DryTicks)
            return false;

        foreach (var cell in m_cells)
            if (Math.Abs(cell.X - x) <= 8 && Math.Abs(cell.Y - y) <= 2 &&
                age > cell.Arrival && age < cell.Arrival + DryTicks)
                return true;
        return false;
    }

    public void Draw(PixelSurface frame, Factory game, LevelLighting lighting, int age)
    {
        int cameraX = (int)game.Camera, cameraY = (int)game.CameraY;
        if (age < 0 || m_x - cameraX < -m_radius || m_x - cameraX > frame.Width + m_radius ||
            m_floor - cameraY < -m_radius || m_floor - cameraY > frame.Height + m_radius) return;
        Span<Vector3> reflection = stackalloc Vector3[m_radius * 2];
        bool wet = age < m_lastArrival + DryTicks;
        if (wet) lighting.FloorReflections(reflection, game, m_x - m_radius, m_floor);
        foreach (var cell in m_cells)
        {
            if (cell.Arrival >= age) continue;
            int x = cell.X - cameraX, y = cell.Y - cameraY;
            int elapsed = age - cell.Arrival;
            int alpha = Math.Min(13, elapsed) * 17;
            var light = lighting.FloorLight(cell.X, cell.Y - Factory.BootInset);
            int colour = LevelLighting.Tint(cell.Colour, new Vector3(0.63f) + light * 0.54f, 0);
            if (wet && elapsed < DryTicks)
            {
                float gloss = cell.Gloss * (1 - elapsed / (float)DryTicks);
                var glint = reflection[cell.X - m_x + m_radius] * gloss;
                colour = Math.Min(255, (colour >> 16 & 255) + (int)glint.X) << 16 |
                         Math.Min(255, (colour >> 8 & 255) + (int)glint.Y) << 8 |
                         Math.Min(255, (colour & 255) + (int)glint.Z);
            }
            for (int row = Math.Max(0, y); row < Math.Min(frame.Height, y + 2); row++)
            for (int col = Math.Max(0, x); col < Math.Min(frame.Width, x + 2); col++)
            {
                int i = row * frame.Width + col;
                frame.Pixels[i] = PixelSurface.Blend(frame.Pixels[i], colour, alpha);
            }
        }
    }
}
