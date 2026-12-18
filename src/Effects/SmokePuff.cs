using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// Smoke drifts from its point of origin independently of the source.
/// </summary>
internal readonly record struct SmokePuff(double X, double Y, int Tick, int Lifetime,
    double Drift, double Scale, double Opacity, double Soot)
{
    public static SmokePuff Emit(double x, double y, int tick, double damage)
    {
        double Noise(int offset) => ParticleNoise.RandomUnit(tick * 8 + offset);

        // Overlap faint wisps and vary their density in loose clusters.
        double density = 0.75 + 0.25 * Math.Sin(tick * 0.18 + Math.Sin(tick * 0.05));
        return new SmokePuff(x + Noise(0) * 7 - 3.5, y + Noise(1) * 8 - 4, tick,
            65 + (int)(Noise(2) * 55), Noise(3) * 36 - 18,
            0.60 + 0.12 * damage + Noise(4) * 0.56,
            density * (0.09 + 0.045 * damage + Noise(5) * 0.14), 0.12 + Noise(6) * 0.76);
    }

    public void Draw(SmokeLayer layer, int camera, int cameraY, int tick)
    {
        int age = tick - Tick;
        layer.DrawPuff(X - camera + Drift * age / Lifetime, Y - cameraY, age, Lifetime, Tick, Scale, Opacity, Soot);
    }
}
