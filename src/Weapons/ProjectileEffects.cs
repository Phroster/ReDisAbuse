using System.Numerics;
using DTC.Core.Gaming;

namespace Disabuse;

internal static class ProjectileEffects
{
    public static void Glow(PixelSurface frame, int x, int y, int tailX, int tailY, int radius, int colour)
    {
        // Overlapping pools follow the actual tracer at any angle, hottest towards the tip.
        frame.Glow(tailX, tailY, radius, radius, colour, 44);
        frame.Glow((x + tailX) / 2, (y + tailY) / 2, radius, radius, colour, 68);
        frame.Glow(x, y, radius, radius, colour, 94);
    }

    public static void Impact(Factory game, int x, int y, Vector2 normal, bool small = false)
    {
        game.Sparks.Add(new SparkBurst(x, y, game.Tick, normal, small: small));

        // Leave short-lived wisps at the impact, without advancing the gameplay RNG.
        int seed = game.Tick * 397 ^ x * 7919 ^ y;
        double Noise() => ParticleNoise.RandomUnit(seed++);
        // Every turret round leaves a trace. Keep the wisps smaller where
        // the five guns fire together, so the floor remains visible.
        if (!small && Noise() > 0.65) return;
        double size = small ? 0.8 : 1;
        game.Smoke.Add(new SmokePuff(x + normal.X * 4, y + normal.Y * 4, game.Tick,
            (small ? 52 : 76) + (int)(Noise() * 42), normal.X * 12 + Noise() * 32 - 16,
            size * (1.10 + Noise() * 0.65), 0.60 + Noise() * 0.35, 0.18 + Noise() * 0.52));
    }
}
