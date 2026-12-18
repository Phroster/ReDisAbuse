using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// While a pose is held, keep its feet still and taper the correction up the legs.
/// Use the same shift for the lit silhouette and for hit detection.
/// </summary>
internal readonly record struct FootPlant(int Offset, int Depth, bool Ceiling = false)
{
    private int Shift(int distance) =>
        (int)MathF.Round(Offset * Math.Min(1, (Depth - distance) / (Depth - 6f)));

    public int AtRow(int row, int height)
    {
        int distance = Ceiling ? row : height - 1 - row;
        return (uint)distance < Depth ? Shift(distance) : 0;
    }

    public void Apply(PixelSurface figure, int height)
    {
        if (Offset == 0) return;
        for (int h = 0; h < Depth; h++)
        {
            int dx = Shift(h);
            if (dx == 0) break;
            int y = ActorLighting.Feet - (Ceiling ? height - h : 1 + h);
            var row = figure.Pixels.AsSpan(y * figure.Width, figure.Width);
            if (dx > 0) row[..^dx].CopyTo(row[dx..]);
            else row[(-dx)..].CopyTo(row);
        }
    }
}
