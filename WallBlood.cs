using DTC.Core.Gaming;
using static Disabuse.FactoryArt;
using static Disabuse.LevelMap;

namespace Disabuse;

/// <summary>
/// Droplets stick to the back wall, run down it and darken. Draw before the
/// fixtures and lighting so doors can cover them and passing bolts light them.
/// </summary>
internal sealed class WallBlood
{
    private readonly List<(int X, int Y, int Start, int Radius, int Run, int Colour)> m_drops = [];

    public void Spray(int x, int y, int tick, float direction, bool fatal)
    {
        int seed = tick * 397 ^ x * 7919 ^ y;
        double Noise() => ParticleNoise.RandomUnit(seed++);
        int count = fatal ? 26 : 13;
        for (int i = 0; i < count; i++)
        {
            double scatter = Noise();
            int dx = (int)(direction * 21 + (Noise() - 0.5) * (24 + 68 * scatter));
            int dy = (int)((Noise() - 0.73) * (22 + 50 * scatter));
            if (Map.Solid(x + dx, y + dy)) continue;
            int radius = scatter > 0.5 ? 1 : 2 + (int)(Noise() * 2);
            int run = radius < 3 || Noise() < 0.48 ? 0 : 5 + (int)(Noise() * 21);
            int colour = PixelSurface.Blend(0x63070d, 0xc4130b, (int)(Noise() * 255));
            m_drops.Add((x + dx, y + dy, tick + 1 + (Math.Abs(dx) + Math.Abs(dy)) / 9, radius, run, colour));
        }
    }

    private static bool Wall(Dictionary<int, Sprite> tiles, int x, int y)
    {
        if (Map.Solid(x, y)) return false;
        int id = Map.Foreground[y / TileHeight][x / TileWidth];
        return tiles[id].Opaque(x % TileWidth, y % TileHeight);
    }

    public void Draw(PixelSurface frame, Dictionary<int, Sprite> tiles, int cx, int cy, int tick)
    {
        foreach (var d in m_drops)
        {
            int age = tick - d.Start, x = d.X - cx, y = d.Y - cy, r = d.Radius;
            if (age < 0 || x < -r || x >= frame.Width + r || y < -r - d.Run || y >= frame.Height + r) continue;
            int length = Math.Min(d.Run, age / 5);
            int colour = PixelSurface.Blend(d.Colour, 0x690b11, Math.Min(255, age / 2));
            for (int v = -r; v <= r + length; v++)
            {
                if (v > 0 && !Wall(tiles, d.X, d.Y + v)) break;
                if ((uint)(y + v) >= frame.Height) continue;
                int half = v > r ? (v >= r + length - 1 ? 1 : 0) : (int)Math.Sqrt(r * r - v * v);
                for (int u = -half; u <= half; u++)
                {
                    if (Math.Abs(u) == half && v <= r && ParticleNoise.RandomUnit(d.X + u + 397 * (d.Y + v)) < 0.42) continue;
                    if ((uint)(x + u) >= frame.Width || !Wall(tiles, d.X + u, d.Y + v)) continue;
                    ref int p = ref frame.Pixels[(y + v) * frame.Width + x + u];
                    p = PixelSurface.Blend(p, colour, Math.Abs(u) == half ? 152 : 216);
                }
            }
        }
    }
}
