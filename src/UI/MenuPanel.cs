using DTC.Core.Gaming;

namespace Disabuse;

internal static class MenuPanel
{
    public const int Orange = 0xff9c47, White = 0xfff4db, Muted = 0xbac4c9;
    private const int Ink = 0x0b1118;
    private const int Corner = 10;
    private static readonly PixelFont Punctuation = new(4, 5, "?!", [0xe1604, 0x44404]);

    public static void Draw(PixelSurface f, int width, int height)
    {
        int x = (f.Width - width) / 2, y = (f.Height - height) / 2;
        for (int i = 0; i < f.Pixels.Length; i++)
            f.Pixels[i] = PixelSurface.Blend(f.Pixels[i], 0x020509, 154);
        DrawShadow(f, x, y, width, height);

        // Chamfer the steel surround and pick up the amber stripe from the HUD.
        for (int row = 0; row < height; row++)
        {
            int cut = Math.Max(0, Corner - Math.Min(row, height - row - 1));
            f.Rect(x + cut, y + row, width - cut * 2, 1, 0x51616a);
            if (row > 0 && row < height - 1)
                f.Rect(x + cut + 1, y + row, width - cut * 2 - 2, 1,
                    PixelSurface.Blend(0x17232d, Ink, 255 * row / height));
        }
        f.Rect(x + 18, y, 62, 3, Orange);
        for (int i = 0; i < 4; i++)
            f.Line(x + 87 + 7 * i, y + 3, x + 90 + 7 * i, y, Orange, 2);
    }

    private static void DrawShadow(PixelSurface f, int x, int y, int width, int height)
    {
        // Feather the offset silhouette, including the four diagonal edges.
        const int offset = 8;
        for (int row = 0; row < height + 2 * offset; row++)
        {
            int dy = Math.Max(offset - row, row - offset - height + 1);
            int start = row < height - Corner ? width - Corner : 0;
            for (int col = start; col < width + 2 * offset; col++)
            {
                int dx = Math.Max(offset - col, col - offset - width + 1);
                float distance = Math.Max(Math.Max(dx, dy), (dx + dy + Corner) * 0.7071f);
                float t = Math.Clamp((offset - distance) / (2 * offset), 0, 1);
                ref int pixel = ref f.Pixels[(y + row) * f.Width + x + col];
                pixel = PixelSurface.Blend(pixel, 0, (int)(200 * t * t * (3 - 2 * t)));
            }
        }
    }

    public static void Heading(PixelSurface f, int x, int y, string text, string punctuation)
    {
        f.Text(x, y, text, 3, White);
        f.Text(x + PixelFont.Default.MeasureText(text, 3).Width, y, punctuation, 3, Orange, font: Punctuation);
    }

    public static void Button(PixelSurface f, int x, int y, int width, string text, bool selected)
    {
        f.Rect(x, y, width, 32, selected ? Orange : 0x51616a);
        if (!selected) f.Rect(x + 1, y + 1, width - 2, 30, Ink);
        int left = x + (width - PixelFont.Default.MeasureText(text, 2).Width) / 2 + 1;
        f.Text(left, y + 11, text, 2, selected ? Ink : White);
    }

    public static void Cursor(PixelSurface f, (int X, int Y)? pointer)
    {
        if (pointer is not { } p) return;
        f.Rect(p.X - 8, p.Y - 1, 17, 3, 0x15100a);
        f.Rect(p.X - 1, p.Y - 8, 3, 17, 0x15100a);
        f.Rect(p.X - 7, p.Y, 15, 1, White);
        f.Rect(p.X, p.Y - 7, 1, 15, White);
    }
}
