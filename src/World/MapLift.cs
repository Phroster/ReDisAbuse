using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// The first two sensor links of a small lift mark its stops in the shaft.
/// </summary>
internal sealed class MapLift(MapObject placement)
{
    private const int Speed = 4;
    private readonly int m_top = Math.Min(Map.Linked(placement).Y, Map.Linked(placement, 1).Y);
    private readonly int m_bottom = Math.Max(Map.Linked(placement).Y, Map.Linked(placement, 1).Y);
    private int m_destination = placement.Y;

    // Stops use the sprite's bottom anchor. The walkable deck is 24 pixels above it.
    public int Bottom { get; private set; } = placement.Y;
    public bool AtBottom => Bottom == m_bottom;
    public int X => placement.X + LevelMap.TileWidth / 2;
    public int Y => Bottom - 24;
    public int DeltaY { get; private set; }
    public Sprite Platform { get; } = Get("lift");
    public int Left => X - LevelMap.TileWidth / 2 - Platform.Anchor;
    public int Top => Bottom + 2 - Platform.Height;

    public bool Overlaps(int x, int y, int rx, int ry) =>
        x + rx >= Left && x - rx < Left + Platform.Width && y + ry >= Top && y - ry < Top + Platform.Height;

    // Fixed floor fittings must clear the whole shaft, even with the lift at the other stop.
    public bool Sweeps(int x, int y, int rx = 0, int ry = 0) =>
        x + rx >= Left && x - rx < Left + Platform.Width &&
        y + ry >= m_top + 2 - Platform.Height && y - ry < m_bottom + 2;

    public bool Covers(int x, int y) =>
        (uint)(x - Left) < Platform.Width && (uint)(y - Top) < Platform.Height && Platform.Opaque(x - Left, y - Top);

    // The deck is one tile wide. Both sides flare out at 45 degrees to
    // the full sprite width. Test the light ray against all four edges.
    public float Transmission(int lightX, int lightY, int x, int y)
    {
        int top = Top, height = Platform.Height;
        int ax = lightX - X, ay = lightY - top, bx = x - X, by = y - top;
        const int softness = 5;
        const int halfDeck = LevelMap.TileWidth / 2;
        int depth = Math.Min(Math.Max(ay, by), height - Math.Min(ay, by));
        if (depth <= -softness) return 1;

        int lightLeft = halfDeck + ay + ax, lightRight = halfDeck + ay - ax;
        int sampleLeft = halfDeck + by + bx, sampleRight = halfDeck + by - bx;
        int bevel = Math.Min(Math.Max(lightLeft, sampleLeft), Math.Max(lightRight, sampleRight));
        float overlap = Math.Min(depth, bevel * 0.7071f);
        if (overlap <= -softness) return 1;

        // A point on the metal receives light from its exposed faces.
        // The broad tread catches more light than the thin underside.
        if (Covers(x, y))
        {
            static float Face(int distance, int inset, int reach) =>
                Math.Clamp((distance + 3) / 10f, 0, 1) * Math.Clamp(1 - inset / (float)reach, 0, 1);
            float upper = Face(-ay, by, 19);
            float lower = Face(ay - height, height - by, 10);
            float left = Face(-lightLeft, sampleLeft, 13);
            float right = Face(-lightRight, sampleRight, 13);
            return Math.Max(Math.Max(left, right), Math.Max(upper, lower));
        }

        // A diagonal ray can still miss a corner. Project the two horizontal
        // edges onto the ray normal to find the last separating axis.
        int nx = ay - by, ny = bx - ax;
        if (nx != 0 || ny != 0)
        {
            int ray = nx * ax + ny * ay;
            int deck = Math.Abs(nx) * halfDeck, baseWidth = Math.Abs(nx) * (Platform.Width / 2);
            int low = Math.Min(-deck, ny * height - baseWidth);
            int high = Math.Max(deck, ny * height + baseWidth);
            int margin = Math.Min(ray - low, high - ray);
            overlap = Math.Min(overlap, margin / MathF.Sqrt(nx * nx + ny * ny));
        }

        return Math.Clamp((3 - overlap) / (3 + softness), 0, 1);
    }

    public bool Over(double x) => Math.Abs(x - X) <= 29;
    public bool Under(double x, double y) => Over(x) && Math.Abs(y - Y) < 1;

    internal void Save(BinaryWriter writer)
    {
        writer.Write(Bottom);
        writer.Write(m_destination);
    }

    internal void Load(BinaryReader reader)
    {
        Bottom = reader.ReadInt32();
        m_destination = reader.ReadInt32();
    }

    public void Move(Factory game, bool start)
    {
        DeltaY = 0;
        if (game.Level.Number >= 2 && placement.Links.Length > 2 && !game.Devices.Enabled(Map.Linked(placement, 2))) return;
        // Call an empty car from the landing at the opposite end of the shaft.
        bool called = game.Level.Number >= 2 && m_destination == Bottom &&
                      Map.Linked(placement, Map.Linked(placement).Y == Bottom ? 1 : 0).Senses(game.X, game.Y);
        if ((start || called) && m_destination == Bottom)
        {
            m_destination = Bottom == m_top ? m_bottom : m_top;
            // Each shaft has a motor recording matching its full travel time in ticks.
            int ticks = (m_bottom - m_top + Speed - 1) / Speed;
            game.Play("lift" + ticks, 0.62f, X);
        }
        DeltaY = Math.Clamp(m_destination - Bottom, -Speed, Speed);
        Bottom += DeltaY;
        if (DeltaY != 0 && Bottom == m_destination && Math.Abs(game.Y - Y) < Factory.Height / 2)
            game.Play("liftstop", 0.59f, X);
    }
}
