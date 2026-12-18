using DTC.Core.Gaming;

namespace Disabuse;

internal static class Lettering
{
    // Five rows per glyph, packed into hexadecimal nibbles.
    private const string Keys = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-/:";
    private static readonly int[] Glyphs =
    [
        0x699f9,0xe9e9e,0x78887,0xe999e,0xf8e8f,0xf8e88,0x78b97,0x99f99,0xe444e,
        0x71196,0x9aca9,0x8888f,0x9ff99,0x9db99,0x69996,0xe9e88,0x699b7,0xe9ea9,
        0x78e1e,0xe4444,0x99996,0x99964,0x99ff9,0x99699,0x99644,0xf124f,
        0x69996,0x4c44e,0xe168f,0xe161e,0x99f11,0xf8e1e,0x68e96,0xf1244,0x69696,0x69716,
        0x00e00,0x11248,0x04040
    ];

    public static void Text(this PixelSurface target, int x, int y, string message, int size, int color, int opacity = 255)
    {
        if (opacity == 0) return;
        foreach (char c in message)
        {
            int index = Keys.IndexOf(c);
            if (index >= 0)
                for (int bit = 0; bit < 20; bit++)
                {
                    if ((Glyphs[index] & (1 << (19 - bit))) == 0) continue;
                    int left = x + bit % 4 * size, top = y + bit / 4 * size;
                    if (opacity == 255)
                    {
                        target.Rect(left, top, size, size, color);
                        continue;
                    }
                    for (int row = Math.Max(0, top); row < Math.Min(target.Height, top + size); row++)
                    for (int col = Math.Max(0, left); col < Math.Min(target.Width, left + size); col++)
                    {
                        ref int pixel = ref target.Pixels[row * target.Width + col];
                        pixel = PixelSurface.Blend(pixel, color, opacity);
                    }
                }
            x += size * 5;
        }
    }
}
