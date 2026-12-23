namespace Disabuse;

/// <summary>
/// Tile and object coordinates are expressed in doubled screen pixels.
/// Foreground tiles without a boundary are scenery, even when fully opaque.
/// </summary>
internal sealed class LevelMap
{
    public const int TileWidth = 60, TileHeight = 30;
    public int Number { get; set; }
    public int[][] Foreground { get; init; }
    public int[][] Background { get; init; }
    public int[] Scroll { get; init; }
    public Dictionary<int, int[]> Bounds { get; init; }
    public MapObject[] Objects { get; init; }
    public int Ambient { get; init; }
    public MapLight[] Lights { get; init; }
    public int Width => Foreground[0].Length * TileWidth;
    public int Height => Foreground.Length * TileHeight;
    private bool[][] m_masks;

    public void BuildCollision()
    {
        m_masks = new bool[Bounds.Keys.Max() + 1][];
        foreach (var (id, vertices) in Bounds)
        {
            if (vertices.Length == 0) continue;
            var mask = m_masks[id] = new bool[TileWidth * TileHeight];
            // Scan convert the original closed polygons once, including ramps and
            // the two-pixel inset on the walkable side of metal floor panels.
            for (int row = 0; row < TileHeight; row++)
            {
                double y = (row + 0.5) * 14 / TileHeight;
                for (int i = 2; i < vertices.Length; i += 2)
                {
                    int x1 = vertices[i - 2], y1 = vertices[i - 1];
                    int x2 = vertices[i], y2 = vertices[i + 1];
                    if ((y1 > y) == (y2 > y)) continue;
                    double edge = x1 + (x2 - x1) * (y - y1) / (y2 - y1);
                    for (int col = 0; col < TileWidth && (col + 0.5) * 29 / TileWidth < edge; col++)
                        mask[row * TileWidth + col] ^= true;
                }
            }
        }
    }

    public bool Solid(int x, int y)
    {
        if (x < 0 || y < 0 || x >= Width || y >= Height) return true;
        var mask = m_masks[Foreground[y / TileHeight][x / TileWidth]];
        return mask != null && mask[y % TileHeight * TileWidth + x % TileWidth];
    }

    public bool Fits(int x, int feet)
    {
        for (int y = feet - 48; y < feet; y += 12)
            if (Solid(x - 8, y) || Solid(x + 8, y)) return false;
        return !Solid(x - 8, feet - 1) && !Solid(x + 8, feet - 1);
    }

    public int FloorBelow(int x, int y)
    {
        while (y < Height && !Solid(x, y)) y++;
        return y;
    }

    public MapObject Find(string kind) => Objects.Single(o => o.Kind == kind);
    public MapObject Linked(MapObject source, int index = 0) => Objects[source.Links[index] - 1];
}
