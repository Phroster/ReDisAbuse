using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// One wall or floor section. The map can start it damaged or facing left.
/// </summary>
internal sealed class BreakableSection(MapObject item)
{
    private readonly Sprite[] m_frames = item.Kind == "BLOCK" ? [Get("block")] : Sequence("sect", item.Kind switch
    {
        "HIDDEN_WALL1" => 1,
        "HIDDEN_WALL2" => 4,
        "HIDDEN_WALL3" => 7,
        "HIDDEN_WALL4" => 10,
        "HIDDEN_WALL5" => 13,
        "HIDDEN_WALL_2x2" => 16,
        "HIDDEN_WALL_3WAL" => 19,
        "HIDDEN_WALL_3FLR" => 22,
        _ => throw new ArgumentException(item.Kind)
    }, 3);
    private int m_health = item.Health;

    public int Id => item.Id;
    public bool Block => item.Kind == "BLOCK";
    public bool IsWideWall => item.Kind == "HIDDEN_WALL_3WAL";
    public bool OpensPassage { get; } = Map.Objects.Any(o => o.Kind == "DEATH_SENSOR" && o.Links.Contains(item.Id));
    public MapObject Trigger { get; } = item.Links.Length == 0 ? null : Map.Linked(item);
    public bool Large => item.Kind is "HIDDEN_WALL_2x2" or "HIDDEN_WALL_3WAL" or "HIDDEN_WALL_3FLR";
    public bool Flip => item.Direction < 0;
    public int X => item.X;
    public int Y => item.Y;
    // Mirrored anchors refer to the last source pixel. Snap the occasional
    // one-pixel editor offset to the same grid so shots cannot slip through.
    public int Left
    {
        get
        {
            int left = Flip ? X + 2 - Width + m_frames[0].Anchor : X - m_frames[0].Anchor;
            return (left + LevelMap.TileWidth / 2) / LevelMap.TileWidth * LevelMap.TileWidth;
        }
    }
    public int Top => Y + 2 - Height;
    public int Width => m_frames[0].Width;
    public int Height => m_frames[0].Height;
    public int CollisionHeight => item.Kind == "BLOCK" ? LevelMap.TileHeight : Height;
    // The tread's collision outline starts two source pixels below the back edge.
    public int Surface => Top + (item.Kind is "HIDDEN_WALL4" or "HIDDEN_WALL_3FLR" ? 4 : 0);
    public int CentreX => Left + Width / 2;
    public int CentreY => Top + Height / 2;
    public int BreakAt { get; private set; } = int.MaxValue;
    public bool Broken { get; private set; }
    public Sprite Image => m_frames[Math.Clamp((item.Health - m_health) * 3 / item.Health, item.Frame, m_frames.Length - 1)];
    public FloorFire Fire { get; set; }

    public bool Touches(BreakableSection other) =>
        Left <= other.Left + other.Width && other.Left <= Left + Width &&
        Top <= other.Top + other.Height && other.Top <= Top + Height;

    internal void Save(BinaryWriter writer)
    {
        writer.Write(m_health);
        writer.Write(Broken);
        writer.Write(BreakAt);
    }

    internal void Load(BinaryReader reader)
    {
        m_health = reader.ReadInt32();
        Broken = reader.ReadBoolean();
        BreakAt = reader.ReadInt32();
    }

    public void Damage(int amount, int tick)
    {
        if (Trigger != null || m_health <= 0) return;
        m_health = Math.Max(0, m_health - amount);
        if (m_health == 0) BreakAt = tick + 4;
    }

    public void Break(int tick)
    {
        Broken = true;
        BreakAt = tick;
    }
}
