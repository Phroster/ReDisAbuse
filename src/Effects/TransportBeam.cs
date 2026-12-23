using System.Numerics;
using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// A rising scan pulls motes onto the opaque pixels of the current pose.
/// Derive every path from sprite coordinates so paused and restored frames match.
/// </summary>
internal readonly record struct TransportBeam(Sprite Image, int Left, int Top, bool Flip, float Phase)
{
    public const int RobotTicks = 60, StepTicks = 42;
    private const int Cyan = 0x41eeff, White = 0xdbffff;
    private float Power => Math.Min(1, Math.Min((Phase + 0.04f) * 6, (1 - Phase) * 5));
    private int Scan => (int)(Image.Height * (1.18f - Phase * 1.4f));

    public LightSource Light => new(Left + Image.Width / 2, Top + Scan, Image.Width + 35,
        Image.Height + 64, new Vector3(0.19f, 0.92f, 1.36f) * Power);

    public void Draw(PixelSurface frame, int cameraX, int cameraY)
    {
        int left = Left - cameraX, top = Top - cameraY;
        int width = Image.Width, height = Image.Height;
        float power = Power;
        int scan = Scan;
        frame.Glow(left + width / 2, top + scan, width * 2 / 3, 15, Cyan, (byte)(105 * power));

        for (int y = 0; y < height; y += 2)
        for (int x = 0; x < width; x += 2)
        {
            if (!Image.Opaque(x, y)) continue;
            int u = left + (Flip ? width - x - 2 : x), v = top + y;
            int seed = (y * width + x) * 7 + 1;
            float noise = (float)ParticleNoise.RandomUnit(seed);
            int distance = Math.Abs(y - scan);
            if (distance <= 2 || distance < 13 * noise)
            {
                int shade = distance <= 2 ? White : Cyan;
                frame.Rect(u, v, 2, 2, PixelSurface.Blend(Image.Pixel(x, y), shade,
                    (int)(power * (distance <= 2 ? 245 : 160))));
            }

            if (noise > 0.23f) continue;
            // Each mote lands as the scan reaches its row, then briefly glitters.
            float arrival = (1.18f - y / (float)height) / 1.4f + (noise - 0.115f) * 0.55f;
            float t = (arrival - Phase) / 0.36f;
            if (t is < -0.22f or > 1) continue;
            float strength = power * Math.Min(1, t < 0 ? 1 + t / 0.22f : (1 - t) * 3);
            float fall = Math.Max(0, t);
            u += (int)((ParticleNoise.RandomUnit(seed + 1) - 0.5) * 105 * fall * fall);
            v -= (int)((28 + ParticleNoise.RandomUnit(seed + 2) * 88) * fall);
            if ((uint)u >= frame.Width || (uint)v >= frame.Height) continue;
            int colour = noise < 0.08f ? White : Cyan;
            int length = 1 + (int)(fall * 6);
            for (int i = 0; i < length && i <= v; i++)
            {
                ref int pixel = ref frame.Pixels[(v - i) * frame.Width + u];
                pixel = PixelSurface.Blend(pixel, colour, (int)(255 * strength * (length - i) / length));
            }
            if (noise < 0.08f) frame.Glow(u, v, 4, 6, Cyan, (byte)(120 * strength));
        }
    }
}
