using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// Boots leave progressively fainter streaks. Water evaporates, blood stays.
/// </summary>
internal sealed class BootTracks
{
    private const int Steps = 5, DryTicks = 10 * 60;
    private readonly Dictionary<(int X, int Y), int> m_blood = [];
    private readonly Queue<(int X, int Y, int Alpha, int Tick, bool Glint)> m_water = [];
    private int m_remaining, m_wetUntil;

    public void Update(int tick)
    {
        while (m_water.TryPeek(out var mark) && tick - mark.Tick >= DryTicks) m_water.Dequeue();
        if (m_wetUntil > 0 && tick >= m_wetUntil)
            m_remaining = m_wetUntil = 0;
    }

    public void Step(Factory game, int centre, int feet, int direction)
    {
        int floor = Surface(centre, feet);
        if (floor < 0) return;
        foreach (var ant in game.Ants)
        {
            if (ant.Remains?.TouchesBlood(centre, floor + Factory.BootInset, game.Tick) != true) continue;
            m_remaining = Steps;
            m_wetUntil = 0;
            return;
        }
        if (InWater(centre, floor))
        {
            m_remaining = Steps;
            m_wetUntil = game.Tick + DryTicks;
            return;
        }
        if (m_remaining == 0) return;

        int strength = 50 * m_remaining--;
        int seed = centre * 397 + floor + game.Tick;
        int depth = Factory.BootInset - (game.RunFrame == 5 ? 2 : 0);
        for (int u = -9; u < 9; u++)
        {
            int x = centre + u * direction;
            int y = Surface(x, floor);
            if (y < 0 || InWater(x, y)) continue;

            // Break up the ends and leave a denser streak under the boot.
            double grain = ParticleNoise.RandomUnit(seed + (u + 9) / 2);
            double edge = Math.Min(1, (9.5 - Math.Abs(u + 0.5)) / 3);
            int alpha = (int)(strength * edge * (0.55 + 0.45 * grain));
            if (u is -3 or -2) alpha /= 3;
            int top = y + depth;
            Mark(x, top, alpha, game.Tick, grain > 0.8 || u is 3 or 4);
            if (grain > 0.25) Mark(x, top + 1, alpha * 4 / 5, game.Tick, false);
        }
    }

    private static bool InWater(int x, int y)
    {
        foreach (var patch in WetFloor.Patches)
            if (patch.Contains(x, y)) return true;
        return false;
    }

    // Follow slopes without wrapping the smear over a ledge or onto a wall.
    private static int Surface(int x, int feet)
    {
        if (Map.Solid(x, feet - 12)) return -1;
        for (int y = feet - 11; y <= feet + 12; y++)
            if (Map.Solid(x, y)) return y;
        return -1;
    }

    private void Mark(int x, int y, int alpha, int tick, bool glint)
    {
        if (m_wetUntil > 0) m_water.Enqueue((x, y, alpha, tick, glint));
        else if (alpha > m_blood.GetValueOrDefault((x, y))) m_blood[(x, y)] = alpha;
    }

    public void Draw(PixelSurface frame, LevelLighting lighting, int cameraX, int cameraY, int tick)
    {
        foreach (var mark in m_water)
        {
            int col = mark.X - cameraX, row = mark.Y - cameraY;
            if ((uint)col >= frame.Width || (uint)row >= frame.Height) continue;
            int alpha = mark.Alpha * (DryTicks - (tick - mark.Tick)) / DryTicks;
            int colour = 0x020911;
            if (mark.Glint)
            {
                var light = lighting.FloorLight(mark.X, mark.Y - Factory.BootInset);
                colour = LevelLighting.Tint(0x718698, new Vector3(0.35f) + light, 0);
            }
            ref int pixel = ref frame.Pixels[row * frame.Width + col];
            pixel = PixelSurface.Blend(pixel, colour, alpha);
        }
        foreach (var ((x, y), alpha) in m_blood)
        {
            int col = x - cameraX, row = y - cameraY;
            if ((uint)col >= frame.Width || (uint)row >= frame.Height) continue;
            var light = lighting.FloorLight(x, y - Factory.BootInset);
            int colour = LevelLighting.Tint(0x77101a, new Vector3(0.72f) + light * 0.54f, 0);
            ref int pixel = ref frame.Pixels[row * frame.Width + col];
            pixel = PixelSurface.Blend(pixel, colour, alpha);
        }
    }
}
