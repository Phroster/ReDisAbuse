using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class TrapDoor(MapObject item)
{
    private static readonly Sprite[] End = Sequence("tdor", 1, 7);
    private static readonly Sprite[] Middle = Sequence("cdor", 1, 7);
    public MapObject Trigger { get; } = Map.Linked(item);
    private readonly Sprite[] m_frames = item.Kind == "TRAP_DOOR2" ? End : Middle;
    internal int Frame { get; set; } = item.State == 2 ? 6 : 0;

    private Sprite Image => m_frames[Frame];
    private bool Flip => item.Direction < 0;
    private int Left => item.X - (Flip ? Image.Width - Image.Anchor : Image.Anchor);
    private int Top => item.Y + 2 - Image.Height;

    public bool Contains(int x, int y)
    {
        // Both sets of frames lose their collision polygon on the fifth picture.
        if (Frame >= 4 || y > item.Y || y < item.Y - 26) return false;
        int inset = Frame == 0 && m_frames == End ? 6 : 4;
        return y >= Top + inset && x >= Left && x < Left + Image.Width;
    }

    public void Update(Factory game, int age)
    {
        int before = Frame, last = m_frames.Length - 1;
        Animate(game, age);
        // The first step away from fully shut or fully open. A restored checkpoint jumps past it.
        if (before == 0 && Frame == 1 || before == last && Frame == last - 1)
            game.PlayOriginal("door", item.X, item.Y, 70 / 127f);
    }

    private void Animate(Factory game, int age)
    {
        if (Trigger.Kind == "GATE_NOT")
        {
            if (game.Tick % 4 == 0) Frame = Math.Clamp(Frame + (age < 0 ? -1 : 1), 0, m_frames.Length - 1);
            return;
        }
        if (age < 0) return;
        Frame = Math.Min(age / 4, m_frames.Length - 1);
    }

    public void Draw(PixelSurface frame, int x, int y, AmbientOcclusion occlusion)
    {
        occlusion.AddFixture(Image, Left, Top);
        Image.Draw(frame, Left - x, Top - y, Flip);
    }
}
