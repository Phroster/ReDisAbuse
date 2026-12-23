using System.Runtime.InteropServices;
using DTC.Core.Gaming;
using SkiaSharp;
using static Disabuse.Factory;

namespace Disabuse;

internal static class MenuImages
{
    public static int Title(int[] pixels, float scale)
    {
        using var stream = typeof(TitleScreen).Assembly.GetManifestResourceStream("Disabuse.Title.png");
        using var art = SKBitmap.Decode(stream);
        using var bitmap = new SKBitmap(Width, Height, SKColorType.Bgra8888, SKAlphaType.Opaque);
        using var canvas = new SKCanvas(bitmap);
        canvas.Clear(SKColors.Black);
        int offset = (Height - (int)Math.Round(art.Height * scale)) / 2;
        canvas.Translate(0, offset);
        canvas.Scale(scale);
        using var paint = new SKPaint { FilterQuality = SKFilterQuality.High, IsAntialias = true };
        canvas.DrawBitmap(art, 0, 0, paint);
        paint.Color = new SKColor(197, 207, 214);
        paint.TextSize = 25;
        const string caption = "YOU WERE NEVER IN CONTROL.";
        const float tracking = 6;
        float x = 484 - (paint.MeasureText(caption) + (caption.Length - 1) * tracking) / 2;
        foreach (char c in caption)
        {
            canvas.DrawText(c.ToString(), x, 550, paint);
            x += paint.MeasureText(c.ToString()) + tracking;
        }
        Marshal.Copy(bitmap.GetPixels(), pixels, 0, pixels.Length);
        return offset;
    }

    public static PixelSurface Coffee()
    {
        using var stream = typeof(AboutPanel).Assembly.GetManifestResourceStream("Disabuse.Assets.Coffee.png");
        using var code = SKBitmap.Decode(stream);
        var image = new PixelSurface(code.Width, code.Height);
        for (int y = 0; y < code.Height; y++)
        for (int x = 0; x < code.Width; x++)
            image.Pixels[y * image.Width + x] = (int)(uint)code.GetPixel(x, y);
        return image;
    }
}
