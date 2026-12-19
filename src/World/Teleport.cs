using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.ActorLighting;
using static Disabuse.Factory;
using static DTC.Core.Gaming.PixelSurface;

namespace Disabuse;

/// <summary>
/// Scan the departing pose into the portal and play the same pixel paths in reverse
/// at the other end. Timing belongs to the simulation, even when no frames are drawn.
/// </summary>
internal sealed class Teleport
{
    public const int Crossing = 22;
    public const int PadHeight = 32;
    private const int Fade = 48, Cyan = 0x47faff, White = 0xe4ffff;
    private static readonly Sprite[] Beams = FactoryArt.Sequence("beam", 1, 5);
    private readonly MapObject m_source;
    private readonly PixelSurface m_pose = new(Centre * 2, Feet + 12);
    private readonly int m_top;
    public MapObject Destination { get; }
    public int Age { get; private set; }
    public bool IsExit => m_source.Kind == "NEXT_LEVEL";
    public bool InTransit => IsExit ? !Finished : Age < Crossing * 2;
    public bool Finished => Age >= Crossing * 2 + Fade;
    private MapObject Portal => Age < Crossing ? m_source : Destination;
    private bool Pad => Portal.Kind == "TELE2";
    private int FocusY => Portal.Y - (Pad ? 50 : 33);
    private int Phase => Crossing - Math.Abs(Age - Crossing);
    private float Power => Age < Crossing ? Age / (float)Crossing :
        MathF.Pow((Crossing * 2 + Fade - Age) / (float)(Crossing + Fade), 2);
    public LightSource Light => new(Portal.X, FocusY, 226, 180, new Vector3(0.63f, 1.95f, 2.36f) * Power);

    public Teleport(Factory game, MapObject portal)
    {
        m_source = portal;
        // The exit's link is its overhead fixture. The pressure wave stays here.
        Destination = IsExit ? portal : FactoryArt.Map.Linked(portal);
        if (Destination.Kind == "TELE2") Destination = game.Devices.Portal(Destination.Id);
        FactoryView.Pose(game, new PlayerPose(game), m_pose);
        int first = Array.FindIndex(m_pose.Pixels, p => p != 0);
        m_top = Math.Max(0, first / m_pose.Width);
    }

    public void Advance(Factory game)
    {
        Age++;
        if (Age != Crossing) return;
        if (!IsExit) game.Arrive(Destination);
        game.Play("arrival", 0.8f, Destination.X);
    }

    // Clip before lighting so the shadow and reflection disappear with the armour.
    private int ScanPhase => IsExit ? Age : Phase;
    private int Scan => Feet - (ScanPhase - 4) * (Feet - m_top) / 11;

    public void DrawBody(PixelSurface figure)
    {
        int rows = Math.Clamp(Scan, 0, m_pose.Height);
        m_pose.Pixels.AsSpan(0, rows * m_pose.Width).CopyTo(figure.Pixels);
    }

    public void Draw(PixelSurface frame, Factory game)
    {
        int x = Portal.X - (int)game.Camera, y = FocusY - (int)game.CameraY;
        float power = Power;
        frame.Glow(x, y, 107, 85, 0x28e8ff, (byte)(59 * power));
        if (Age >= Crossing) DrawSparks(frame, x, y);
        if (Age >= Crossing * 2) return;
        int px = (int)game.X - (int)game.Camera;
        int feet = (int)game.Y + BootInset - (int)game.CameraY;
        Refract(frame, x, y);
        if (Pad) DrawBeam(frame, x, y + 26);
        int scan = Scan;
        if (scan >= m_top && scan <= Feet)
        {
            int line = feet + scan - Feet;
            frame.Glow(px, line, 56, 10, Cyan, 162);
            frame.Glow(px, line, 36, 3, White, 235);
        }
        DrawPixels(frame, px, feet, x, y);
        int flash = Math.Max(0, Phase - 16);
        frame.Glow(x, y, 82, 9, White, (byte)(flash * 32));
        frame.Glow(x, y, 36, 39, Cyan, (byte)(flash * 27));
    }

    // Draw behind the player. The particles spiral towards the overhead
    // collector, speeding up as the suit dissolves into the beam.
    public static void DrawExitParticles(PixelSurface frame, Factory game, int x, int bottom)
    {
        if (game.Won || x < -64 || x >= Width + 64 || bottom < 0 || bottom >= Height + 120) return;
        int age = game.Transfer is { IsExit: true } exit ? exit.Age : 0;
        float fade = Math.Clamp((Crossing + 15 - age) / 15f, 0, 1);
        if (fade == 0) return;
        int tick = game.Tick + age * age / 12;
        int height = game.Devices.Exit.Y - FactoryArt.Map.Linked(game.Devices.Exit).Y;
        for (int i = 0; i < 32; i++)
        {
            int period = 46 + (int)(ParticleNoise.RandomUnit(i + 1) * 54);
            int clock = tick + i * 37;
            float t = clock % period / (float)period;
            int seed = i + 32 * (clock / period);
            float radius = (float)(24 + 30 * ParticleNoise.RandomUnit(seed)) * (1 - 0.78f * t);
            float angle = i * 2.4f + t * 3.2f;
            int u = x + (int)(MathF.Cos(angle) * radius);
            int v = bottom - 8 - (int)(height * t + MathF.Sin(angle) * radius * 0.09f);
            if ((uint)u >= Width || (uint)v >= Height) continue;
            float strength = fade * Math.Min(1, 6 * Math.Min(t, 1 - t));
            int colour = i % 3 == 0 ? White : 0x78caff;
            int length = (i % 3 == 0 ? 2 : 1) + age / 6;
            for (int j = 0; j < length && v + j < Height; j++)
            {
                ref int pixel = ref frame.Pixels[(v + j) * Width + u];
                pixel = Blend(pixel, colour, (int)(230 * strength * (length - j) / length));
            }
            frame.Glow(u, v, 4, 5, 0x389aff, (byte)(93 * strength));
        }
    }

    private void DrawSparks(PixelSurface frame, int x, int y)
    {
        // A few stray pixels carry on past the player as the suit reforms.
        int age = Age - Crossing;
        for (int i = 0; i < 34; i++)
        {
            float seed = (float)ParticleNoise.RandomUnit(i + Portal.Id * 43);
            float t = age / (23 + seed * 26);
            if (t >= 1) continue;
            int u = x + (int)(MathF.Cos(i * 2.4f) * (35 + seed * 58) * t * (2 - t));
            int v = y + (int)(t * (19 - (1 - t) * (95 + 190 * seed)));
            if ((uint)u >= Width || (uint)v >= Height) continue;
            ref int dst = ref frame.Pixels[v * Width + u];
            dst = Blend(dst, Cyan, (int)(235 * (1 - t)));
            if (i % 3 == 0) frame.Glow(u, v, 5, 4, Cyan, (byte)(88 * (1 - t)));
        }
    }

    private void DrawPixels(PixelSurface frame, int px, int feet, int x, int y)
    {
        var focus = new Vector2(x, y);
        for (int row = m_top; row < Feet; row += 2)
        {
            float age = ScanPhase - 4 - (Feet - row) * 11f / (Feet - m_top);
            if (age < 0) continue;
            for (int col = 0; col < m_pose.Width; col += 2)
            {
                int index = row * m_pose.Width + col;
                int pixel = m_pose.Pixels[index];
                if (pixel == 0) continue;
                float seed = (float)ParticleNoise.RandomUnit(index);
                float t = age / (6 + seed * 6);
                if (t >= 1) continue;
                var start = new Vector2(px + col - Centre, feet + row - Feet);
                float angle = index * 2.4f + 4.8f * t;
                var (sin, cos) = MathF.SinCos(angle);
                float arc = 4 * t * (1 - t);
                var p = Vector2.Lerp(start, focus, t * t) + new Vector2(cos, sin * 0.62f) * (arc * (6 + seed * 33));
                int colour = Blend(pixel, Cyan, (int)(65 + t * 180));
                colour = Blend(colour, White, (int)(190 * (1 - arc)));
                int size = seed < 0.65f ? 1 : 2;
                frame.Rect((int)p.X, (int)p.Y, size, size, colour);
            }
        }
    }

    private void DrawBeam(PixelSurface frame, int x, int bottom)
    {
        var beam = Beams[Age / 3 % Beams.Length];
        int left = x - beam.Anchor;
        // Let the original exit beam die out in the air above the much shorter pad.
        for (int j = 0; j < beam.Height; j++)
        {
            int y = bottom - j;
            if ((uint)y >= Height) continue;
            int opacity = (int)(160 * Phase / Crossing * Math.Clamp((90 - j) / 30f, 0, 1));
            if (opacity == 0) break;
            for (int i = 0; i < beam.Width; i++)
            {
                int pixel = beam.Pixel(i, beam.Height - 1 - j);
                if (pixel == 0 || (uint)(left + i) >= Width) continue;
                ref int dst = ref frame.Pixels[y * Width + left + i];
                dst = Blend(dst, Blend(pixel, Cyan, 115), opacity);
            }
        }
    }

    private void Refract(PixelSurface frame, int x, int y)
    {
        // Contract the scenery into the aperture, then send the ripple outwards.
        const int radius = 104;
        float strength = Math.Clamp((Phase - 5) / 12f, 0, 1);
        if (strength == 0) return;
        int left = Math.Max(0, x - radius), right = Math.Min(Width, x + radius);
        Span<int> source = stackalloc int[radius * 2];
        for (int j = Math.Max(0, y - radius); j < Math.Min(Height, y + radius); j++)
        {
            var row = frame.Pixels.AsSpan(j * Width + left, right - left);
            row.CopyTo(source);
            for (int i = 0; i < row.Length; i++)
            {
                int dx = left + i - x, dy = j - y;
                float r = MathF.Sqrt(dx * dx + dy * dy) / radius;
                if (r >= 1) continue;
                float shift = dx * strength * (1 - r) * (0.33f + 0.18f * MathF.Sin(16 * r + Phase * 0.6f));
                row[i] = source[Math.Clamp(i + (int)MathF.Round(shift), 0, row.Length - 1)];
            }
        }
    }
}
