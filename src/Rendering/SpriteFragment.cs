namespace Disabuse;

/// <summary>
/// Cut the visible pixels of the impact frame into roughly equal masses.
/// The lit and unlit versions use the same cut so cooling fragments stay aligned.
/// </summary>
internal sealed class SpriteFragment
{
    // Count original pixels before doubling. This gives two pieces per limb
    // and four for the much larger body.
    private const int MaxPixels = 42;
    public int OffsetX { get; }
    public int OffsetY { get; }
    public Sprite[] Frames { get; }
    public Sprite[] Effect { get; }

    private SpriteFragment(Sprite source, Sprite effect, (int X, int Y)[] cells, bool flip = false)
    {
        int left = cells.Min(p => p.X), top = cells.Min(p => p.Y);
        int width = cells.Max(p => p.X) - left + 2, height = cells.Max(p => p.Y) - top + 2;
        OffsetX = left + (width - source.Width) / 2;
        OffsetY = top + height - source.Height;

        Sprite[] Cut(Sprite image)
        {
            var pixels = new int[width * height];
            foreach (var (x, y) in cells)
            {
                int colour = image.Pixel(x * image.Width / source.Width, y * image.Height / source.Height);
                if (colour == 0) colour = source.Pixel(x, y);
                int i = (y - top) * width + (flip ? width - 2 - (x - left) : x - left);
                pixels[i] = pixels[i + 1] = pixels[i + width] = pixels[i + width + 1] = colour;
            }
            return Sprite.QuarterTurns(width, height, pixels);
        }

        Frames = Cut(source);
        if (effect != null) Effect = Cut(effect);
    }

    // Read in screen order so a mirrored limb rotates around its own centre.
    public static SpriteFragment CutEdge(Sprite source, bool flip, int start, int end)
    {
        var cells = new List<(int X, int Y)>();
        for (int y = 0; y < source.Height; y += 2)
        for (int x = start; x < end; x += 2)
            if (source.Opaque(x, y)) cells.Add((x, y));
        return new SpriteFragment(source, null, cells.ToArray(), flip);
    }

    public static List<SpriteFragment> Split(Sprite source, Sprite effect, int maxPixels = MaxPixels, bool metal = false)
    {
        var pixels = new List<(int X, int Y)>();
        for (int y = 0; y < source.Height; y += 2)
        for (int x = 0; x < source.Width; x += 2)
            if (source.Opaque(x, y)) pixels.Add((x, y));

        var pieces = new List<SpriteFragment>();
        void Divide((int X, int Y)[] cells)
        {
            if (cells.Length <= maxPixels)
            {
                pieces.Add(new SpriteFragment(source, effect, cells));
                return;
            }

            int width = cells.Max(p => p.X) - cells.Min(p => p.X);
            int height = cells.Max(p => p.Y) - cells.Min(p => p.Y);
            // Stagger the angle between neighbouring plates. A shallow kink
            // gives the torn edges a few teeth at the original pixel scale.
            int slope = 1;
            if (metal) slope = (pieces.Count + cells.Length) % 2 == 0 ? 3 : -4;
            int Order((int X, int Y) p)
            {
                var (along, across) = width >= height ? (p.X, p.Y) : (p.Y, -p.X);
                int tooth = metal ? Math.Abs((across & 14) - 8) * 2 : 0;
                return 5 * along + slope * across + tooth;
            }
            Array.Sort(cells, (a, b) => Order(a).CompareTo(Order(b)));
            int middle = cells.Length / 2;
            Divide(cells[..middle]);
            Divide(cells[middle..]);
        }

        Divide(pixels.ToArray());
        return pieces;
    }
}
