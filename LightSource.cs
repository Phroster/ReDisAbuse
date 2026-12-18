using System.Numerics;
using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// Positions, reach and occlusion are in world space. The fixed part of each lamp's
/// visibility is sampled once. Moving lights use the same test at draw time.
/// </summary>
internal readonly struct LightSource
{
    public const int Step = 4;
    public readonly int X, Y, Rx, Ry;
    public Vector3 Colour { get; private init; }
    public float Power { get; private init; }
    private readonly int m_left, m_top, m_stride;
    private readonly float[] m_visibility;
    private readonly MapLight m_lamp;
    public readonly int Emitter;
    public bool FillOnly { get; init; }
    public float Warning { get; private init; }
    private Vector2 Beam { get; init; }

    public LightSource(int x, int y, int rx, int ry, Vector3 colour, int emitter = 0)
    {
        X = x;
        Y = y;
        Rx = rx;
        Ry = ry;
        Colour = colour;
        Emitter = emitter;
        Power = 1;
    }

    public LightSource(LevelMap map, MapLight lamp, Vector3 colour, int emitter = 0)
        : this(lamp.X, lamp.Y, lamp.RadiusX, lamp.RadiusY, colour, emitter)
    {
        m_lamp = lamp;
        // Some lamps are recessed into a floor or ceiling. Cast from the exposed face.
        if (map.Solid(X, Y))
        {
            for (int i = 1; i <= 32; i++)
            {
                if (!map.Solid(X, Y - i)) { Y -= i; break; }
                if (!map.Solid(X, Y + i)) { Y += i; break; }
                if (!map.Solid(X - i, Y)) { X -= i; break; }
                if (!map.Solid(X + i, Y)) { X += i; break; }
            }
        }
        m_left = (X - Rx) / Step * Step;
        m_top = (Y - Ry) / Step * Step;
        m_stride = 2 * Rx / Step + 2;
        int rows = 2 * Ry / Step + 2;
        m_visibility = new float[m_stride * rows];
        // A point source flush with the floor cuts a horizontal line across
        // open shafts. Give it a little height when baking the ledge shadow.
        int samples = 1;
        if (map.Solid(X, Y + 1) && !map.Solid(X, Y))
            while (samples <= 8 && !map.Solid(X, Y - samples * 2)) samples++;
        for (int j = 0; j < rows; j++)
        for (int i = 0; i < m_stride; i++)
        {
            int x = m_left + i * Step, y = m_top + j * Step;
            int count = samples > 1 && y > Y && !map.Solid(x, y) ? samples : 1;
            m_visibility[j * m_stride + i] = Trace(map, x, y, count);
        }
    }

    public const int GreenStrip = 0x71ff42;
    public const int PanelButton = 0xff170b;
    public const int Beacon = 0xff1008;

    public LightSource Sweep(float angle, float power) => this with
    {
        Beam = new Vector2(MathF.Cos(angle), MathF.Sin(angle)),
        Colour = Colour * power,
        Power = power
    };

    public LightSource Warn(float amount, float intensity) => this with
    {
        Warning = amount,
        Colour = Vector3.Lerp(Colour, new Vector3(1.85f, 0.056f, 0.025f) * intensity, amount),
        Power = float.Lerp(Power, intensity, amount)
    };

    public static LightSource Fill(LevelMap map, MapLight light)
    {
        // The map stores intensity only. Give the background lamps a cool tint.
        var colour = light.Kind == 0 ? new Vector3(0.31f, 0.55f, 0.83f) : new Vector3(0.48f, 0.54f, 0.62f);
        return new LightSource(map, light, colour) { FillOnly = true };
    }

    public LightSource AtTick(int tick)
    {
        if (Emitter == PanelButton)
        {
            // Pulse between 10% and full brightness over 1.5 seconds at 60 Hz.
            float pulse = 0.55f + 0.45f * MathF.Cos(MathF.Tau * (tick % 90) / 90);
            return this with { Colour = Colour * pulse, Power = pulse };
        }

        // Pick the faulty strips in world space so scrolling never changes their phase.
        if (Emitter != GreenStrip) return this;
        int seed = X + Y * 8192 + 8433;
        if (ParticleNoise.RandomUnit(seed) >= 0.1) return this;
        int period = 275 + (int)(ParticleNoise.RandomUnit(seed + 1) * 210);
        int age = (tick + (int)(ParticleNoise.RandomUnit(seed + 303) * period)) % period;
        if (age >= 34) return this;
        // A brief dip, a partial recovery, then a longer brownout.
        float power = age switch
        {
            < 3 => 1 - age * 0.29f,
            < 7 => 0.13f,
            < 11 => 0.13f + (age - 7) * 0.17f,
            < 14 => 0.81f - (age - 11) * 0.24f,
            < 22 => 0.09f,
            _ => 0.09f + (age - 22) * (0.91f / 12)
        };
        return this with { Colour = Colour * power, Power = power };
    }

    // The background samples on the grid. Interpolate for moving figures so
    // light and shadow weights do not jump every four world pixels.
    public float SampleAt(LevelMap map, int x, int y)
    {
        if (m_visibility == null) return Sample(map, x, y);
        int u = x & -Step, v = y & -Step;
        float fx = (x - u) / (float)Step, fy = (y - v) / (float)Step;
        return (Sample(map, u, v) * (1 - fx) + Sample(map, u + Step, v) * fx) * (1 - fy) +
               (Sample(map, u, v + Step) * (1 - fx) + Sample(map, u + Step, v + Step) * fx) * fy;
    }

    public float Sample(LevelMap map, int x, int y)
    {
        if (Math.Abs(x - X) > Rx || Math.Abs(y - Y) > Ry) return 0;
        float strength = m_visibility == null ? Trace(map, x, y)
            : m_visibility[(y - m_top) / Step * m_stride + (x - m_left) / Step];
        if (Emitter != Beacon || strength <= 0) return strength;

        // Only the angle changes. Reuse the wall visibility baked for the lamp.
        int dx = x - X, dy = y - Y;
        float along = dx * Beam.X + dy * Beam.Y;
        float across = dx * Beam.Y - dy * Beam.X;
        float width = 12 + Math.Max(0, along) * 0.48f;
        float cone = Math.Max(0, 1 - across * across / (width * width));
        float spill = 0.06f + 0.55f * Math.Max(0, 1 - (dx * dx + dy * dy) / 3600f);
        return strength * (spill + cone * cone * Math.Clamp(1 + along / 18, 0, 1));
    }

    private float Trace(LevelMap map, int x, int y, int samples = 1)
    {
        int dx = x - X, dy = y - Y;
        float falloff;
        if (m_lamp != null && Emitter == 0)
        {
            falloff = m_lamp.Intensity(dx, dy);
        }
        else
        {
            falloff = 1 - dx * dx / (float)(Rx * Rx) - dy * dy / (float)(Ry * Ry);
            if (falloff <= 0) return 0;
            falloff *= falloff;
        }
        if (falloff <= 0) return 0;
        float visible = Visibility(map, dx, dy, Y);
        if (samples == 1) return falloff * visible;
        for (int i = 1; i < samples; i++)
            visible += Visibility(map, dx, dy + i * 2, Y - i * 2);
        return falloff * visible / samples;
    }

    private float Visibility(LevelMap map, int dx, int dy, int sourceY)
    {
        int distance = Math.Max(Math.Abs(dx), Math.Abs(dy));
        for (int t = 3; t < distance; t += 3)
        {
            if (!map.Solid(X + dx * t / distance, sourceY + dy * t / distance)) continue;
            // Illuminate the visible bevel of the first solid tile, then stop.
            return Math.Max(0, 1 - (distance - t) / 23f);
        }
        return 1;
    }
}
