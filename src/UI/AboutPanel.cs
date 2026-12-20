using DTC.Core.Gaming;
using SkiaSharp;
using static Disabuse.Factory;
using static Disabuse.MenuPanel;

namespace Disabuse;

internal static class AboutPanel
{
    private const int PanelWidth = 516, PanelHeight = 234;
    private static readonly int Left = (Width - PanelWidth) / 2 + 28;
    private const int Top = (Height - PanelHeight) / 2;
    private const int BackY = Top + 174;

    // https://buymeacoffee.com/deanthecoder, four pixels per module including the quiet zone.
    private static readonly PixelSurface Coffee = LoadCode();

    private static PixelSurface LoadCode()
    {
        using var stream = typeof(AboutPanel).Assembly.GetManifestResourceStream("Disabuse.Assets.Coffee.png");
        using var code = SKBitmap.Decode(stream);
        var image = new PixelSurface(code.Width, code.Height);
        for (int y = 0; y < code.Height; y++)
        for (int x = 0; x < code.Width; x++)
            image.Pixels[y * image.Width + x] = (int)(uint)code.GetPixel(x, y);
        return image;
    }

    public static bool Back(int x, int y) => x >= Left && x < Left + 112 && y >= BackY && y < BackY + 32;

    public static void Draw(PixelSurface f, (int X, int Y)? pointer)
    {
        MenuPanel.Draw(f, PanelWidth, PanelHeight);
        Heading(f, Left, Top + 32, "THANKS FOR PLAYING", "!");
        f.Text(Left, Top + 73, "I HOPE YOU HAVE AS MUCH FUN", 2, Muted);
        f.Text(Left, Top + 92, "PLAYING DISABUSE AS I HAD", 2, Muted);
        f.Text(Left, Top + 111, "MAKING IT", 2, Muted);
        f.Text(Left, Top + 136, "- DEANTHECODER", 2, Orange);
        Button(f, Left, BackY, 112, "BACK", pointer is not { } p || Back(p.X, p.Y));

        int codeX = Width - Left - Coffee.Width;
        for (int y = 0; y < Coffee.Height; y++)
            Array.Copy(Coffee.Pixels, y * Coffee.Width, f.Pixels, (Top + 28 + y) * Width + codeX, Coffee.Width);
        f.Text(codeX, Top + 191, "BUY ME A COFFEE", 2, White);
        Cursor(f, pointer);
    }
}
