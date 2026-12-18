using DTC.Core.Gaming;
using static Disabuse.Factory;

namespace Disabuse;

/// <summary>
/// Project nearby lights onto the window panes. Only the position, tint and
/// visibility change at runtime. The soft streak and its halo share one mask.
/// </summary>
internal static class WindowReflections
{
    private const int RadiusX = 34, RadiusY = 48;
    private static readonly byte[] Highlight = BuildHighlight();

    private static byte[] BuildHighlight()
    {
        var mask = new byte[RadiusX * RadiusY * 4];
        int index = 0;
        for (int j = -RadiusY; j < RadiusY; j++)
        for (int i = -RadiusX; i < RadiusX; i++)
        {
            float x = i + 0.5f, y = j + 0.5f;
            float Gaussian(float w, float h) => MathF.Exp(-x * x / (w * w) - y * y / (h * h));
            float value = 0.23f * Gaussian(17, 19) + 0.22f * Gaussian(4, 25) + 0.53f * Gaussian(10, 2.6f);
            mask[index++] = (byte)MathF.Round(255 * value);
        }
        return mask;
    }

    public static void Draw(PixelSurface frame, Factory game, AmbientOcclusion glass, LightSource light)
    {
        // Shift the reflection towards the viewer as the camera passes the lamp.
        int cx = (int)game.Camera, cy = (int)game.CameraY;
        int x = light.X + (int)Math.Round((game.Camera + Width * 0.5 - light.X) * 0.24);
        int y = light.Y + (int)Math.Round((game.CameraY + Height * 0.41 - light.Y) * 0.475);
        int left = Math.Max(cx, x - RadiusX), right = Math.Min(cx + Width, x + RadiusX);
        int top = Math.Max(cy, y - RadiusY), bottom = Math.Min(cy + Height, y + RadiusY);
        if (left >= right || top >= bottom || !glass.HasGlass(left, top, right, bottom)) return;

        float intensity = light.SampleAt(FactoryArt.Map, x, y) * LevelLighting.Transmission(light, x, y, game.Devices);
        if (intensity < 0.04f) return;
        // Keep the reflection dimmer than the bolt, regardless of its colour.
        bool bright = light.Emitter == PlasmaBolt.GlowColour || light.Colour.Z > 1;
        var colour = light.Colour * (intensity * (bright ? 0.31f : 0.60f));
        for (int v = top; v < bottom; v++)
        {
            int k = (v - y + RadiusY) * RadiusX * 2 + left - x + RadiusX;
            for (int u = left; u < right; u++, k++)
            {
                byte weight = Highlight[k];
                if (weight < 3 || !glass.ExposedGlass(u - glass.Left, v - glass.Top)) continue;
                int index = (v - cy) * Width + u - cx;
                int pixel = frame.Pixels[index];
                var add = colour * weight;
                frame.Pixels[index] = unchecked((int)0xff000000) |
                    Math.Min(255, (pixel >> 16 & 255) + (int)add.X) << 16 |
                    Math.Min(255, (pixel >> 8 & 255) + (int)add.Y) << 8 |
                    Math.Min(255, (pixel & 255) + (int)add.Z);
            }
        }
    }
}
