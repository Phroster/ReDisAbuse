using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// A low puff on either side of the feet. The dust spreads quickly across
/// the tread, then slows and lifts into the room's lighting.
/// </summary>
internal readonly record struct LandingDust(int X, int Y, int Tick, float Strength)
{
    public const int Lifetime = 54;

    public void Draw(SmokeLayer layer, int cameraX, int cameraY, int tick)
    {
        int age = tick - Tick;
        int count = 2 + (int)(5 * Strength);
        int seed = Tick * 53 + X * 7;
        for (int i = 0; i < count * 2; i++)
        {
            double Noise(int offset) => ParticleNoise.RandomUnit(seed + i * 4 + offset);
            double t = (age + 1) / (Lifetime * (0.6 + 0.4 * Noise(0)));
            if (t >= 1) continue;
            int side = i % 2 == 0 ? -1 : 1;
            double spread = (1 - Math.Pow(1 - t, 4)) * (12 + 23 * Strength);
            double x = X - cameraX + side * (5 + (0.25 + Noise(1)) * spread);
            double y = Y - cameraY - 3 - t * (10 + 20 * Noise(2));
            double size = (7 + 12 * t) * (0.65 + Noise(3) * 0.7);
            double alpha = 143 * Strength * Math.Min(1, (age + 1) / 4.0) * (1 - t) * (1 - t * t);
            layer.DrawEllipse(x, y, size * 1.4, size * (0.67 + t * 0.35), alpha, 22);
        }
    }
}
