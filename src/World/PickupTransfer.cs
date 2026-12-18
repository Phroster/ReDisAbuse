using System.Numerics;
using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// Each opaque source pixel leaves the pickup separately and spirals into the moving player.
/// </summary>
internal sealed class PickupTransfer
{
    private const int Lifetime = 40;
    private readonly PickupPixel[] m_pixels;
    private readonly int m_count;
    private readonly Vector2 m_origin;
    private readonly bool m_forSuit;
    private readonly int m_transfers, m_direction;
    private Vector2 m_light;
    private int m_age;

    public PickupTransfer(Factory game, Sprite sprite, int left, int top, bool forSuit)
    {
        m_origin = m_light = new Vector2(left + sprite.Width / 2, top + sprite.Height / 2);
        m_forSuit = forSuit;
        m_transfers = game.Transfers;
        m_direction = game.Facing;
        var random = new Random(left * 397 + top);
        m_pixels = new PickupPixel[sprite.Width * sprite.Height / 4];
        // Each original pixel occupies a 2x2 square in the renderer.
        for (int y = 0; y < sprite.Height; y += 2)
        for (int x = 0; x < sprite.Width; x += 2)
        {
            int colour = sprite.Pixel(x, y);
            if (colour == 0) continue;
            m_pixels[m_count++] = new PickupPixel(new Vector2(left + x, top + y), m_origin, colour, random);
        }
    }

    public bool Update(Factory game)
    {
        if (++m_age >= Lifetime || game.Transfers != m_transfers || game.Death != null) return false;
        var pose = new PlayerPose(game);
        var target = m_forSuit ? pose.Pivot : Vector2.Lerp(pose.Pivot, pose.Tip, 0.65f);
        float progress = Math.Clamp((m_age - 4) / 16f, 0, 1);
        m_light = Path(target, progress);

        foreach (ref var pixel in m_pixels.AsSpan(0, m_count))
        {
            int age = m_age - pixel.Delay;
            if (age <= 0) continue;
            pixel.Previous = pixel.Position;
            if (age > pixel.Duration)
            {
                // A few sparks carry on past the armour and fall away.
                if (pixel.Drift != Vector2.Zero)
                {
                    pixel.Drift.Y += 0.38f;
                    pixel.Position += pixel.Drift;
                }
                continue;
            }

            float t = (float)age / pixel.Duration;
            float arc = 4 * t * (1 - t);
            var (sin, cos) = MathF.SinCos(t * 5.5f * m_direction);
            var offset = pixel.Offset;
            var spiral = new Vector2(offset.X * cos - offset.Y * sin, offset.X * sin + offset.Y * cos);
            pixel.Position = Path(target, t) + spiral * (1 - t + arc * pixel.Spread);
        }
        return true;
    }

    // Curl around the silhouette before accelerating towards the current aim.
    private Vector2 Path(Vector2 target, float t)
    {
        var bend = new Vector2(-24 * m_direction, m_forSuit ? -17 : -10);
        return Vector2.Lerp(m_origin, target, t * t) + bend * (4 * t * (1 - t));
    }

    private float Power => m_age <= 20 ? 0.6f + m_age * 0.025f : 1.1f * MathF.Pow((Lifetime - m_age) / 20f, 2);

    public LightSource Light(Vector3 colour) => new((int)m_light.X, (int)m_light.Y, 92, 78, colour * Power);

    public void Draw(PixelSurface frame, int camera, int cameraY, int glow)
    {
        var view = new Vector2(camera, cameraY);
        foreach (ref readonly var pixel in m_pixels.AsSpan(0, m_count))
        {
            int age = m_age - pixel.Delay;
            int past = age - pixel.Duration;
            if (past > 0 && (pixel.Drift == Vector2.Zero || past > 11)) continue;
            var p = pixel.Position - view;
            int x = (int)p.X, y = (int)p.Y;
            if (age <= 0)
            {
                frame.Rect(x, y, 2, 2, pixel.Colour);
                continue;
            }

            int colour = PixelSurface.Blend(pixel.Colour, glow, Math.Min(125, age * 24));
            colour = PixelSurface.Blend(colour, 0xfff5d8, Math.Min(180, age * 8));
            var trail = pixel.Previous - pixel.Position;
            for (int i = 1; i <= 3; i++)
            {
                var q = p + trail * (i * 0.22f);
                if ((uint)(int)q.X >= frame.Width || (uint)(int)q.Y >= frame.Height) continue;
                ref int tail = ref frame.Pixels[(int)q.Y * frame.Width + (int)q.X];
                tail = PixelSurface.Blend(tail, glow, 135 - i * 32);
            }
            if (past > 0) colour = PixelSurface.Blend(colour, 0x29140e, past * 21);
            int size = past > 4 || pixel.Spread < 0.42f ? 1 : 2;
            frame.Rect(x, y, size, size, colour);
        }
        frame.Glow((int)m_light.X - camera, (int)m_light.Y - cameraY, 36, 32, glow, (byte)(62 * Power));
    }
}
