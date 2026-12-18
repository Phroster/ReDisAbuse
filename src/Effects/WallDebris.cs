using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class WallDebris
{
    private readonly (float X, float Y, float Dx, float Dy, int Size, int Colour, int HotTicks)[] m_chips;
    private int m_age;

    public static void Emit(Factory game, int x, int y, int direction, bool first, Sprite tile = null, bool sound = true,
        bool hot = false)
    {
        var random = new Random(x + 71 * y + game.Tick);
        tile ??= Get("steel" + Map.Foreground[y / LevelMap.TileHeight][x / LevelMap.TileWidth]);
        game.Debris.Add(new WallDebris(x, y, direction, first, random, tile, hot));
        for (int i = 0; i < (first ? 8 : 3); i++)
            game.Smoke.Add(new SmokePuff(x + random.Next(-9, 10), y + random.Next(-17, 18),
                game.Tick, random.Next(35, 68), direction * random.Next(24, 65) + random.Next(-25, 26),
                0.9 + random.NextDouble(), 0.25 + random.NextDouble() * 0.25, random.NextDouble() * 0.55));
        if (sound && x >= game.Camera - 100 && x <= game.Camera + Factory.Width + 100 &&
            y >= game.CameraY - 90 && y <= game.CameraY + Factory.Height + 90)
            game.Play("crack" + random.Next(4), first ? 0.44f : 0.2f, x);
    }

    private WallDebris(int x, int y, int direction, bool first, Random random, Sprite tile, bool hot)
    {
        m_chips = new (float, float, float, float, int, int, int)[first ? 18 : 7];
        foreach (ref var chip in m_chips.AsSpan())
        {
            int sample = tile.Pixel(random.Next(tile.Width), random.Next(tile.Height));
            int colour = PixelSurface.Blend(sample, 0xc9c2b4, random.Next(55, 167));
            float dx = direction == 0 ? random.NextSingle() * 6 - 3 : direction * (1 + random.NextSingle() * 4);
            chip = (x + random.Next(-6, 7), y + random.Next(-14, 15), dx, random.NextSingle() * 4 - 3,
                random.Next(2, 6), colour, 0);
            // The end plates are mounted on a wall. Shed their fragments from
            // the open edge so the masonry doesn't trap them in a vertical line.
            if (hot && Map.Solid((int)chip.X, (int)chip.Y))
            {
                int side = !Map.Solid(x + 40, y) ? 1 : -1;
                if (!Map.Solid(x + side * 40, y))
                {
                    chip.X += side * 40;
                    chip.Dx = side * Math.Abs(chip.Dx);
                }
            }
            if (hot && chip.Size <= 3)
            {
                chip.HotTicks = 42 + (int)(ParticleNoise.RandomUnit(colour + x) * 32);
                chip.Dx *= 1.65f;
                chip.Dy = chip.Dy * 2 - 1;
            }
        }
    }

    public bool Update(MapDevices devices)
    {
        foreach (ref var chip in m_chips.AsSpan())
        {
            chip.Dy = Math.Min(10, chip.Dy + 0.25f);
            if (Blocked(chip.X + chip.Dx, chip.Y)) chip.Dx *= -0.35f;
            chip.X += chip.Dx;
            if (chip.Dy > 0 && Blocked(chip.X, chip.Y + chip.Dy))
            {
                chip.Dy = chip.Dy > 2 ? -chip.Dy * 0.33f : 0;
                chip.Dx *= 0.55f;
            }
            else chip.Y += chip.Dy;
        }
        return ++m_age < 75;

        bool Blocked(float x, float y) => Map.Solid((int)x, (int)y) || devices.StopsShot((int)x, (int)y);
    }

    public void Draw(PixelSurface frame, LevelLighting lighting, int camera, int cameraY)
    {
        int alpha = Math.Min(255, (75 - m_age) * 12);
        foreach (var chip in m_chips)
        {
            int x = (int)chip.X - camera, y = (int)chip.Y - cameraY;
            if ((uint)x >= frame.Width || (uint)y >= frame.Height) continue;
            int colour = lighting.Smoke((int)chip.X, (int)chip.Y, chip.Colour);
            if (m_age < chip.HotTicks)
            {
                float heat = 1 - m_age / (float)chip.HotTicks;
                int ember = PixelSurface.Blend(0xff4105, 0xffec85, (int)(heat * 255));
                colour = PixelSurface.Blend(colour, ember, Math.Min(255, (int)(heat * 945)));
                frame.Glow(x, y, 9, 7, 0xff610d, (byte)(heat * 133));
            }
            int height = chip.Size > 3 ? 4 : 2;
            for (int j = 0; j < height && y + j < frame.Height; j++)
            for (int i = j / 2; i < chip.Size - j / 2 && x + i < frame.Width; i++)
            {
                ref int pixel = ref frame.Pixels[(y + j) * frame.Width + x + i];
                pixel = PixelSurface.Blend(pixel, colour, alpha);
            }
        }
    }
}
