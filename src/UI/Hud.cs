using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// The metal casing catches the factory lights. The LCD and weapon inserts have their own backlight.
/// </summary>
internal sealed class Hud
{
    private const int Margin = 6, Width = 296, Height = 54, IntroTicks = 45;
    private const int Left = Margin, RestingTop = Factory.Height - Height - Margin;
    private readonly int[] m_background = new int[Width * Height];
    private int Top { get; set; }
    private const int WeaponFadeTicks = 12, HealthFadeTicks = 15, PulseTicks = 9;
    private readonly int[] m_highlight = new int[Weapons.Slots.Length];
    private int m_boost;
    private const int SegmentHealth = Factory.MaxHealth / 4;
    private readonly (int Start, int Target, int Age)[] m_segments = new (int, int, int)[4];
    private static readonly Sprite[] Health = Backlight("digit", 0, 10, 1.69f);
    private static readonly Sprite[] Ammo = Backlight("digit", 10, 10, 2.1f);
    private static readonly Sprite[] SelectedAmmo = Backlight("digit", 20, 10, 2.7f);
    private static readonly Sprite[] Icons = Backlight("weapon", 0, Weapons.Slots.Length, 1.23f);
    private static readonly Sprite[] SelectedIcons = Backlight("weapon", 0, Weapons.Slots.Length, 1.45f);

    private static Sprite[] Backlight(string name, int first, int count, float brightness)
    {
        var gain = new Vector3(brightness);
        // The digit artwork includes the unlit segments. These have green
        // values of 42–62 after the palette lift. Lit segments start at 85.
        bool digits = name == "digit";
        return Sequence(name, first, count).Select(s => s.Recolour(p =>
            LevelLighting.Tint(p, digits && (p >> 8 & 255) < 72 ? gain * 0.55f : gain, 0))).ToArray();
    }

    public void Update(Factory game, bool reset = false)
    {
        int boost = game.SpeedActive ? PulseTicks : 0;
        m_boost = reset ? boost : m_boost + Math.Sign(boost - m_boost);
        // Each slot can reverse mid-fade when cycling quickly.
        for (int i = 0; i < m_highlight.Length; i++)
        {
            int target = Weapons.Slots[i] == game.Weapons.Selected ? WeaponFadeTicks : 0;
            m_highlight[i] = reset ? target : m_highlight[i] + Math.Sign(target - m_highlight[i]);
        }

        for (int i = 0; i < m_segments.Length; i++)
        {
            ref var segment = ref m_segments[i];
            int points = Math.Clamp(game.Health - i * SegmentHealth, 0, SegmentHealth);
            int target = points * 255 / SegmentHealth;
            if (reset) segment = (target, target, HealthFadeTicks);
            else if (target != segment.Target) segment = (Brightness(segment), target, 1);
            else if (segment.Age < HealthFadeTicks + PulseTicks) segment.Age++;
        }
    }

    private static int Brightness((int Start, int Target, int Age) segment)
    {
        if (segment.Age >= HealthFadeTicks) return segment.Target;
        return segment.Start + (segment.Target - segment.Start) * Fade(segment.Age, HealthFadeTicks) / 255;
    }

    private static int Fade(int ticks, int duration)
    {
        float t = ticks / (float)duration;
        return (int)MathF.Round(255 * t * t * (3 - 2 * t));
    }

    public void Draw(PixelSurface frame, Factory game, LevelLighting lighting)
    {
        Top = RestingTop;
        if (game.Tick >= IntroTicks)
        {
            DrawPanel(frame, game, lighting);
            return;
        }

        // Ease up from below the screen. Fade the whole panel in one pass
        // so the overlapping plates, text and glow stay in proportion.
        float remaining = 1 - game.Tick / (float)IntroTicks;
        Top += (int)MathF.Round((frame.Height - RestingTop) * remaining * remaining);
        int rows = Math.Min(Height, frame.Height - Top);
        if (rows == 0) return;
        for (int y = 0; y < rows; y++)
            Array.Copy(frame.Pixels, (Top + y) * frame.Width + Left, m_background, y * Width, Width);

        DrawPanel(frame, game, lighting);
        int opacity = Fade(game.Tick, IntroTicks);
        for (int y = 0; y < rows; y++)
        for (int x = 0; x < Width; x++)
        {
            ref int pixel = ref frame.Pixels[(Top + y) * frame.Width + Left + x];
            pixel = PixelSurface.Blend(m_background[y * Width + x], pixel, opacity);
        }
    }

    private void DrawPanel(PixelSurface frame, Factory game, LevelLighting lighting)
    {
        Bezel(frame, lighting);
        Plate(frame, 6, 6, 62, 42, 10, 0x273232);
        Plate(frame, 8, 8, 58, 38, 8, 0x0d1416);
        frame.Text(Left + 22, Top + 11, "HEALTH", 1, 0x97aaa5);
        Number(frame, 22, 20, game.Health, Health);
        DrawSpeedBolt(frame, game.HasSpeed);
        for (int i = 0; i < m_segments.Length; i++)
        {
            int x = Left + 14 + 12 * i;
            var segment = m_segments[i];
            int alpha = Brightness(segment);
            frame.Rect(x, Top + 38, 10, 4, PixelSurface.Blend(0x293623, 0x83c341, alpha));
            frame.Rect(x, Top + 38, 10, 1, PixelSurface.Blend(0x293623, 0xb6fc6b, alpha));
            int pulse = PulseTicks - Math.Abs(segment.Age - HealthFadeTicks);
            if (segment.Target > segment.Start && pulse > 0)
                frame.Glow(x + 5, Top + 40, 10, 6, 0x96ff86, (byte)(Fade(pulse, PulseTicks) * 0.62f));
        }
        frame.Glow(Left + 35, Top + 29, 34, 24, 0x7eff3c, 32);

        for (int i = 0; i < Weapons.Slots.Length; i++)
        {
            int x = 70 + i * 55;
            var kind = Weapons.Slots[i];
            int alpha = Fade(m_highlight[i], WeaponFadeTicks);
            Plate(frame, x, 6, 54, 42, 8, PixelSurface.Blend(0x41474c, 0x98de63, alpha));
            Plate(frame, x + 2, 8, 50, 38, 6, PixelSurface.Blend(0x141b23, 0x203021, alpha));
            Plate(frame, x + 2, 8, 50, 22, 6, PixelSurface.Blend(0x525965, 0x6a815a, alpha));
            Icons[i].Draw(frame, Left + x + 4, Top + 10);
            Number(frame, x + 12, 33, game.Weapons[kind], Ammo);
            if (alpha == 0) continue;
            SelectedIcons[i].Draw(frame, Left + x + 4, Top + 10, opacity: alpha);
            Number(frame, x + 12, 33, game.Weapons[kind], SelectedAmmo, alpha);
            frame.Glow(Left + x + 26, Top + 38, 32, 16, 0x9dfb42, (byte)(40 * alpha / 255));
        }
    }

    private void DrawSpeedBolt(PixelSurface frame, bool available)
    {
        int strength = Fade(m_boost, PulseTicks);
        int colour = available ? PixelSurface.Blend(0x86be4c, 0xfff68a, strength) : 0x293e23;
        int x = Left + 11, y = Top + 20;
        ReadOnlySpan<byte> offsets = [4, 4, 3, 3, 2, 1, 1, 0, 4, 4, 3, 3, 2, 2];
        ReadOnlySpan<byte> widths =  [4, 3, 4, 3, 3, 4, 7, 8, 3, 2, 3, 2, 2, 1];
        for (int row = 0; row < widths.Length; row++)
            frame.Rect(x + offsets[row], y + row, widths[row], 1, colour);
        frame.Glow(x + 4, y + 7, 9, 13, 0xffd637, (byte)(strength / 3));
    }

    private void Number(PixelSurface frame, int x, int y, int value, Sprite[] digits, int opacity = 255)
    {
        for (int i = 2; i >= 0; i--, value /= 10)
            digits[value % 10].Draw(frame, Left + x + i * 10, Top + y, opacity: opacity);
    }

    // A 45-degree cut passes through the centre of one pixel per row or column.
    private void HalfPixel(PixelSurface frame, int x, int y, int colour)
    {
        if (Top + y >= frame.Height) return;
        ref int pixel = ref frame.Pixels[(Top + y) * frame.Width + Left + x];
        pixel = PixelSurface.Blend(pixel, colour, 128);
    }

    private void Plate(PixelSurface frame, int x, int y, int width, int height, int cut, int colour)
    {
        for (int row = 0; row < height; row++)
        {
            int left = Math.Max(0, cut - row - 1);
            int right = Math.Max(0, cut - height + row);
            frame.Rect(Left + x + left, Top + y + row, width - left - right, 1, colour);
            if (left > 0) HalfPixel(frame, x + left - 1, y + row, colour);
            if (right > 0) HalfPixel(frame, x + width - right, y + row, colour);
        }
    }

    private void Bezel(PixelSurface frame, LevelLighting lighting)
    {
        const int step = 8;
        Span<Vector3> light = stackalloc Vector3[Width / step + 1];
        lighting.BezelLight(light);
        Plate(frame, 0, 0, Width, Height, 14, 0x00050e);
        // Keep the colour of the reflection even under a bright explosion.
        for (int x = 2; x < Width - 2; x++)
        {
            var reflected = Vector3.Lerp(light[x / step], light[x / step + 1], x % step / (float)step);
            float peak = Math.Max(reflected.X, Math.Max(reflected.Y, reflected.Z));
            var tint = reflected * 1.6f - new Vector3(peak * 0.6f);
            int top = Math.Max(2, 15 - x);
            int bottom = Height - Math.Max(2, 15 - (Width - 1 - x));
            int upper = LevelLighting.Tint(0x89939b, Vector3.One + tint * 0.88f, 0);
            int lower = LevelLighting.Tint(0x475059, Vector3.One + tint * 0.72f, 0);
            frame.Rect(Left + x, Top + top, 1, 28 - top, upper);
            frame.Rect(Left + x, Top + 28, 1, bottom - 28, lower);
            if (top > 2) HalfPixel(frame, x, top - 1, upper);
            if (bottom < Height - 2) HalfPixel(frame, x, bottom, lower);
            if (x >= 4 && x < Width - 4)
            {
                int inset = LevelLighting.Tint(0x0b1019, Vector3.One + reflected * 1.5f, 0);
                frame.Rect(Left + x, Top + top + 2, 1, bottom - top - 4, inset);
                if (top > 2) HalfPixel(frame, x, top + 1, inset);
                if (bottom < Height - 2) HalfPixel(frame, x, bottom - 2, inset);
            }
        }
    }
}
