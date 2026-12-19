using Avalonia.Input;
using DTC.Core.Gaming;
using static Disabuse.Factory;

namespace Disabuse;

internal sealed class StartMenu(Difficulty selection)
{
    private const int Orange = 0xff9c47, White = 0xfff4db;
    private static readonly int Left = Width / 32;
    private static readonly int Right = Width * 17 / 32;
    private static readonly int Middle = Right - (Width == StandardWidth ? 84 : 108);
    private static readonly int Row = Width == StandardWidth ? 310 : 326;
    private static readonly int StartY = Width == StandardWidth ? 384 : 417;
    private enum Target { None, Previous, Next, Start }
    private (int X, int Y)? m_pointer;
    public Difficulty Selected { get; private set; } = selection;
    public bool Active { get; private set; }
    public void Activate() => Active = true;
    public string Message { get; set; }

    private static Target Hit(int x, int y)
    {
        if (Math.Abs(y - Row) <= 22 && x >= 2 * Middle - Right && x <= Right)
            return x < Middle ? Target.Previous : Target.Next;
        if (Math.Abs(y - StartY) <= 23 && x >= Left - 6 && x < Left + 234) return Target.Start;
        return Target.None;
    }

    public bool Pointer(int x, int y, bool click)
    {
        m_pointer = (x, y);
        if (!click) return false;
        return Choose(Hit(x, y));
    }

    public bool KeyDown(Key key)
    {
        m_pointer = null;
        return Choose(key switch
        {
            Key.Left or Key.A => Target.Previous,
            Key.Right or Key.D => Target.Next,
            Key.Enter or Key.Space => Target.Start,
            _ => Target.None
        });
    }

    private bool Choose(Target target)
    {
        Active = true;
        Message = null;
        if (target == Target.Start) return true;
        if (target is Target.Previous or Target.Next)
            Selected = (Difficulty)(((int)Selected + (target == Target.Next ? 1 : 2)) % 3);
        return false;
    }

    public void Draw(PixelSurface f)
    {
        var hover = m_pointer is { } p ? Hit(p.X, p.Y) : Target.None;
        int edge = 2 * Middle - Right;
        for (int y = Row - 30; y < StartY + 30; y++)
        for (int x = 0; x < Right + 36; x++)
        {
            int fade = Math.Min(Math.Min(y - Row + 30, StartY + 30 - y), Right + 36 - x);
            ref int pixel = ref f.Pixels[y * Width + x];
            pixel = PixelSurface.Blend(pixel, 0x060709, Math.Min(182, fade * 8));
        }

        f.Text(Left, Row - 7, "DIFFICULTY", Width == StandardWidth ? 2 : 3, 0xbac4c9);
        f.Rect(edge, Row - 20, Right - edge, 1, 0x875135);
        f.Rect(edge, Row + 20, Right - edge, 1, 0x875135);
        string label = Selected switch { Difficulty.Easy => "EASY", Difficulty.Hard => "HARD", _ => "NORMAL" };
        f.Text(Middle - PixelFont.Default.MeasureText(label, 4).Width / 2, Row - 10, label, 4, White);
        Arrow(edge + 18, Row, -1, Target.Previous);
        Arrow(Right - 18, Row, 1, Target.Next);
        string hint = Selected switch
        {
            Difficulty.Easy => "TAKE HALF DAMAGE / WALLS GLINT",
            Difficulty.Hard => "MORE DAMAGE / FASTER ENEMY FIRE",
            _ => "STANDARD DAMAGE / NO WALL HINTS"
        };
        f.Text(Left, (Row + StartY) / 2 - 6, Message ?? hint, 2, 0xd1d2cf);
        Arrow(Left + 7, StartY, 1, Target.Start);
        f.Text(Left + 28, StartY - 10, "START GAME", 4, hover == Target.Start ? White : Orange);

        if (m_pointer is { } cursor)
        {
            int x = cursor.X, y = cursor.Y;
            f.Rect(x - 8, y - 1, 17, 3, 0x15100a);
            f.Rect(x - 1, y - 8, 3, 17, 0x15100a);
            f.Rect(x - 7, y, 15, 1, White);
            f.Rect(x, y - 7, 1, 15, White);
        }

        void Arrow(int x, int y, int direction, Target target)
        {
            for (int i = 0; i < 6; i++)
                f.Rect(x + direction * (4 - i * 2), y - i * 2, 2, i * 4 + 2, hover == target ? White : Orange);
        }
    }
}
