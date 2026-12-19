using Avalonia.Input;
using DTC.Core.Gaming;
using static Disabuse.Factory;

namespace Disabuse;

internal sealed class StartMenu(Difficulty selection, Action importSounds)
{
    private const int Orange = 0xff9c47, White = 0xfff4db;
    private static readonly int Left = Width / 32;
    private static readonly int Right = Width * 17 / 32;
    private static readonly int Middle = Right - (Width == StandardWidth ? 84 : 108);
    private static readonly int Row = Width == StandardWidth ? 310 : 326;
    private static readonly int StartY = Width == StandardWidth ? 374 : 390;
    private const int Pitch = 32;
    private enum Target { None, Previous, Next, Start, Training, Sounds }
    private static readonly (Target Target, string Label)[] Rows =
        [(Target.Start, "START GAME"), (Target.Training, "TRAINING"), (Target.Sounds, "ORIGINAL SOUNDS")];
    private int m_row;
    private (int X, int Y)? m_pointer;
    public Difficulty Selected { get; private set; } = selection;
    public bool Training => Rows[m_row].Target == Target.Training;
    public bool Active { get; private set; }
    public void Activate() => Active = true;
    public string Message { get; set; }

    private static Target Hit(int x, int y)
    {
        if (Math.Abs(y - Row) <= 22 && x >= 2 * Middle - Right && x <= Right)
            return x < Middle ? Target.Previous : Target.Next;
        int top = y - StartY + Pitch / 2;
        if (x >= Left - 6 && x < Left + 334 && top >= 0 && top < Rows.Length * Pitch) return Rows[top / Pitch].Target;
        return Target.None;
    }

    public bool Pointer(int x, int y, bool click)
    {
        m_pointer = (x, y);
        var target = Hit(x, y);
        Select(target);
        return click && Choose(target);
    }

    private void Select(Target target)
    {
        int row = Array.FindIndex(Rows, r => r.Target == target);
        if (row >= 0) m_row = row;
    }

    public bool KeyDown(Key key)
    {
        m_pointer = null;
        if (key is Key.Up or Key.Down or Key.W or Key.S)
        {
            m_row = (m_row + (key is Key.Up or Key.W ? Rows.Length - 1 : 1)) % Rows.Length;
            Active = true;
            Message = null;
            return false;
        }
        return Choose(key switch
        {
            Key.Left or Key.A => Target.Previous,
            Key.Right or Key.D => Target.Next,
            Key.Enter or Key.Space => Rows[m_row].Target,
            _ => Target.None
        });
    }

    private bool Choose(Target target)
    {
        Active = true;
        Message = null;
        Select(target);
        if (target is Target.Start or Target.Training) return true;
        if (target == Target.Sounds) importSounds();
        if (target is Target.Previous or Target.Next)
            Selected = (Difficulty)(((int)Selected + (target == Target.Next ? 1 : 2)) % 3);
        return false;
    }

    public void Draw(PixelSurface f)
    {
        var hover = m_pointer is { } p ? Hit(p.X, p.Y) : Target.None;
        int edge = 2 * Middle - Right;
        int bottom = StartY + Rows.Length * Pitch - 8;
        for (int y = Row - 30; y < bottom; y++)
        for (int x = 0; x < Right + 36; x++)
        {
            int fade = Math.Min(Math.Min(y - Row + 30, bottom - y), Right + 36 - x);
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
        string hint = Rows[m_row].Target == Target.Sounds ? "IMPORT FROM YOUR OWN ABUSE CD OR ISO" : Selected switch
        {
            Difficulty.Easy => "TAKE HALF DAMAGE / WALLS GLINT",
            Difficulty.Hard => "MORE DAMAGE / FASTER ENEMY FIRE",
            _ => "STANDARD DAMAGE / NO WALL HINTS"
        };
        f.Text(Left, (Row + StartY) / 2 - 6, Message ?? hint, 2, 0xd1d2cf);
        Arrow(Left + 7, StartY + m_row * Pitch, 1, Target.None);
        for (int i = 0; i < Rows.Length; i++)
            f.Text(Left + 28, StartY + i * Pitch - 10, Rows[i].Label, 4, i == m_row ? Orange : White);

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
                f.Rect(x + direction * (4 - i * 2), y - i * 2, 2, i * 4 + 2, target != Target.None && hover == target ? White : Orange);
        }
    }
}
