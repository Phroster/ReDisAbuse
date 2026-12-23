using Avalonia.Input;
using DTC.Core.Gaming;
using static Disabuse.Factory;

namespace Disabuse;

internal sealed class StartMenu(Difficulty selection, Action requestDisc = null)
{
    private const int Orange = 0xff9c47, White = 0xfff4db;
    private static readonly int Left = Width / 32;
    private static readonly int Right = Width * 17 / 32;
    private static readonly int Middle = Right - (Width == StandardWidth ? 84 : 108);
    private static readonly int Row = Width == StandardWidth ? 310 : 326;
    private static readonly int StartY = Width == StandardWidth ? 374 : 398;
    private enum Target { None, Previous, Next, Start, Training, Disc }
    private (int X, int Y)? m_pointer;
    public Difficulty Selected { get; private set; } = selection;
    public bool Training { get; private set; }
    public bool Active { get; private set; }
    public void Activate() => Active = true;
    public string Message { get; set; }

    /// <summary>Without the original disc, asking for it is all the menu can do.</summary>
    public bool Locked => requestDisc != null;

    private Target Hit(int x, int y)
    {
        if (Locked) return x >= Left - 6 && x <= Right && y >= Row - 30 && y < StartY + 70 ? Target.Disc : Target.None;
        if (Math.Abs(y - Row) <= 22 && x >= 2 * Middle - Right && x <= Right)
            return x < Middle ? Target.Previous : Target.Next;
        if (x >= Left - 6 && x < Left + 234)
        {
            if (Math.Abs(y - StartY) < 20) return Target.Start;
            if (Math.Abs(y - StartY - 40) <= 20) return Target.Training;
        }
        return Target.None;
    }

    public bool Pointer(int x, int y, bool click)
    {
        m_pointer = (x, y);
        var target = Hit(x, y);
        if (target is Target.Start or Target.Training) Training = target == Target.Training;
        return click && Choose(target);
    }

    public bool KeyDown(Key key)
    {
        m_pointer = null;
        if (Locked) return Choose(key is Key.Enter or Key.Space ? Target.Disc : Target.None);
        if (key is Key.Up or Key.Down or Key.W or Key.S)
        {
            Training = !Training;
            Active = true;
            Message = null;
            return false;
        }
        return Choose(key switch
        {
            Key.Left or Key.A => Target.Previous,
            Key.Right or Key.D => Target.Next,
            Key.Enter or Key.Space => Training ? Target.Training : Target.Start,
            _ => Target.None
        });
    }

    private bool Choose(Target target)
    {
        Active = true;
        if (Locked)
        {
            if (target == Target.Disc) requestDisc();
            return false;
        }
        Message = null;
        if (target is Target.Start or Target.Training)
        {
            Training = target == Target.Training;
            return true;
        }
        if (target is Target.Previous or Target.Next)
            Selected = (Difficulty)(((int)Selected + (target == Target.Next ? 1 : 2)) % 3);
        return false;
    }

    public void Draw(PixelSurface f)
    {
        var hover = m_pointer is { } p ? Hit(p.X, p.Y) : Target.None;
        int edge = 2 * Middle - Right;
        for (int y = Row - 30; y < StartY + 70; y++)
        for (int x = 0; x < Right + 36; x++)
        {
            int fade = Math.Min(Math.Min(y - Row + 30, StartY + 70 - y), Right + 36 - x);
            ref int pixel = ref f.Pixels[y * Width + x];
            pixel = PixelSurface.Blend(pixel, 0x060709, Math.Min(182, fade * 8));
        }

        if (Locked) DrawDiscPrompt();
        else DrawOptions();

        if (m_pointer is { } cursor)
        {
            int x = cursor.X, y = cursor.Y;
            f.Rect(x - 8, y - 1, 17, 3, 0x15100a);
            f.Rect(x - 1, y - 8, 3, 17, 0x15100a);
            f.Rect(x - 7, y, 15, 1, White);
            f.Rect(x, y - 7, 1, 15, White);
        }

        void DrawDiscPrompt()
        {
            f.Text(Left, Row - 12, "NO DISC / NO GAME", 4, White);
            f.Text(Left, Row + 26, "YOU NEED THE ORIGINAL ABUSE CD", 2, 0xbac4c9);
            f.Text(Left, Row + 44, Message ?? "PICK OR DROP YOUR CD OR ISO", 2, Message == null ? 0xd1d2cf : Orange);
            Arrow(Left + 7, StartY + 20, 1, Target.None);
            f.Text(Left + 28, StartY + 10, "INSERT DISC", 4, Orange);
        }

        void DrawOptions()
        {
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
            Arrow(Left + 7, StartY + (Training ? 40 : 0), 1, Target.None);
            f.Text(Left + 28, StartY - 10, "START GAME", 4, !Training ? Orange : White);
            f.Text(Left + 28, StartY + 30, "TRAINING", 4, Training ? Orange : White);
        }

        void Arrow(int x, int y, int direction, Target target)
        {
            for (int i = 0; i < 6; i++)
                f.Rect(x + direction * (4 - i * 2), y - i * 2, 2, i * 4 + 2, target != Target.None && hover == target ? White : Orange);
        }
    }
}
