using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// Find diagonal edges in the original pixel grid and blend their corners
/// on the doubled grid. Keep straight edges, short details and glass intact.
/// </summary>
internal static class TileSmoothing
{
    public static Sprite Apply(Sprite tile)
    {
        int width = tile.Width / 2, height = tile.Height / 2;
        var steps = FindSteps(tile, width, height);
        int[] pixels = null;
        for (int y = 0; y < height - 1; y++)
        for (int x = 0; x < width; x++)
        {
            int step = steps[y, x];
            if (step == 0) continue;
            bool Matches(int u, int v) => u >= 0 && u < width && v >= 0 && v < height && steps[v, u] == step;

            // Only follow runs of three or more matching steps, in either direction.
            int run = Math.Abs(step);
            for (int dx = -run; dx <= run; dx += 2 * run)
            {
                if (Matches(x - dx, y - 1)) continue;
                int count = 1;
                while (Matches(x + count * dx, y + count)) count++;
                if (count < 3) continue;

                pixels ??= tile.CopyPixels();
                for (int i = 0; i < count; i++)
                    BlendStep(tile, pixels, x + i * dx, y + i, dx);
            }
        }
        return pixels == null ? tile : new Sprite(tile.Width, tile.Height, pixels, tile.Anchor);
    }

    private static int[,] FindSteps(Sprite tile, int width, int height)
    {
        var steps = new int[height, width];
        for (int y = 0; y < height - 1; y++)
        for (int x = 0; x < width;)
        {
            int start = x, sign = Contrast(tile, x++, y);
            if (sign == 0) continue;
            while (x < width && Contrast(tile, x, y) == sign) x++;
            // Store the step width and whether the light side is above or below.
            if (x - start <= 2) steps[y, start] = sign * (x - start);
        }

        return steps;
    }

    private static int Contrast(Sprite tile, int x, int y)
    {
        static int Light(int rgb) => ((rgb >> 16 & 255) + 2 * (rgb >> 8 & 255) + (rgb & 255)) / 4;
        int a = tile.Pixel(2 * x, 2 * y), b = tile.Pixel(2 * x, 2 * y + 2);
        if (a == 0 || b == 0) return 0;
        int difference = Light(a) - Light(b);
        return Math.Abs(difference) >= 22 ? Math.Sign(difference) : 0;
    }

    private static void BlendStep(Sprite tile, int[] pixels, int x, int y, int dx)
    {
        // A 1:1 diagonal covers half a pixel on either side of the boundary.
        // For a 2:1 ramp the two pixels have 75% and 25% coverage.
        int run = Math.Abs(dx);
        int row = 2 * y + 1;
        for (int i = 0; i < run; i++)
        {
            int left = 2 * x + i, right = 2 * (x + run) - 1 - i;
            int top = dx > 0 ? left : right, bottom = dx > 0 ? right : left;
            int alpha = run == 1 ? 128 : i == 0 ? 192 : 64;
            pixels[row * tile.Width + top] = PixelSurface.Blend(tile.Pixel(top, row), tile.Pixel(top, row + 1), alpha);
            pixels[(row + 1) * tile.Width + bottom] = PixelSurface.Blend(tile.Pixel(bottom, row + 1), tile.Pixel(bottom, row), alpha);
        }
    }
}
