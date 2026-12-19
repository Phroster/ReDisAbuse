using DTC.Core.Gaming;

namespace Disabuse;

internal static class LavaBubbles
{
    public static void Draw(PixelSurface frame, MapObject pool, int x, int y, int tick)
    {
        if (x < -100 || x >= frame.Width + 100 || y < -30 || y >= frame.Height + 70) return;

        // Reconstruct each burst from the clock so camera movement and skipped
        // frames don't affect either the particles or the gameplay random stream.
        int seed = pool.Id * 7919;
        double Noise() => ParticleNoise.RandomUnit(seed++);
        int period = 54 + (int)(Noise() * 22);
        int clock = tick + (int)(Noise() * period);
        seed += clock / period * 37;
        int age = clock % period - (int)(Noise() * 7);
        if (age < 0) return;

        // The back edge starts at the sprite pivot. Each row of the sloping
        // surface is one pixel further towards the camera.
        int depth = 2 + (int)(Noise() * 10);
        x += pool.Direction * (9 + (int)(Noise() * 42) - depth);
        y += depth;
        int rise = 10 + (int)(Noise() * 7);
        int radius = 5 + (int)(Noise() * 5);
        if (age < rise)
        {
            int r = 1 + radius * age / rise;
            frame.Glow(x, y, r * 3, r * 2, 0xff790d, 110);
            for (int i = -r; i <= r; i++)
            {
                int h = (int)(Math.Sqrt(r * r - i * i) * 0.8);
                frame.Rect(x + i, y - h, 1, h + 1, 0xd92804);
                frame.Rect(x + i, y - h, 1, i < 0 ? 2 : 1, i < 0 ? 0xffec84 : 0xff9619);
            }
            return;
        }

        int t = age - rise;
        if (t < 12)
            frame.Glow(x, y, radius * 2 + t, 6, 0xffb620, (byte)(216 - t * 18));

        int count = 2 + (int)(Noise() * 4);
        for (int i = 0; i < count; i++)
        {
            double vx = Noise() * 1.8 - 0.9;
            int flight = 16 + (int)(Noise() * 20);
            if (t >= flight) continue;
            int u = x + (int)Math.Round(vx * (t + 3));
            int v = y - (int)Math.Round((0.15 * t + 0.65 * radius / flight) * (flight - t));
            int heat = 255 - t * 210 / flight;
            frame.Glow(u, v, 7, 7, 0xff5905, (byte)(heat / 2));
            frame.Rect(u, v, 2, 2, PixelSurface.Blend(0xff3600, 0xfff699, heat));
        }
    }
}
