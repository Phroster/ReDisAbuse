using DTC.Core.Gaming;
using static Disabuse.Factory;
using static DTC.Core.Gaming.PixelSurface;

namespace Disabuse;

/// <summary>
/// Read the finished level once, including progress restored from a save.
/// Count in simulation time so live play and offline captures sound alike.
/// </summary>
internal sealed class LevelReport
{
    private const int Intro = 36, Interval = 80, CountTicks = 60, Hold = 165;
    private const int PanelWidth = 480, PanelHeight = 332;
    private const int Green = 0xb9ff75, White = 0xe1f1e9, Amber = 0xffba57;
    private readonly PixelSurface m_frame = new(Width, Height);
    private readonly int[] m_background = new int[Width * Height];
    private readonly (string Label, int Value, int? Total)[] m_rows;
    private int m_age;
    private readonly string m_heading;

    public LevelReport(Factory game, int elapsedTicks)
    {
        m_heading = $"LEVEL {game.Level.Number:00} / FACTORY";
        var devices = game.Devices;
        var secrets = devices.Secrets();
        int enemies = game.Level.Objects.Sum(o => o.Kind switch
        {
            "ANT_ROOF" or "HIDDEN_ANT" or "SPRAY_GUN" or "TRACK_GUN" or "JUGGER" or "ROB1" => 1,
            "ANT_CRACK" => o.SpawnCount,
            _ => 0
        });
        int kills = game.Ants.Count(a => a.Health == 0) + devices.Turrets.Count(g => g.Health == 0) +
                    devices.Robots.Count(r => r.Health == 0);
        m_rows =
        [
            ("KILLS", kills, enemies),
            ("ITEMS", devices.Pickups.Count(p => p.Collected), devices.Pickups.Length),
            ("SECRETS", secrets.Found, secrets.Total),
            ("TIME", elapsedTicks / 60, null)
        ];
    }

    public void Capture(ReadOnlySpan<int> exit) => exit.CopyTo(m_background);

    // Show the final totals in the melt and let the regular level transition carry the loadout.
    public void Skip() => m_age += CountTicks + Hold - Age(m_rows.Length - 1);

    private int Age(int row)
    {
        int age = m_age - Intro;
        for (int i = 0; i < row; i++)
            if (m_rows[i].Total != 0) age -= Interval;
        return age;
    }

    private int Count(int row, int age) =>
        (int)((long)m_rows[row].Value * Math.Clamp(age, 0, CountTicks) / CountTicks);

    public bool Advance(Factory game)
    {
        m_age++;
        for (int i = 0; i < m_rows.Length; i++)
        {
            if (m_rows[i].Total == 0) continue;
            int age = Age(i);
            if (age == CountTicks)
                game.Play("tallylock", 0.72f, game.Camera + Width / 2);
            else if (age > 0 && age < CountTicks && age % 7 == 0 && Count(i, age) != Count(i, age - 7))
                game.Play("tally", 0.48f, game.Camera + Width / 2);
        }
        return Age(m_rows.Length - 1) >= CountTicks + Hold;
    }

    public ReadOnlySpan<int> Draw()
    {
        var f = m_frame;
        float t = Math.Min(1f, m_age / 26f);
        int fade = (int)(255 * t * t * (3 - 2 * t));
        int x = (Width - PanelWidth) / 2;
        int top = (Height - PanelHeight) / 2 + (255 - fade) / 9;
        for (int i = 0; i < f.Pixels.Length; i++)
            f.Pixels[i] = Blend(m_background[i], 0x030914, 136);
        Panel(f, x, top);
        for (int i = 0; i < m_rows.Length; i++)
            DrawRow(f, x + 28, top + 108 + i * 53, i);
        if (fade < 255)
            for (int i = 0; i < f.Pixels.Length; i++)
                f.Pixels[i] = Blend(m_background[i], f.Pixels[i], fade);
        return f.Pixels;
    }

    private void Panel(PixelSurface f, int x, int y)
    {
        // Cut steel corners, an inset display and diagonal warning stripes.
        for (int row = 0; row < PanelHeight; row++)
        {
            int edge = Math.Min(row, PanelHeight - 1 - row);
            int cut = Math.Max(0, 15 - edge);
            int width = PanelWidth - cut * 2;
            f.Rect(x + cut, y + row + 5, width, 1, 0x020507);
            f.Rect(x + cut, y + row, width, 1, row < 2 ? 0x92a8aa : 0x425257);
            if (edge < 2) continue;
            int steel = Blend(0x253439, 0x0f191e, row * 255 / PanelHeight);
            f.Rect(x + cut + 2, y + row, width - 4, 1, steel);
            if (row is >= 93 and < PanelHeight - 11)
                f.Rect(x + 12, y + row, PanelWidth - 24, 1, row % 2 == 0 ? 0x091416 : 0x0b171a);
        }
        f.Rect(x + 12, y + 91, PanelWidth - 24, 2, 0x03090c);
        f.Rect(x + 12, y + PanelHeight - 11, PanelWidth - 24, 1, 0x425557);
        f.Text(x + 29, y + 21, m_heading, 2, 0x95b6b6);
        f.Text(x + 28, y + 49, "LEVEL CLEAR", 6, 0x030708);
        f.Text(x + 28, y + 46, "LEVEL CLEAR", 6, White);
        for (int i = 0; i < 5; i++)
            f.Line(x + 380 + i * 14, y + 68, x + 391 + i * 14, y + 46, Amber, 7);
        for (int i = 0; i < 3; i++)
        {
            int led = x + 422 + 11 * i;
            f.Rect(led, y + 22, 7, 5, Green);
            f.Glow(led + 3, y + 24, 13, 10, Green, 63);
        }
    }

    private void DrawRow(PixelSurface f, int x, int y, int index)
    {
        var (label, _, target) = m_rows[index];
        int age = Age(index);
        int count = Count(index, age);
        int colour = target == null ? Amber : Green;
        int lit = age < 0 ? 0x3b504c : colour;
        f.Text(x, y + 5, label, 3, age < 0 ? 0x537070 : 0xaac1bc);
        if (target == 0)
        {
            f.Text(x + 360, y + 3, "N/A", 4, age < 0 ? 0x537070 : 0x99b3ae);
            f.Rect(x, y + 39, PanelWidth - 56, 1, 0x233436);
            return;
        }
        if (target is int total)
        {
            for (int i = 0; i < 26; i++)
            {
                int fill = Math.Clamp(26 * count - i * total, 0, total);
                f.Rect(x + 126 + i * 6, y + 6, 4, 13, Blend(0x203431, 0x76ce63, fill * 255 / total));
            }
            f.Text(x + 300, y + 1, count.ToString("00"), 5, lit);
            f.Text(x + 362, y + 6, "/", 3, 0x537070);
            f.Text(x + 386, y + 3, total.ToString("00"), 4, 0x99b3ae);
            f.Rect(x, y + 39, PanelWidth - 56, 1, 0x233436);
        }
        else
        {
            string time = $"{count / 60:00}:{count % 60:00}";
            f.Text(x + 430 - PixelFont.Default.MeasureText(time, 6).Width, y, time, 6, lit);
        }
        if (age < 0) return;
        int flash = Math.Clamp(CountTicks + 14 - age, 0, 14);
        int glow = age < CountTicks ? 36 : 22 + flash * 5;
        f.Glow(x + 326, y + 14, 66, 28, colour, (byte)glow);
    }
}
