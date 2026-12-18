using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// All extractors share one set of frames and light shafts. Five identical
/// blades mean we only need to bake a fifth of a turn, including the fixed guard.
/// </summary>
internal sealed class VentilationFan(int centre, int ceiling, int phase, double rpm)
{
    private const int Size = 66, VisibleHeight = Size / 2, Frames = 144;
    private const int TicksPerBladeAtOneRpm = 60 * 60 / 5;
    private const int Reach = 112, Spread = 156, Width = Size + Spread;
    private static readonly Sprite[] Blades = new Sprite[Frames];
    private static readonly byte[][] Rays = new byte[Frames][];
    private readonly int m_left = centre - Size / 2;

    static VentilationFan()
    {
        var pixels = new int[Frames][];
        for (int i = 0; i < Frames; i++)
        {
            pixels[i] = new int[Size * VisibleHeight];
            Rays[i] = new byte[Width * Reach];
        }
        // The ceiling hides the upper half, with the hub just under its lip.
        // Bake only the visible rows, including their falloff into the corner.
        for (int y = 0; y < VisibleHeight; y++)
        for (int x = 0; x < Size; x++)
        {
            float u = x - Size / 2 + 0.5f, v = y + 0.5f;
            float shade = 0.24f + 0.53f * MathF.Sqrt(v / VisibleHeight);
            float radius = MathF.Sqrt(u * u + v * v);
            int index = y * Size + x;
            float grain = (float)ParticleNoise.RandomUnit(index) * 8 - 4;
            float rim = Housing(u, v, radius, grain);
            if (rim < 0) continue;
            if (rim > 0)
            {
                int colour = Steel(rim * shade);
                foreach (var image in pixels) image[index] = colour;
                continue;
            }

            // The blades sweep back towards the tips. The upper lip and the
            // grille cast fixed shadows across the turning metal.
            float angle = MathF.Atan2(v, u) * 5 / MathF.Tau + radius * radius * 0.00046f + 1;
            float light = Math.Clamp((26 - radius) / 4, 0.25f, 1) * 0.8f;
            if (y % 8 is 6 or 7) light *= 0.55f;
            for (int i = 0; i < Frames; i++)
            {
                float blade = (angle - i / (float)Frames) % 1;
                float coverage = Math.Clamp((0.46f - Math.Abs(2 * blade - 1)) * radius * 0.55f + 0.5f, 0, 1);
                float face = 60 + 68 * (blade - 0.25f);
                if (blade < 0.33f) face += 34;
                pixels[i][index] = Steel((9 + light * coverage * face + grain) * shade);
                Rays[i][y * Width + Spread + x] = (byte)(255 * (1 - coverage) * light);
            }
        }
        for (int i = 0; i < Frames; i++)
        {
            Blades[i] = new Sprite(Size, VisibleHeight, pixels[i]);
            BakeLight(Rays[i]);
        }
    }

    // Project each gap away from a light above the right edge of the grille.
    // Trace back one row at a time so the blade shadows widen as they travel.
    private static void BakeLight(byte[] rays)
    {
        Span<float> row = stackalloc float[Width + 1];
        row.Clear();
        for (int y = 0; y < Reach; y++)
        {
            float fade = 1 - y / (float)Reach;
            float backlight = 44 + Math.Min(30, y * 3);
            float depth = 43 + y;
            for (int x = 0; x < Width; x++)
            {
                int index = y * Width + x;
                float gap = rays[index] / 255f;
                float source = x + (Width - x) / depth;
                int column = (int)source;
                row[x] = float.Lerp(row[column], row[column + 1], source - column) + gap;
                // Let the wider gaps form distinct shafts even after diffusion.
                float alpha = backlight * gap * fade + 0.81f * row[x] * row[x] * fade * (2 - fade);
                rays[index] = (byte)Math.Min(255, alpha * 0.65f);
            }
            // Even a ray travelling exactly one pixel sideways per row diffuses.
            float previous = 0;
            for (int x = 0; x < Width; x++)
            {
                float current = row[x];
                row[x] = current * 0.86f + (previous + row[x + 1]) * 0.07f;
                previous = current;
            }
        }
    }

    private int Frame(int tick) => (int)((phase + tick * rpm * Frames / TicksPerBladeAtOneRpm) % Frames);

    public (float Volume, float Pan, float Pitch) SoundAt(Factory game)
    {
        double dx = m_left + Size / 2 - game.X, dy = ceiling + 16 - (game.Y - 30);
        double gain = 1 - dx * dx / (340 * 340) - dy * dy / (260 * 260);
        if (gain <= 0 || !game.ClearPath((int)game.X, (int)game.Y - 30, m_left + Size / 2, ceiling + 16))
            return default;

        // A gentle swell as each blade passes the grille. Pan around the
        // listener even when the camera stops at the end of a corridor.
        float air = 1 + 0.12f * MathF.Sin(MathF.Tau * Frame(game.Tick) / Frames);
        float pan = Math.Clamp(0.5f + (float)dx / 500, 0.06f, 0.94f);
        return (0.14f * (float)(gain * gain) * air, pan, 0.54f + 0.09f * (float)rpm);
    }

    public float DraftAt(int x, int y, MapDevices devices)
    {
        int dx = x - centre, dy = y - ceiling;
        if (dy is < 48 or > 240 || Math.Abs(dx) >= 180) return 0;

        // Trace from the grille to the open air above the floor vent.
        for (int h = 12; h < dy - 8; h += 6)
        {
            int u = centre + dx * h / dy;
            if (FactoryArt.Map.Solid(u, ceiling + h) || devices.StopsShot(u, ceiling + h)) return 0;
        }

        float direction = Math.Clamp(dx / 32f, -1, 1);
        float reach = (1 - Math.Abs(dx) / 180f) * Math.Clamp((240 - dy) / 110f, 0, 1);
        return direction * reach * (float)rpm * 0.012f;
    }

    public void DrawLight(PixelSurface frame, BreakableTerrain terrain, int camera, int cameraY, int tick)
    {
        int left = m_left - Spread - camera, top = ceiling - cameraY;
        if (left >= frame.Width || left + Width <= 0 || top >= frame.Height || top + Reach <= 0) return;
        if (terrain.Contains(m_left, ceiling) || terrain.Contains(m_left + Size - 1, ceiling)) return;
        var rays = Rays[Frame(tick)];
        for (int y = Math.Max(0, -top); y < Math.Min(Reach, frame.Height - top); y++)
        for (int x = Math.Max(0, -left); x < Math.Min(Width, frame.Width - left); x++)
        {
            int alpha = rays[y * Width + x];
            if (alpha == 0) continue;
            ref int pixel = ref frame.Pixels[(top + y) * frame.Width + left + x];
            pixel = PixelSurface.Blend(pixel, 0x94c3e6, alpha);
        }
    }

    // Negative outside the housing, zero where the rotating blades show through.
    private static float Housing(float x, float y, float radius, float grain)
    {
        float edge = Math.Min(33 - Math.Max(Math.Abs(x), y), (58 - Math.Abs(x) - y) * 0.71f);
        if (edge < 0) return -1;
        bool bright = x + y < 0;
        if (edge < 1) return 10;
        if (edge < 3) return (bright ? 93 : 28) + grain;
        if (radius > 29)
        {
            float dx = Math.Abs(x) - 24, dy = y - 24;
            if (dx * dx + dy * dy < 5) return dy > 0 && dx != 0.5f ? 110 : 14;
            return 52 - y * 0.24f + grain;
        }
        if (radius > 26) return (bright ? 17 : 82) + grain;
        if (radius < 3) return (bright ? 91 : 52) + grain;
        if (radius < 6) return (radius > 4 ? bright ? 108 : 24 : 40) + grain;
        // Narrow steel bars, with a highlight on the upper edge.
        return ((int)y % 8) switch
        {
            4 => 63 + grain,
            5 => 16 + grain,
            _ => 0
        };
    }

    private static int Steel(float value)
    {
        int n = (int)value;
        return unchecked((int)0xff000000) | n << 16 | (n + 3) << 8 | (n + 6);
    }

    public void Draw(PixelSurface frame, AmbientOcclusion occlusion, int camera, int cameraY, int tick)
    {
        var image = Blades[Frame(tick)];
        occlusion.AddFixture(image, m_left, ceiling);
        image.Draw(frame, m_left - camera, ceiling - cameraY);
    }
}
