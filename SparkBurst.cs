using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.Factory;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class SparkBurst
{
    private const int Count = 20, Lifetime = 36;
    private const float SlowestCooling = 0.6f, Gravity = 0.18f;
    private readonly (Vector2 Position, Vector2 Velocity, float Rate, float Cooling, bool Bounced)[] m_sparks;

    private readonly bool m_organic;
    public bool Electrical { get; }
    public bool Small { get; }
    public int X { get; }
    public int Y { get; }
    public int Tick { get; }

    public SparkBurst(int x, int y, int tick, Vector2 normal = default, bool organic = false,
        bool electrical = false, bool small = false)
    {
        Small = small;
        m_organic = organic;
        Electrical = electrical;
        m_sparks = new (Vector2, Vector2, float, float, bool)[electrical || small ? 4 : Count];
        X = x;
        Y = y;
        Tick = tick;
        int seed = tick * Count + x * 397 + y;
        var tangent = new Vector2(-normal.Y, normal.X);
        for (int i = 0; i < m_sparks.Length; i++)
        {
            float rate = SlowestCooling + 0.8f * (float)ParticleNoise.RandomUnit(seed + i);
            Vector2 velocity;
            if (electrical)
            {
                float dx = (float)ParticleNoise.RandomUnit(seed + Count + i) - 0.5f;
                velocity = new Vector2(dx * 4.5f, -1.9f + 2.4f * (float)ParticleNoise.RandomUnit(seed + 2 * Count + i));
                rate = 1 + rate * 0.6f;
            }
            else if (normal == Vector2.Zero)
            {
                // Contact damage has no single point of impact.
                float speed = 1 + 3 * (float)ParticleNoise.RandomUnit(i);
                velocity = new Vector2(MathF.Cos(i * 5), MathF.Sin(i * 5)) * speed;
                velocity.Y -= 1.5f;
            }
            else
            {
                float away = 1.3f + 2.6f * (float)ParticleNoise.RandomUnit(seed + Count + i);
                float across = 6.4f * ((float)ParticleNoise.RandomUnit(seed + 2 * Count + i) - 0.5f);
                velocity = normal * away + tangent * across;
                velocity.Y -= Math.Abs(normal.X); // A little lift on side hits.
            }
            if (small) rate += 0.9f;
            m_sparks[i] = (new Vector2(x + 0.5f, y + 0.5f), velocity, rate, 0, false);
        }
    }

    private static bool Solid(MapDevices devices, int x, int y) => Map.Solid(x, y) || devices.StopsShot(x, y);

    public static Vector2 SurfaceNormal(MapDevices devices, int x, int y)
    {
        // Average across several steps of the pixel staircase on a slope.
        const int radius = 5;
        var normal = Vector2.Zero;
        for (int dy = -radius; dy <= radius; dy++)
        for (int dx = -radius; dx <= radius; dx++)
            if (dx * dx + dy * dy <= radius * radius && Solid(devices, x + dx, y + dy))
                normal -= new Vector2(dx, dy);
        return normal == Vector2.Zero ? normal : Vector2.Normalize(normal);
    }

    public bool Expired(int tick) => (tick - Tick) * (Small ? SlowestCooling + 0.9f : SlowestCooling) >= Lifetime;

    public void Update(MapDevices devices)
    {
        foreach (ref var spark in m_sparks.AsSpan())
        {
            spark.Cooling += spark.Rate;
            if (spark.Cooling >= Lifetime) continue;
            if (devices.StopsShot((int)spark.Position.X, (int)spark.Position.Y))
            {
                // A moving door or lift has overtaken this spark.
                spark.Cooling = Lifetime;
                continue;
            }
            if (spark.Velocity == Vector2.Zero) continue;
            var delta = spark.Velocity + new Vector2(0, Gravity / 2);
            spark.Velocity.Y += Gravity;
            int steps = (int)MathF.Ceiling(Math.Max(Math.Abs(delta.X), Math.Abs(delta.Y)));
            var start = spark.Position;
            for (int step = 1; step <= steps; step++)
            {
                var next = start + delta * (step / (float)steps);
                if (!Solid(devices, (int)next.X, (int)next.Y))
                {
                    spark.Position = next;
                    continue;
                }

                // One small skip on landing, then cool in place.
                var normal = spark.Bounced
                    ? Vector2.Zero
                    : SurfaceNormal(devices, (int)spark.Position.X, (int)spark.Position.Y);
                spark.Velocity = normal.Y < -0.4f && Vector2.Dot(spark.Velocity, normal) < 0
                    ? Vector2.Reflect(spark.Velocity, normal) * 0.32f
                    : Vector2.Zero;
                spark.Bounced = true;
                break;
            }
        }
    }

    public void Draw(PixelSurface frame, int camera, int cameraY)
    {
        for (int i = 0; i < m_sparks.Length; i++)
        {
            ref readonly var spark = ref m_sparks[i];
            float cooling = spark.Cooling;
            if (cooling >= Lifetime) continue;
            int x = (int)spark.Position.X - camera, y = (int)spark.Position.Y - cameraY;
            int alpha = Math.Min(255, (int)((Lifetime - cooling) * 255 / 8));
            bool blood = m_organic && i % 5 != 0;
            int colour;
            if (Electrical)
            {
                frame.Glow(x, y, 7, 6, 0x409fff, (byte)Math.Max(0, 80 - 3 * cooling));
                colour = PixelSurface.Blend(0xf4ffff, 0x529aff, (int)(cooling * 255 / Lifetime));
            }
            else if (blood)
                colour = PixelSurface.Blend(0xff392c, 0x650c19, Math.Min(255, (int)(cooling * 11)));
            else
            {
                if (Small) frame.Glow(x, y, 6, 5, 0xff8315, (byte)Math.Max(0, 100 - 4 * cooling));
                else frame.Glow(x, y, 10, 9, 0xff8315, (byte)Math.Max(0, 185 - 6.5f * cooling));
                colour = SparkColour(cooling);
            }
            for (int row = Math.Max(0, y); row < Math.Min(Height, y + 2); row++)
            for (int col = Math.Max(0, x); col < Math.Min(Width, x + 3); col++)
            {
                int index = row * Width + col;
                frame.Pixels[index] = PixelSurface.Blend(frame.Pixels[index], colour, alpha);
            }
        }
    }

    private static int SparkColour(float age)
    {
        const int hot = 0xffffef, yellow = 0xffdf48, ember = 0xff711e, ash = 0x817773;
        return age switch
        {
            < 6 => hot,
            < 12 => PixelSurface.Blend(hot, yellow, (int)((age - 6) * 255 / 6)),
            < 18 => PixelSurface.Blend(yellow, ember, (int)((age - 12) * 255 / 6)),
            < 28 => PixelSurface.Blend(ember, ash, (int)((age - 18) * 255 / 10)),
            _ => ash
        };
    }
}
