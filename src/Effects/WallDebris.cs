using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class WallDebris
{
    private readonly (float X, float Y, float Dx, float Dy, int Size, int Colour, int HotTicks)[] m_chips;
    private List<DeathPart> m_plates;
    private int m_age;
    private const int PlateTicks = 180;

    public static void Shatter(Factory game, Turret gun, Sprite image)
    {
        var pieces = SpriteFragment.Split(image, null, maxPixels: 120, metal: true);
        var plates = new List<DeathPart>(pieces.Count * 3);
        var random = new Random(gun.X * 71 + gun.Y + game.Tick);
        foreach (var piece in pieces)
        {
            int dx = piece.OffsetX, dy = image.Height / 2 + piece.OffsetY;
            int x = gun.X + dx, y = gun.Y + dy;
            // Recessed guns can have half their casing inside the wall.
            if (Map.Solid(x, y) || game.Devices.StopsShot(x, y))
                (x, y) = (gun.TargetX, gun.TargetY);
            var velocity = new Vector2(dx * 0.14f + random.NextSingle() * 3 - 1.5f,
                dy * 0.12f - random.NextSingle() * 4);
            int spin = (dx < 0 ? -1 : 1) * random.Next(3, 7);
            plates.Add(new DeathPart(piece, new Vector2(x, y), velocity, 1, spin) { IsCasing = true });
        }
        Emit(game, gun.TargetX, gun.TargetY, 0, true, image, sound: false, hot: true).m_plates = plates;
    }

    public void AddPlates(LevelLighting lighting, int camera, int cameraY)
    {
        if (m_plates == null) return;
        int alpha = Math.Min(255, (PlateTicks - m_age) * 5);
        foreach (var plate in m_plates)
            if (plate.X - camera >= -40 && plate.X - camera <= Factory.Width + 40 &&
                plate.Y - cameraY is >= -40 and <= Factory.Height + 40)
                plate.AddFigure(lighting, DeathKind.Normal, m_age, alpha);
    }

    public static WallDebris Emit(Factory game, int x, int y, int direction, bool first, Sprite tile = null, bool sound = true,
        bool hot = false)
    {
        var random = new Random(x + 71 * y + game.Tick);
        tile ??= Get("steel" + Map.Foreground[y / LevelMap.TileHeight][x / LevelMap.TileWidth]);
        var burst = new WallDebris(x, y, direction, first, random, tile, hot);
        game.Debris.Add(burst);
        for (int i = 0; i < (first ? 8 : 3); i++)
            game.Smoke.Add(new SmokePuff(x + random.Next(-9, 10), y + random.Next(-17, 18),
                game.Tick, random.Next(35, 68), direction * random.Next(24, 65) + random.Next(-25, 26),
                0.9 + random.NextDouble(), 0.25 + random.NextDouble() * 0.25, random.NextDouble() * 0.55));
        if (sound && x >= game.Camera - 100 && x <= game.Camera + Factory.Width + 100 &&
            y >= game.CameraY - 90 && y <= game.CameraY + Factory.Height + 90)
            game.Play("crack" + random.Next(4), first ? 0.44f : 0.2f, x);
        return burst;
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
        if (m_plates != null)
        {
            // Start the smaller pieces on the next tick, at the point of impact.
            int count = m_plates.Count;
            for (int i = 0; i < count; i++)
            {
                var plate = m_plates[i];
                float speed = plate.Move(devices, m_age + 1);
                if (speed > 3.5f) plate.Split(m_plates, i, speed, m_age + 1);
            }
        }
        if (m_age >= 75) return ++m_age < PlateTicks;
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
        return ++m_age < 75 || m_plates != null;

        bool Blocked(float x, float y) => Map.Solid((int)x, (int)y) || devices.StopsShot((int)x, (int)y);
    }

    public void Draw(PixelSurface frame, LevelLighting lighting, int camera, int cameraY)
    {
        if (m_age >= 75) return;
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
