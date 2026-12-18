using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// A palette image expanded once to double size. Transparent pixels have a zero alpha byte.
/// </summary>
internal sealed class Sprite
{
    private readonly int[] m_pixels;
    public int Width { get; }
    public int Height { get; }
    public int Anchor { get; }
    public bool HasTransparency { get; }

    public Sprite Alternate { get; }

    public Sprite(BinaryReader reader, int[] palette, int[] tint = null)
    {
        Width = reader.ReadUInt16() * 2;
        Height = reader.ReadUInt16() * 2;
        Anchor = reader.ReadByte() * 2;
        m_pixels = new int[Width * Height];
        var alternate = tint == null ? null : new int[m_pixels.Length];
        for (int row = 0; row < Height; row += 2)
        for (int col = 0; col < Width; col += 2)
        {
            int index = row * Width + col;
            int colour = reader.ReadByte();
            if (alternate != null)
            {
                alternate[index] = alternate[index + 1] = tint[colour];
                alternate[index + Width] = alternate[index + Width + 1] = tint[colour];
            }
            int pixel = palette[colour];
            if (pixel == 0) HasTransparency = true;
            m_pixels[index] = m_pixels[index + 1] = pixel;
            m_pixels[index + Width] = m_pixels[index + Width + 1] = pixel;
        }
        if (alternate != null) Alternate = new Sprite(Width, Height, alternate, Anchor);
    }

    internal Sprite(int width, int height, int[] pixels, int? anchor = null, Sprite alternate = null)
    {
        Width = width;
        Height = height;
        Anchor = anchor ?? width / 2;
        m_pixels = pixels;
        Alternate = alternate;
        HasTransparency = pixels.Contains(0);
    }

    public int Pixel(int x, int y) => m_pixels[y * Width + x];
    public int[] CopyPixels() => (int[])m_pixels.Clone();
    public bool Opaque(int x, int y) => Pixel(x, y) != 0;

    public Sprite Recolour(Func<int, int> map)
    {
        var pixels = new int[m_pixels.Length];
        for (int i = 0; i < pixels.Length; i++)
            if (m_pixels[i] != 0) pixels[i] = map(m_pixels[i]);
        return new Sprite(Width, Height, pixels, Anchor);
    }

    // Keep the doubled pixel grid intact as small fragments tumble.
    public static Sprite[] QuarterTurns(int width, int height, int[] pixels)
    {
        var frames = new Sprite[4];
        frames[0] = new Sprite(width, height, pixels);
        for (int i = 1; i < frames.Length; i++)
        {
            var rotated = new int[pixels.Length];
            for (int y = 0; y < height; y++)
            for (int x = 0; x < width; x++)
                rotated[x * height + height - 1 - y] = pixels[y * width + x];
            (width, height) = (height, width);
            frames[i] = new Sprite(width, height, rotated);
            pixels = rotated;
        }
        return frames;
    }

    public void Draw(PixelSurface target, int x, int y, bool flip = false, int sourceX = 0, int length = int.MaxValue,
        int opacity = 255)
    {
        int start = Math.Max(0, -x);
        int cropWidth = Math.Min(Width - sourceX, length);
        int end = Math.Min(cropWidth, target.Width - x);
        if (end <= start) return;
        int bottom = Math.Min(Height, target.Height - y);
        for (int row = Math.Max(0, -y); row < bottom; row++)
        {
            int dest = (row + y) * target.Width + x;
            int source = row * Width + sourceX;
            for (int col = start; col < end; col++)
            {
                int pixel = m_pixels[source + (flip ? cropWidth - 1 - col : col)];
                if (pixel == 0) continue;
                ref int destination = ref target.Pixels[dest + col];
                destination = opacity == 255 ? pixel : PixelSurface.Blend(destination, pixel, opacity);
            }
        }
    }

    public void DrawFigure(PixelSurface target, int x, int top, bool flip, int trim = 0) =>
        Draw(target, x - (flip ? Width - Anchor : Anchor - trim), top, flip, trim, Width - trim);
}
