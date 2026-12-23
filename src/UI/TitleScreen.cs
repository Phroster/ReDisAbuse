using System.Runtime.InteropServices;
using DTC.Core.Gaming;
using SkiaSharp;
using static Disabuse.Factory;

namespace Disabuse;

/// <summary>
/// The supplied title is a single painting. Separate the steel prefix once,
/// leaving the rest of the lettering still during each signal dropout.
/// </summary>
internal sealed class TitleScreen
{
    private readonly int[] m_background = new int[Width * Height];
    private readonly int[] m_prefix = new int[Width * Height];
    private readonly int m_left, m_top, m_right, m_bottom;
    private readonly float m_scale = Width / 1672f;
    private readonly int m_offset;
    private int m_age;

    public StartMenu Menu { get; }
    private readonly PixelSurface m_frame = new(Width, Height);

    public TitleScreen(Difficulty selection, Action requestDisc = null)
    {
        Menu = new StartMenu(selection, requestDisc);
        using var stream = typeof(TitleScreen).Assembly.GetManifestResourceStream("Disabuse.Title.png");
        using var art = SKBitmap.Decode(stream);
        using var bitmap = new SKBitmap(Width, Height, SKColorType.Bgra8888, SKAlphaType.Opaque);
        using var canvas = new SKCanvas(bitmap);
        canvas.Clear(SKColors.Black);
        m_offset = (Height - (int)Math.Round(art.Height * m_scale)) / 2;
        canvas.Translate(0, m_offset);
        canvas.Scale(m_scale);
        using var paint = new SKPaint { FilterQuality = SKFilterQuality.High, IsAntialias = true };
        canvas.DrawBitmap(art, 0, 0, paint);
        paint.Color = new SKColor(197, 207, 214);
        paint.TextSize = 25;
        const string caption = "YOU WERE NEVER IN CONTROL.";
        const float tracking = 6;
        float x = 484 - (paint.MeasureText(caption) + (caption.Length - 1) * tracking) / 2;
        foreach (char c in caption)
        {
            canvas.DrawText(c.ToString(), x, 550, paint);
            x += paint.MeasureText(c.ToString()) + tracking;
        }
        Marshal.Copy(bitmap.GetPixels(), m_background, 0, m_background.Length);

        m_left = (int)(46 * m_scale);
        m_right = (int)(344 * m_scale);
        m_top = m_offset + (int)(322 * m_scale);
        m_bottom = m_offset + (int)(490 * m_scale);
        for (int y = m_top; y < m_bottom; y++)
        for (int u = m_left; u < m_right; u++)
        {
            int index = y * Width + u;
            int ground = PixelSurface.Blend(m_background[m_top * Width + u], m_background[m_bottom * Width + u],
                255 * (y - m_top) / (m_bottom - m_top));
            int value = (m_background[index] >> 8 & 255) - (ground >> 8 & 255);
            m_background[index] = ground;
            if (value < 5) continue;
            int red = Math.Min(238, value * 2 + 6);
            int green = Math.Clamp((value - 48) / 2, 0, 60);
            m_prefix[index] = red << 16 | green << 8 | green / 6;
        }
    }

    private const int TitleFade = 45, MenuStart = TitleFade + 2 * 60, MenuFade = 30;
    private const int GlitchLead = 9;
    private int GlitchPhase => m_age - (m_age < 280 ? 139 : 357);

    public bool Advance(Factory game)
    {
        m_age = (m_age + 1) % 480;
        // Hold the disc prompt on screen instead of looping back through the reveal or starting the demo.
        if (Menu.Locked && m_age >= MenuStart + MenuFade) Menu.Activate();
        if (GlitchPhase == -GlitchLead)
            game.Play("glitch", 0.55f, game.Camera + Width * 0.30);
        return m_age == 0 && !Menu.Active;
    }

    public bool Pointer(int x, int y, bool click)
    {
        // A click during the title reveal should never press an invisible button.
        if (click && !Menu.Active && m_age <= MenuStart)
        {
            Menu.Activate();
            click = false;
        }
        return Menu.Pointer(x, y, click);
    }

    public void Draw(Span<int> frame)
    {
        // Input skips the opening sequence, including on return from the demo.
        if (Menu.Active || m_age >= MenuStart + MenuFade)
        {
            DrawArt(m_frame.Pixels);
            Menu.Draw(m_frame);
            m_frame.Pixels.CopyTo(frame);
            return;
        }

        DrawArt(frame);
        if (m_age < TitleFade)
        {
            int alpha = Fade(m_age, TitleFade);
            for (int i = 0; i < Width * Height; i++)
                frame[i] = PixelSurface.Blend(0, frame[i], alpha);
        }
        else if (m_age > MenuStart)
        {
            frame[..m_frame.Pixels.Length].CopyTo(m_frame.Pixels);
            Menu.Draw(m_frame);
            int alpha = Fade(m_age - MenuStart, MenuFade);
            for (int i = 0; i < Width * Height; i++)
                frame[i] = PixelSurface.Blend(frame[i], m_frame.Pixels[i], alpha);
        }
    }

    private static int Fade(int age, int duration)
    {
        float t = age / (float)duration;
        return (int)MathF.Round(255 * t * t * (3 - 2 * t));
    }

    private void DrawArt(Span<int> frame)
    {
        m_background.CopyTo(frame);
        Lamps(frame, 434, 0);
        Lamps(frame, 576, 1);

        // Only the prefix loses sync. The original title shows for two frames.
        int phase = GlitchPhase;
        if (phase is 0 or 1) return;
        bool glitch = phase is >= -GlitchLead and <= 9;
        for (int y = m_top; y < m_bottom; y++)
        {
            int shift = 0, split = 0;
            if (glitch)
            {
                int seed = 7919 * (m_age / 2) + y / 3;
                double noise = ParticleNoise.RandomUnit(seed);
                if (noise < 0.35) shift = (int)((noise - 0.17) * 70);
                split = 1 + (int)(ParticleNoise.RandomUnit(seed + 17) * 4);
            }
            for (int x = m_left; x < m_right; x++)
            {
                int colour = m_prefix[y * Width + x];
                if (colour == 0) continue;
                int i = y * Width + x + shift;
                if (!glitch)
                {
                    frame[i] = unchecked((int)0xff000000) | colour;
                    continue;
                }
                int intensity = colour >> 16;
                frame[i] |= intensity << 16;
                frame[i - split] |= intensity / 4 << 8;
                frame[i + split] |= intensity / 2;
            }
        }
    }

    private void Lamps(Span<int> frame, int lampX, int id)
    {
        int age = (m_age + id * 87) % 199;
        float power = age is 36 or 37 or 42 or 43 or 44 ? 0.70f :
            0.99f + 0.05f * (float)ParticleNoise.RandomUnit(m_age / 3 + lampX);
        int height = (int)(256 * m_scale);
        for (int y = 0; y < height; y++)
        {
            float depth = y / (float)height;
            int centre = (int)(lampX * m_scale - y * 0.36f);
            int radius = (int)(54 * m_scale + y * 0.22f);
            for (int x = centre - radius; x < centre + radius; x++)
            {
                float gain = 1 + (power - 1) * (1 - depth) * Math.Min(1, 2f * (radius - Math.Abs(x - centre)) / radius);
                ref int p = ref frame[(m_offset + y) * Width + x];
                p = LevelLighting.Tint(p, new System.Numerics.Vector3(gain), 0);
            }
        }

        for (int i = 0; i < 76; i++)
        {
            int seed = lampX * 397 + 4 * i;
            double Noise(int k) => ParticleNoise.RandomUnit(seed + k);
            double t = m_age / 60.0;
            double depth = (Noise(0) + t * (0.022 + Noise(1) * 0.064)) % 1;
            double dx = (Noise(2) - 0.5) * (60 + depth * 120) + 12 * Math.Sin(i + t * 0.8);
            int x = (int)((lampX + dx) * m_scale - depth * height * 0.36);
            int y = m_offset + (int)(depth * height);
            int alpha = (int)(power * (28 + 100 * Noise(3)) * Math.Sin(depth * Math.PI));
            ref int pixel = ref frame[y * Width + x];
            pixel = PixelSurface.Blend(pixel, 0xb9ddff, alpha);
        }
    }
}
