using static Disabuse.LightSource;

namespace Disabuse;

/// <summary>
/// Estimate how much ambient light is blocked near a surface. The map and
/// the moving outlines share the world-aligned, four-pixel lighting grid.
/// </summary>
internal sealed class AmbientOcclusion
{
    private const int Border = 4, Rows = LevelLighting.Rows;
    private static readonly int Columns = LevelLighting.Columns;
    private static readonly int Pitch = Columns + 2 * Border;
    private static readonly int Size = Pitch * (Rows + 2 * Border);
    private const float Limit = 0.40f;
    private readonly LevelMap m_map;
    private readonly Dictionary<int, Sprite> m_tiles;
    private readonly int m_stride;
    private readonly byte[] m_walls;
    private readonly byte[] m_fixtures = new byte[Size];
    private readonly byte[] m_blurred = new byte[Size];
    private readonly byte[] m_work = new byte[Size];
    private readonly float[] m_amount = new float[Columns * Rows];
    private bool m_hasFixtures;
    public int Left { get; private set; }
    public int Top { get; private set; }

    public AmbientOcclusion(LevelMap map, Dictionary<int, Sprite> tiles)
    {
        m_map = map;
        m_tiles = tiles;
        m_stride = map.Width / Step + 2;
        int rows = map.Height / Step + 2;
        var solid = new byte[m_stride * rows];
        for (int j = 0; j < rows; j++)
        for (int i = 0; i < m_stride; i++)
            if (map.Solid(i * Step, j * Step)) solid[j * m_stride + i] = 255;

        // Count nearby solid cells, weighted towards the junction. Only the
        // recessed wall receives this shadow, never the distant skyline.
        m_walls = new byte[solid.Length];
        Blur(solid, m_walls, new byte[solid.Length], m_stride, 3);
        for (int y = 0; y < map.Height; y += Step)
        for (int x = 0; x < map.Width; x += Step)
        {
            int k = y / Step * m_stride + x / Step;
            if (solid[k] != 0) m_walls[k] = 0;
            else if (m_walls[k] != 0 && WindowPane(x, y)) m_walls[k] = 0;
        }
    }

    private bool WindowPane(int x, int y)
    {
        var tile = m_tiles[m_map.Foreground[y / LevelMap.TileHeight][x / LevelMap.TileWidth]];
        return !tile.Opaque(x % LevelMap.TileWidth, y % LevelMap.TileHeight);
    }

    // Reject whole highlights before testing individual pane pixels.
    public bool HasGlass(int left, int top, int right, int bottom)
    {
        for (int j = top / LevelMap.TileHeight; j * LevelMap.TileHeight < bottom; j++)
        for (int i = left / LevelMap.TileWidth; i * LevelMap.TileWidth < right; i++)
            if (m_tiles[m_map.Foreground[j][i]].HasTransparency) return true;
        return false;
    }

    public bool ExposedGlass(int x, int y)
    {
        if (m_hasFixtures && m_fixtures[(y / Step + Border) * Pitch + x / Step + Border] != 0) return false;
        return WindowPane(Left + x, Top + y);
    }

    public void Begin(int cameraX, int cameraY)
    {
        Left = cameraX / Step * Step;
        Top = cameraY / Step * Step;
        m_hasFixtures = false;
    }

    public void AddFixture(Sprite sprite, int left, int top)
    {
        // Include a border outside the camera so the blur does not pop at the edges.
        int x = left - Left + Border * Step, y = top - Top + Border * Step;
        int right = x + sprite.Width;
        if (right <= 0 || x >= Pitch * Step || y + sprite.Height <= 0 || y >= Size / Pitch * Step) return;
        if (!m_hasFixtures) Array.Clear(m_fixtures);
        m_hasFixtures = true;
        for (int j = Math.Max(0, (y + Step - 1) / Step); j * Step < y + sprite.Height && j < Size / Pitch; j++)
        for (int i = Math.Max(0, (x + Step - 1) / Step); i * Step < right && i < Pitch; i++)
            if (sprite.Opaque(i * Step - x, j * Step - y)) m_fixtures[j * Pitch + i] = 255;
    }

    public void Resolve()
    {
        if (m_hasFixtures) Blur(m_fixtures, m_blurred, m_work, Pitch, 2);
        for (int j = 0; j < Rows; j++)
        {
            int wall = (Top / Step + j) * m_stride + Left / Step;
            int fixture = (j + Border) * Pitch + Border;
            for (int i = 0; i < Columns; i++)
            {
                int blocked = m_walls[wall + i];
                if (m_hasFixtures)
                    blocked = m_fixtures[fixture + i] != 0 ? 0 : blocked + m_blurred[fixture + i];
                // A flat edge fills just under half the kernel. Cap tighter corners.
                m_amount[j * Columns + i] = Limit * Math.Min(1, blocked / 108f);
            }
        }
    }

    public void Attachment(int x, int y, int radius, int height, int alpha)
    {
        float u = (x - Left) / (float)Step, v = (y + 4 - Top) / (float)Step;
        float rx = (radius + 16f) / Step, ry = (height + 16f) / Step;
        for (int j = Math.Max(0, (int)(v - ry)); j <= v + ry && j < Rows; j++)
        for (int i = Math.Max(0, (int)(u - rx)); i <= u + rx && i < Columns; i++)
        {
            float dx = (i - u) / rx, dy = (j - v) / ry;
            float weight = Math.Clamp(2 * (1 - dx * dx - dy * dy), 0, 1);
            int k = j * Columns + i;
            m_amount[k] = Math.Max(m_amount[k], Limit * weight * alpha / 255);
        }
    }

    public void Contact(int x, int y, float slope)
    {
        float u = (x - Left) / (float)Step, v = (y - Top) / (float)Step;
        for (int i = Math.Max(0, (int)u - 6); i <= u + 6 && i < Columns; i++)
        {
            float floor = v + (i - u) * slope;
            float dx = (i - u) / 6;
            for (int j = Math.Max(0, (int)floor - 2); j <= floor + 2 && j < Rows; j++)
            {
                float dy = (j - floor) / 2;
                float weight = Math.Max(0, 1 - dx * dx - dy * dy);
                int k = j * Columns + i;
                m_amount[k] = Math.Max(m_amount[k], Limit * weight * weight);
            }
        }
    }

    public float Transmission(int index) => 1 - m_amount[index];

    // Two separable box passes give a soft triangular falloff.
    private static void Blur(byte[] source, byte[] result, byte[] work, int width, int radius)
    {
        int height = source.Length / width;
        for (int pass = 0; pass < 2; pass++)
        {
            Horizontal(pass == 0 ? source : result, work, width, height, radius);
            Horizontal(work, result, height, width, radius);
        }
    }

    private static void Horizontal(byte[] source, byte[] transposed, int width, int height, int radius)
    {
        for (int j = 0; j < height; j++)
        {
            int row = j * width, sum = 0;
            for (int i = -radius; i < width; i++)
            {
                if (i + radius < width) sum += source[row + i + radius];
                if (i > radius) sum -= source[row + i - radius - 1];
                if (i >= 0) transposed[i * height + j] = (byte)((sum + radius) / (2 * radius + 1));
            }
        }
    }
}
