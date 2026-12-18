using System.Numerics;
using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// A small world-space velocity and density field per outlet. Each cell covers
/// four render pixels. Positive Y is upwards from the lip of the grille.
/// </summary>
internal sealed class SteamFlow
{
    private const int W = 49, H = 32, Cell = 4, Mid = W / 2;
    private Vector3[] m_field = new Vector3[W * H];
    private Vector3[] m_next = new Vector3[W * H];
    private readonly float[] m_divergence = new float[W * H];
    private readonly float[] m_pressure = new float[W * H];
    private readonly int m_x, m_y;
    private readonly float m_phase;
    private bool m_active;
    private int m_gustTick;
    private float m_gust;

    public SteamFlow(int x, int y)
    {
        m_x = x;
        m_y = y;
        m_phase = (float)ParticleNoise.RandomUnit(x + 8192 * y) * MathF.Tau;
    }

    public void Update(Factory game, float speed, List<SteamWake> wakes, bool reset)
    {
        int tick = game.Tick;
        int u = m_x - (int)game.Camera, v = m_y - (int)game.CameraY;
        if (u < -144 || u > Factory.Width + 144 || v < -48 || v > Factory.Height + 180)
        {
            m_active = false;
            return;
        }
        if (reset || !m_active)
        {
            m_active = true;
            m_gust = 0;
            Array.Clear(m_pressure);
            Array.Clear(m_field);
            Array.Clear(m_next);
            // Start with an established column when entering a room or teleporting.
            for (int j = 0; j < H - 1; j++)
            for (int i = 1; i < W - 1; i++)
            {
                float dx = (i - Mid - MathF.Sin(j * 0.19f + m_phase) * j * 0.05f) / (2 + j * 0.14f);
                m_field[j * W + i] = new Vector3(0, 0.38f, MathF.Exp(-dx * dx - j * 0.07f));
            }
        }

        // The pressure front travels along a corridor, losing strength with distance.
        foreach (var door in game.Devices.Gates)
        {
            int dx = m_x - door.X;
            if (!game.Devices.StartedOpening(door, tick) || Math.Abs(dx) >= 320 || Math.Abs(door.Y - m_y) > 56) continue;
            m_gustTick = tick + Math.Abs(dx) / 14;
            m_gust = Math.Sign(dx) * (1 - Math.Abs(dx) / 420f);
        }

        if (game.Transfer is { Age: Teleport.Crossing } transfer)
        {
            int dx = m_x - transfer.Destination.X;
            if (Math.Abs(dx) < 300 && Math.Abs(transfer.Destination.Y - m_y) < 88)
            {
                m_gustTick = tick + Math.Abs(dx) / 18;
                m_gust = Math.Sign(dx) * (1 - Math.Abs(dx) / 300f);
            }
        }
        float age = (tick - m_gustTick) / 20f;
        float gust = age is >= 0 and < 1 ? MathF.Sin(age * MathF.PI) * m_gust : 0;
        float time = tick / 60f;
        float fan = Foundry.FanDraft(m_x, m_y, game.Devices);
        float drift = 0.04f * MathF.Sin(time * 1.53f + m_phase) + 0.03f * MathF.Sin(time * 2.73f + 3 * m_phase);
        Span<float> vertical = stackalloc float[W];
        for (int i = 1; i < W - 1; i++)
            vertical[i] = 0.05f * MathF.Sin(i * 0.42f - time * 2.2f + m_phase);

        for (int j = 1; j < H - 1; j++)
        {
            float curl = 0.024f * MathF.Sin(j * 0.48f - time * 4 + m_phase);
            float draft = gust * Math.Max(0, 1 - Math.Abs(j - 9) * 0.06f);
            // Fresh steam rises vertically before the fan catches the plume.
            float crosswind = fan * Math.Clamp((j - 2) / 16f, 0, 1);
            for (int i = 1; i < W - 1; i++)
            {
                int k = j * W + i;
                var prev = m_field[k];
                var flow = Sample(i - prev.X, j - prev.Y);
                flow.X = 0.87f * flow.X + 0.13f * drift + curl + 0.36f * draft + crosswind;
                flow.Y = 0.88f * flow.Y + 0.043f + 0.028f * flow.Z + vertical[i] + 0.09f * Math.Abs(draft);
                flow.Z *= 0.979f;
                m_next[k] = flow;
            }
        }

        if (speed != 0) Wake((float)game.X, (float)game.Y - 21, speed, 0);
        foreach (var wake in wakes)
        {
            // Sample each segment halfway along its path, so fast shots leave a continuous wake.
            float strength = wake.Projectile ? 0.65f : 0.5f;
            Wake(wake.X - wake.Dx * 0.5f, wake.Y - wake.Dy * 0.5f,
                wake.Dx * strength, wake.Dy * strength, wake.Projectile);
        }

        // Inject fresh vapour through the slots, then relax the pressure so
        // displaced steam rolls around the wake instead of collapsing into it.
        float feed = 0.87f + 0.12f * MathF.Sin(6 * time + m_phase);
        for (int i = -2; i <= 2; i++)
            m_next[Mid + i] = new Vector3(0, 0.58f, feed * (1 - 0.14f * i * i));
        Project();
        (m_field, m_next) = (m_next, m_field);
    }

    private void Wake(float x, float y, float vx, float vy, bool projectile = false)
    {
        // A narrow impulse along a bolt's path. Bodies displace a taller column of air.
        int rx = projectile ? 4 : 7, ry = projectile ? 4 : 10;
        float cx = Mid + (x - m_x) / Cell, cy = (m_y - y) / Cell;
        if (cx <= -rx || cx >= W + rx || cy <= -ry || cy >= H + ry) return;
        int right = Math.Min(W - 2, (int)cx + rx), top = Math.Min(H - 2, (int)cy + ry);
        for (int j = Math.Max(1, (int)cy - ry); j <= top; j++)
        for (int i = Math.Max(1, (int)cx - rx); i <= right; i++)
        {
            float dx = i - cx, dy = j - cy;
            float weight = 1 - dx * dx / (rx * rx) - dy * dy / (ry * ry);
            if (weight <= 0) continue;
            ref var flow = ref m_next[j * W + i];
            flow.X += 0.12f * vx * weight;
            flow.Y -= (0.12f * vy + 0.016f * vx * dx) * weight;
        }
    }

    private Vector3 Sample(float x, float y)
    {
        x = Math.Clamp(x, 0, W - 1.01f);
        y = Math.Clamp(y, 0, H - 1.01f);
        int k = (int)y * W + (int)x;
        float t = x - (int)x;
        return Vector3.Lerp(Vector3.Lerp(m_field[k], m_field[k + 1], t),
            Vector3.Lerp(m_field[k + W], m_field[k + W + 1], t), y - (int)y);
    }

    private void Project()
    {
        for (int j = 1; j < H - 1; j++)
        for (int k = j * W + 1; k < j * W + W - 1; k++)
            m_divergence[k] = 0.5f * (m_next[k + 1].X - m_next[k - 1].X + m_next[k + W].Y - m_next[k - W].Y);

        var p = m_pressure;
        for (int pass = 0; pass < 4; pass++)
        for (int j = 1; j < H - 1; j++)
        for (int k = j * W + 1; k < j * W + W - 1; k++)
            p[k] = 0.25f * (p[k - 1] + p[k + 1] + p[k - W] + p[k + W] - m_divergence[k]);

        for (int j = 1; j < H - 1; j++)
        for (int k = j * W + 1; k < j * W + W - 1; k++)
        {
            m_next[k].X -= 0.5f * (p[k + 1] - p[k - 1]);
            m_next[k].Y -= 0.5f * (p[k + W] - p[k - W]);
        }
    }

    public void Draw(PixelSurface frame, LevelLighting lighting, int cx, int cy)
    {
        if (!m_active) return;
        int left = m_x - cx - Mid * Cell, bottom = m_y - cy - 1;
        for (int j = 0; j < H - 1; j++)
        for (int i = 0; i < W - 1; i++)
        {
            int k = j * W + i;
            float a = m_field[k].Z, b = m_field[k + 1].Z;
            float c = m_field[k + W].Z, d = m_field[k + W + 1].Z;
            if (a + b + c + d < 0.018f) continue;
            for (int row = 0; row < Cell; row++)
            {
                int y = bottom - j * Cell - row;
                if ((uint)y >= frame.Height) continue;
                float t = row / (float)Cell;
                float start = a + (c - a) * t, end = b + (d - b) * t;
                for (int col = 0; col < Cell; col++)
                {
                    int x = left + i * Cell + col;
                    if ((uint)x >= frame.Width) continue;
                    int alpha = (int)(137 * (start + (end - start) * (col / (float)Cell)));
                    if (alpha == 0 || (j >= 2 && FactoryArt.Map.Solid(cx + x, cy + y))) continue;
                    int index = y * frame.Width + x;
                    int lit = lighting.Smoke(cx + x, cy + y, 0xb6c9d6);
                    frame.Pixels[index] = PixelSurface.Blend(frame.Pixels[index], lit, alpha);
                }
            }
        }
    }
}
