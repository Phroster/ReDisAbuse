using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.Factory;

namespace Disabuse;

/// <summary>
/// Collect bright highlights at quarter resolution and spread their colour over
/// the finished scene. Interpolate the result to avoid visible blocks in the mist.
/// </summary>
internal sealed class Bloom
{
    private static readonly int W = (Width + 3) / 4;
    private const int H = Height / 4;
    private readonly Vector3[] m_glow = new Vector3[W * H];
    private readonly Vector3[] m_temp = new Vector3[W * H];

    public void Apply(PixelSurface frame)
    {
        Array.Clear(m_glow);
        var pixels = frame.Pixels;
        for (int y = 0; y < Height; y++)
        for (int x = 0; x < Width; x++)
        {
            int p = pixels[y * Width + x], r = p >> 16 & 255, g = p >> 8 & 255, b = p & 255;
            int peak = Math.Max(Math.Max(r, g), b);
            if (peak <= 128) continue;
            m_glow[y / 4 * W + x / 4] += new Vector3(r, g, b) * ((peak - 128) / (127f * 16));
        }
        for (int i = 0; i < 3; i++)
        {
            Blur(m_glow, m_temp, W, H);
            Blur(m_temp, m_glow, H, W);
        }
        for (int y = 0; y < Height; y++)
        {
            int top = Math.Max(0, (y + 2) / 4 - 1) * W, bottom = Math.Min(H - 1, (y + 2) / 4) * W;
            float v = ((y + 2) % 4 + 0.5f) / 4;
            var a = Vector3.Lerp(m_glow[top], m_glow[bottom], v);
            for (int x = -2; x < Width; x += 4)
            {
                int u = Math.Min(W - 1, (x + 2) / 4);
                var b = Vector3.Lerp(m_glow[top + u], m_glow[bottom + u], v);
                if ((a + b).LengthSquared() > 0.5f)
                {
                    var delta = (b - a) * 0.25f;
                    var value = a + delta * 0.5f;
                    for (int j = 0; j < 4 && x + j < Width; j++, value += delta)
                    {
                        if (x + j < 0) continue;
                        int k = y * Width + x + j, p = pixels[k];
                        pixels[k] = unchecked((int)0xff000000) |
                            Math.Min(255, (p >> 16 & 255) + (int)value.X) << 16 |
                            Math.Min(255, (p >> 8 & 255) + (int)value.Y) << 8 |
                            Math.Min(255, (p & 255) + (int)value.Z);
                    }
                }
                a = b;
            }
        }
    }

    private static void Blur(Vector3[] src, Vector3[] dest, int width, int height)
    {
        for (int y = 0; y < height; y++)
        {
            int start = y * width;
            var sum = src[start] * 3 + src[start + 1] + src[start + 2];
            for (int x = 0; x < width; x++)
            {
                dest[x * height + y] = sum * 0.2f;
                sum += src[start + Math.Min(width - 1, x + 3)] - src[start + Math.Max(0, x - 2)];
            }
        }
    }
}
