using DTC.Core.Gaming;
using static Disabuse.Factory;
using static Disabuse.MenuPanel;

namespace Disabuse;

internal sealed class StartMenu(Difficulty selection, Action requestDisc = null)
{
    private static readonly int Left = Width / 32;
    private static readonly int Right = Width * 17 / 32;
    private static readonly int Middle = Right - (Width == StandardWidth ? 94 : 108);
    private static readonly int Row = Width == StandardWidth ? 310 : 326;
    private static readonly int StartY = Width == StandardWidth ? 374 : 398;
    private const int AboutWidth = 94;
    private static readonly int AboutX = Width - Left - AboutWidth, AboutY = StartY + 24;
    private enum Target { None, Previous, Next, Start, Training, About, Disc }
    private Target m_choice = Target.Start;
    private (int X, int Y)? m_pointer;
    public Difficulty Selected { get; private set; } = selection;
    public bool Training => m_choice == Target.Training;
    public bool ShowingAbout { get; private set; }
    public bool Active { get; private set; }
    public void Activate() => Active = true;
    /// <summary>The player pressed something, so the menu should click.</summary>
    public event Action Pressed;
    public string Message { get; set; }

    /// <summary>Without the original disc, asking for it is all the menu can do.</summary>
    public bool Locked => requestDisc != null;

    private Target Hit(int x, int y)
    {
        if (Locked) return x >= Left - 6 && x <= Right && y >= Row - 30 && y < StartY + 70 ? Target.Disc : Target.None;
        if (x >= AboutX && x < AboutX + AboutWidth && y >= AboutY && y < AboutY + 32) return Target.About;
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
        if (ShowingAbout)
        {
            if (click && AboutPanel.Back(x, y)) CloseAbout();
            return false;
        }
        var target = Hit(x, y);
        if (target is Target.Start or Target.Training or Target.About) m_choice = target;
        return click && Choose(target);
    }

    public bool KeyDown(Key key)
    {
        m_pointer = null;
        if (Locked) return Choose(key is Key.Enter or Key.Space ? Target.Disc : Target.None);
        if (ShowingAbout)
        {
            if (key is Key.Escape or Key.Enter or Key.Space) CloseAbout();
            return false;
        }
        if (key is Key.Up or Key.Down or Key.W or Key.S)
        {
            int step = key is Key.Up or Key.W ? 2 : 1;
            m_choice = Target.Start + ((m_choice - Target.Start + step) % 3);
            Active = true;
            Message = null;
            return false;
        }
        return Choose(key switch
        {
            Key.Left or Key.A => Target.Previous,
            Key.Right or Key.D => Target.Next,
            Key.Enter or Key.Space => m_choice,
            _ => Target.None
        });
    }

    private void CloseAbout()
    {
        ShowingAbout = false;
        Pressed?.Invoke();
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
        if (target != Target.None) Pressed?.Invoke();
        if (target is Target.Start or Target.Training) return true;
        if (target == Target.About) ShowingAbout = true;
        if (target is Target.Previous or Target.Next)
            Selected = (Difficulty)(((int)Selected + (target == Target.Next ? 1 : 2)) % 3);
        return false;
    }

    public void Draw(PixelSurface f)
    {
        if (ShowingAbout)
        {
            AboutPanel.Draw(f, m_pointer);
            return;
        }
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
        Cursor(f, m_pointer);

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
            if (m_choice != Target.About) Arrow(Left + 7, StartY + (Training ? 40 : 0), 1, Target.None);
            f.Text(Left + 28, StartY - 10, "START GAME", 4, m_choice == Target.Start ? Orange : White);
            f.Text(Left + 28, StartY + 30, "TRAINING", 4, Training ? Orange : White);
            Button(f, AboutX, AboutY, AboutWidth, "ABOUT", m_choice == Target.About);
        }

        void Arrow(int x, int y, int direction, Target target)
        {
            for (int i = 0; i < 6; i++)
                f.Rect(x + direction * (4 - i * 2), y - i * 2, 2, i * 4 + 2, target != Target.None && hover == target ? White : Orange);
        }
    }
}
