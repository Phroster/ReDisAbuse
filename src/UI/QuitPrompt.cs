using Avalonia.Input;
using DTC.Core.Gaming;
using static Disabuse.Factory;

namespace Disabuse;

internal sealed class QuitPrompt(bool wasPaused)
{
    private const int ButtonWidth = 158, ButtonY = Height / 2 + 18;
    private static readonly int Left = Width / 2 - ButtonWidth - 8, Right = Width / 2 + 8;
    private readonly PixelSurface m_frame = new(Width, Height);
    private (int X, int Y)? m_pointer;
    private bool m_quit;
    public bool WasPaused { get; } = wasPaused;

    public bool? KeyDown(Key key)
    {
        m_pointer = null;
        switch (key)
        {
            case Key.Y: return true;
            case Key.N or Key.Escape: return false;
            case Key.Enter or Key.Space: return m_quit;
            case Key.Left or Key.A: m_quit = false; break;
            case Key.Right or Key.D: m_quit = true; break;
        }
        return null;
    }

    public bool? Pointer(int x, int y, bool click)
    {
        m_pointer = (x, y);
        if (y < ButtonY || y >= ButtonY + 32) return null;
        if (x >= Left && x < Left + ButtonWidth) m_quit = false;
        else if (x >= Right && x < Right + ButtonWidth) m_quit = true;
        else return null;
        return click ? m_quit : null;
    }

    public void Draw(Span<int> frame)
    {
        frame.CopyTo(m_frame.Pixels);
        MenuPanel.Draw(m_frame, 388, 148);
        MenuPanel.Heading(m_frame, Width / 2 - 97, Height / 2 - 46, "ARE YOU SURE", "?");
        m_frame.Text(Width / 2 - 145, Height / 2 - 12, "UNSAVED PROGRESS WILL BE LOST", 2, MenuPanel.Muted);
        MenuPanel.Button(m_frame, Left, ButtonY, ButtonWidth, "RESUME", !m_quit);
        MenuPanel.Button(m_frame, Right, ButtonY, ButtonWidth, "QUIT TO TITLE", m_quit);
        MenuPanel.Cursor(m_frame, m_pointer);
        m_frame.Pixels.CopyTo(frame);
    }
}
