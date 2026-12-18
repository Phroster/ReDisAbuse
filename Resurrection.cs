using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.ActorLighting;
using static Disabuse.Factory;

namespace Disabuse;

/// <summary>
/// The scanner feeds fragments of the saved pose into a rising band of light.
/// Freeze the room during the rebuild, then give the player a second to move.
/// </summary>
internal sealed class Resurrection
{
    private const int Cyan = 0x38e8ff, White = 0xdeffff, Release = 72;
    private readonly PixelSurface m_pose = new(Centre * 2, Feet + 12);
    private readonly int m_x, m_feet, m_handX, m_handY, m_top;
    private int m_age;

    public Resurrection(Factory game, MapObject station)
    {
        m_x = (int)game.X;
        m_feet = (int)game.Y + BootInset;
        m_handX = station.X - 18;
        m_handY = station.Y - 14;
        FactoryView.Pose(game, new PlayerPose(game), m_pose);
        m_top = Array.FindIndex(m_pose.Pixels, p => p != 0) / m_pose.Width;
    }

    public bool Rebuilding => m_age < Release;
    public bool Finished => m_age >= Release + 60;
    public void Advance() => m_age++;
    private float Power => Math.Clamp(Math.Min(m_age / 12f, (90 - m_age) / 30f), 0, 1);
    private int Scan => Math.Clamp(Feet - (m_age - 14) * (Feet - m_top) / 48, m_top, Feet);
    public LightSource? Light => Power > 0
        ? new LightSource(m_x, m_feet + Scan - Feet, 142, 96, new Vector3(0.28f, 1.3f, 1.65f) * Power)
        : null;

    public void DrawBody(PixelSurface figure)
    {
        int start = Scan * m_pose.Width;
        m_pose.Pixels.AsSpan(start).CopyTo(figure.Pixels.AsSpan(start));
    }

    public void Draw(PixelSurface frame, int cameraX, int cameraY)
    {
        if (Power <= 0) return;
        int x = m_x - cameraX, feet = m_feet - cameraY;
        int line = feet + Scan - Feet;
        var hand = new Vector2(m_handX - cameraX, m_handY - cameraY);
        frame.Glow((int)hand.X, (int)hand.Y, 26, 22, Cyan, (byte)(Power * 130));
        frame.Glow(x, feet, 64, 9, Cyan, (byte)(Power * 110));
        frame.Glow(x, line, 58, 16, Cyan, (byte)(Power * 83));
        float beam = Math.Clamp(Math.Min((m_age - 6) / 12f, (70 - m_age) / 10f), 0, 1);
        frame.Glow(x, line, 46, 3, White, (byte)(beam * 235));

        // Each fleck is a real armour pixel. Fan out from the reader and
        // converge on its final position just as the scan reaches that row.
        for (int row = m_top; row < Feet; row += 2)
        {
            float arrival = 14 + 48f * (Feet - row) / (Feet - m_top);
            if (m_age < arrival - 20 || m_age > arrival + 5) continue;
            for (int col = 0; col < m_pose.Width; col += 2)
            {
                int index = row * m_pose.Width + col;
                int pixel = m_pose.Pixels[index];
                if (pixel == 0) continue;
                float seed = (float)ParticleNoise.RandomUnit(index);
                float t = 1 - (arrival - m_age) / (12 + seed * 8);
                if (t <= 0) continue;
                var target = new Vector2(x + col - Centre, feet + row - Feet);
                float arc = 4 * t * (1 - t);
                var pos = target;
                if (t < 1)
                {
                    float drift = (index % 4 == 0 ? 1 : -1) * (12 + seed * 37);
                    pos = Vector2.Lerp(hand, target, t) + new Vector2(drift, -seed * 40) * arc;
                }
                int colour = PixelSurface.Blend(Cyan, White, (int)(180 * seed));
                float alpha = t < 1 ? t * 0.82f : 0.82f * (1 - (m_age - arrival) / 5);
                int size = seed < 0.5f || t >= 1 ? 2 : 1;
                for (int j = 0; j < size; j++)
                for (int i = 0; i < size; i++)
                {
                    int u = (int)pos.X + i, v = (int)pos.Y + j;
                    if ((uint)u >= Width || (uint)v >= Height) continue;
                    ref int dst = ref frame.Pixels[v * Width + u];
                    dst = PixelSurface.Blend(dst, colour, (int)(255 * alpha));
                }
            }
        }
    }
}
