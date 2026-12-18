using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// Connected sections share a fire field. Each opens a path through it as it breaks.
/// </summary>
internal sealed class FloorFire
{
    private const int Cell = 4, Lifetime = 158;
    private readonly int m_left, m_top;
    private readonly FireField m_field;
    private readonly float[] m_opacity;
    private readonly int[] m_row = new int[Factory.Width];
    private int m_age = Lifetime;
    public bool Active => m_age < Lifetime;

    public FloorFire(BreakableTerrain deck, int left, int top, int right, int bottom)
    {
        m_left = left - 72;
        m_top = top - 140;
        m_field = new FireField((right + 72 - m_left) / Cell, (bottom + 100 - m_top) / Cell, left);
        m_opacity = new float[m_field.Width * m_field.Height];
        for (int j = 1; j < m_field.Height - 1; j++)
        for (int i = 1; i < m_field.Width - 1; i++)
        {
            int x = m_left + i * Cell, y = m_top + j * Cell;
            // Smoke from the end plates rises in front of the masonry. Feather
            // it out over the wall before it reaches the simulation boundary.
            float opacity = 1;
            if (Map.Solid(x, y))
            {
                float dx = Math.Max(0, Math.Max(left - x, x - right)) / 44f;
                float dy = Math.Max(0, Math.Max((top - y) / 104f, (y - bottom) / 64f));
                float t = Math.Max(0, 1 - dx * dx - dy * dy);
                opacity = t * t * (3 - 2 * t);
            }
            m_opacity[j * m_field.Width + i] = opacity;
            if (opacity == 0 || deck.Contains(x, y)) m_field.SetSolid(i, j, true);
        }
    }

    public void Ignite(int x, int y, float radius)
    {
        m_age = 0;
        m_field.Ignite((x - m_left) / (float)Cell, (y - m_top) / (float)Cell, radius, 1);
    }

    public void Ignite(BreakableSection piece)
    {
        m_age = 0;
        for (int j = (piece.Surface - m_top + Cell - 1) / Cell; j * Cell + m_top < piece.Top + piece.Height; j++)
        for (int i = (piece.Left - m_left) / Cell; i * Cell + m_left < piece.Left + piece.Width; i++)
            m_field.SetSolid(i, j, false);

        float x = (piece.CentreX - m_left) / (float)Cell, y = (piece.CentreY - m_top) / (float)Cell;
        int seed = piece.X * 11 + piece.Y;
        float Noise() => (float)ParticleNoise.RandomUnit(seed++);
        int count = piece.Large ? 7 : 3;
        // Scatter the ignition points over the full face of tall wall panels.
        float spread = piece.Height / (float)Cell;
        for (int i = 0; i < count; i++)
        {
            float offset = (i + Noise()) / count - 0.5f;
            m_field.Ignite(x + offset * piece.Width / Cell, y + (Noise() - 0.5f) * spread,
                4 + Noise() * 4, 0.56f + Noise() * 0.46f);
        }
    }

    public void Update()
    {
        if (!Active) return;
        m_field.Step(-0.065f);
        if (++m_age == Lifetime) m_field.Clear();
    }

    public void AddLights(Action<LightSource> add)
    {
        if (!Active || m_age > 80) return;
        // One moving light per strip, weighted towards the hottest flames.
        const int strip = 18;
        for (int start = 1; start < m_field.Width - 1; start += strip)
        {
            float power = 0, x = 0, y = 0;
            int end = Math.Min(start + strip, m_field.Width - 1);
            for (int j = 1; j < m_field.Height - 1; j += 2)
            for (int i = start; i < end; i += 2)
            {
                float heat = m_field[i, j].Heat;
                power += heat;
                x += i * heat;
                y += j * heat;
            }
            if (power < 0.3f) continue;
            var colour = new Vector3(1.8f, 0.68f, 0.16f) * Math.Min(1.35f, power / 30);
            add(new LightSource(m_left + (int)(x * Cell / power), m_top + (int)(y * Cell / power), 148, 132, colour));
        }
    }

    public void Draw(PixelSurface frame, int cameraX, int cameraY, bool hybrid, LevelLighting lighting = null)
    {
        if (!Active || m_top - cameraY >= frame.Height || m_top + m_field.Height * Cell <= cameraY) return;
        int left = m_left - cameraX, top = m_top - cameraY;
        float fade = Math.Min(1, (Lifetime - m_age) / 28f);
        if (m_age < 80) Shimmer(frame, left, top);
        for (int j = 0; j < m_field.Height - 1; j++)
        {
            int y = top + j * Cell;
            if (y <= -Cell || y >= frame.Height) continue;
            for (int i = 0; i < m_field.Width - 1; i++)
            {
                int x = left + i * Cell;
                if (x <= -Cell || x >= frame.Width) continue;
                var a = m_field[i, j];
                var b = m_field[i + 1, j];
                var c = m_field[i, j + 1];
                var d = m_field[i + 1, j + 1];
                if (a.Heat + b.Heat + c.Heat + d.Heat + a.Smoke + b.Smoke + c.Smoke + d.Smoke < 0.024f) continue;
                float opacity = fade * m_opacity[j * m_field.Width + i];
                // Interpolate on the same doubled pixel grid as the sprite artwork.
                for (int v = 0; v < Cell; v += 2)
                for (int u = 0; u < Cell; u += 2)
                {
                    float s = u / (float)Cell, t = v / (float)Cell;
                    float heat = float.Lerp(float.Lerp(a.Heat, b.Heat, s), float.Lerp(c.Heat, d.Heat, s), t);
                    float smoke = float.Lerp(float.Lerp(a.Smoke, b.Smoke, s), float.Lerp(c.Smoke, d.Smoke, s), t);
                    float flame = Math.Clamp((heat - 0.12f) * 2.7f, 0, 1);
                    int alpha = (int)(opacity * Math.Max(186 * Math.Min(1, smoke), flame * (hybrid ? 195 : 240)));
                    if (alpha < 2) continue;
                    int colour = Colour(heat, smoke);
                    // Only the cooling smoke picks up the warning lights.
                    if (lighting != null && heat < 0.18f)
                    {
                        var light = lighting.FloorLight(cameraX + x + u, cameraY + y + v);
                        float red = Math.Clamp(light.X - Math.Max(light.Y, light.Z), 0, 1);
                        int tint = LevelLighting.Tint(colour, new Vector3(1.55f, 0.26f, 0.19f), 0);
                        colour = PixelSurface.Blend(colour, tint, (int)(red * (1 - heat / 0.18f) * 255));
                    }
                    for (int py = y + v; py < y + v + 2; py++)
                    for (int px = x + u; px < x + u + 2; px++)
                    {
                        if ((uint)px >= frame.Width || (uint)py >= frame.Height) continue;
                        ref int pixel = ref frame.Pixels[py * frame.Width + px];
                        pixel = PixelSurface.Blend(pixel, colour, alpha);
                    }
                }
            }
        }
    }

    // Refract just the scenery above a hot cell. Read the undisplaced scanline
    // so a shift to the left never smears the same pixel across several columns.
    private void Shimmer(PixelSurface frame, int left, int top)
    {
        for (int j = 0; j < m_field.Height - 7; j++)
        {
            int y = top + j * Cell;
            if (y < 0 || y + Cell > frame.Height) continue;
            float wave = MathF.Sin(j * 0.74f + m_age * 0.42f) * 2.8f;
            if (Math.Abs(wave) < 0.5f) continue;
            for (int v = 0; v < Cell; v++)
            {
                var row = frame.Pixels.AsSpan((y + v) * frame.Width, frame.Width);
                row.CopyTo(m_row);
                for (int i = 1; i < m_field.Width - 1; i++)
                {
                    int x = left + i * Cell;
                    if (x < 3 || x + Cell + 3 > frame.Width) continue;
                    int shift = (int)MathF.Round(wave * Math.Min(1, m_field[i, j + 6].Heat));
                    if (shift != 0) m_row.AsSpan(x + shift, Cell).CopyTo(row[x..]);
                }
            }
        }
    }

    internal static int Colour(float heat, float smoke) => heat switch
    {
        < 0.18f => PixelSurface.Blend(PixelSurface.Blend(0x756b64, 0x18151a, Math.Min(255, (int)(smoke * 221))),
            0x721908, (int)(heat * 1416)),
        < 0.44f => PixelSurface.Blend(0x721908, 0xe33406, (int)((heat - 0.18f) * 980)),
        < 0.83f => PixelSurface.Blend(0xe33406, 0xff9916, (int)((heat - 0.44f) * 653)),
        _ => PixelSurface.Blend(0xff9916, 0xffed84, Math.Min(255, (int)((heat - 0.83f) * 410)))
    };
}
