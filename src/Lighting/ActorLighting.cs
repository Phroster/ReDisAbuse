using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// Each visible figure has one silhouette for edge lighting and projection.
/// All visible sources shade the figure. The two strongest eligible lights
/// project onto walls, while recessed lamps cast short shadows towards the viewer.
/// </summary>
internal sealed class ActorLighting
{
    // Leave room for the six-pixel lighting samples around a 120px dive or 90px fall.
    public const int Centre = 80, Feet = 100;
    private const int Span = 320, Origin = Span / 2;
    private readonly byte[] m_shadow = new byte[Span * Span];
    private readonly int[] m_floor = new int[Span];
    private readonly List<(Vector2 Direction, Vector3 Colour, float Middle, Vector2 Gradient)> m_lights = new(12);
    private readonly List<(int X, int Y, float Strength)> m_backLights = new(4);
    private readonly (int Index, Vector2 Direction, float Weight)[] m_casters = new (int, Vector2, float)[3];
    private float m_opacity;
    private int? m_bodyAlpha;
    private Vector3? m_armourAmbient;
    private int m_x, m_y, m_height, m_inset, m_contactRadius;
    private bool m_grounded, m_mounted;
    private int m_roundRadius;
    public PixelSurface Silhouette { get; } = new(Centre * 2, Feet + 12);

    public void Begin(int x, int y, int centreHeight, bool grounded, int inset, int? bodyAlpha, int contactRadius,
        int roundRadius, bool mounted, Vector3? armourAmbient)
    {
        m_x = x;
        m_y = y;
        m_height = centreHeight;
        m_inset = inset;
        m_grounded = grounded;
        m_bodyAlpha = bodyAlpha;
        m_armourAmbient = armourAmbient;
        m_contactRadius = contactRadius;
        m_mounted = mounted;
        m_roundRadius = roundRadius;
        m_lights.Clear();
        m_backLights.Clear();
        Array.Clear(Silhouette.Pixels);
        for (int i = 0; i < m_casters.Length; i++) m_casters[i] = (-1, default, 0);
    }

    public void AddContact(AmbientOcclusion occlusion)
    {
        if (m_mounted)
        {
            // A shallow, soft contact shadow stays behind the fixture even
            // when no moving light reaches it.
            occlusion.Attachment(m_x, m_y - m_height, m_roundRadius > 0 ? m_roundRadius : 19,
                m_height, m_bodyAlpha ?? 255);
            return;
        }
        if (!m_grounded || m_bodyAlpha.HasValue) return;
        // Follow the local tread on ramps. Lift decks have no fixed collision tile.
        int floor = m_y;
        if (Map.Solid(m_x, m_y) && !Map.Solid(m_x, m_y - 1))
        {
            while (floor > m_y - 6 && Map.Solid(m_x + 10, floor - 1)) floor--;
            while (floor < m_y + 6 && !Map.Solid(m_x + 10, floor)) floor++;
        }
        occlusion.Contact(m_x, m_y + m_inset, (floor - m_y) / 10f);
    }

    public void Consider(int index, LightSource light, MapDevices devices)
    {
        int y = m_y + m_inset - m_height;
        if (Math.Abs(light.X - m_x) > light.Rx + 22 || Math.Abs(light.Y - y) > light.Ry + 22) return;

        // Sample across the figure. A foot can be catching light from the floor
        // even when the head is behind a shutter.
        float Sample(int x, int v) => light.SampleAt(Map, x, v) * LevelLighting.Transmission(light, x, v, devices);
        float centre = Sample(m_x, y);
        float left = Sample(m_x - 18, y), right = Sample(m_x + 18, y);
        float top = Sample(m_x, y - 20), bottom = Sample(m_x, y + 20);
        float weight = (centre * 4 + left + right + top + bottom) * 0.125f;
        if (weight <= 0) return;
        var offset = new Vector2(light.X - m_x, light.Y - y);
        var direction = offset / MathF.Sqrt(offset.LengthSquared() + 144);
        m_lights.Add((direction, light.Colour, centre, new Vector2((right - left) / 36, (bottom - top) / 40)));

        // Keep the illumination above, but only project shadows from visible sources.
        if (light.FillOnly || m_bodyAlpha.HasValue && !m_mounted) return;

        // Recessed lamps shine out towards the viewer. They can shade the
        // tread but cannot project the figure back onto their own wall.
        if (light.Emitter is LightSource.GreenStrip or LightSource.PanelButton)
        {
            if (m_inset > 0 && light.Y < m_y && bottom > 0)
                m_backLights.Add((light.X, light.Y, bottom * light.Power));
            return;
        }

        weight *= Vector3.Dot(light.Colour, new Vector3(0.3f, 0.5f, 0.2f));
        for (int i = 0; i < m_casters.Length; i++)
        {
            if (weight <= m_casters[i].Weight) continue;
            for (int j = m_casters.Length - 1; j > i; j--) m_casters[j] = m_casters[j - 1];
            m_casters[i] = (index, direction, weight);
            break;
        }
    }

    public bool Project(int index, MapDevices devices)
    {
        int slot = m_casters[0].Index == index ? 0 : m_casters[1].Index == index ? 1 : -1;
        if (slot < 0) return false;
        // Fade through a tie with the runner-up so a new direction never pops
        // into view. This remains deterministic when paused or capturing at 30 Hz.
        float t = Math.Clamp((m_casters[slot].Weight - m_casters[2].Weight) / 0.14f, 0, 1);
        m_opacity = t * t * (3 - 2 * t);
        if (m_mounted) m_opacity *= (m_bodyAlpha ?? 255) / 255f;
        if (m_opacity == 0) return false;
        Array.Clear(m_shadow);
        var light = m_casters[slot].Direction;
        int px = m_x, py = m_y;
        const int releaseHeight = 24;
        int floor = py;
        if (m_mounted) floor += releaseHeight;
        else if (!m_grounded)
        {
            while (floor - py < releaseHeight && !Map.Solid(px, floor) && !devices.Terrain.Contains(px, floor)) floor++;
            foreach (var deck in devices.Lifts)
                if (deck.Over(px) && deck.Y >= py) floor = Math.Min(floor, deck.Y);
        }
        // As the boots lift, release the whole silhouette from the tread.
        // Leaving the feet pinned to the floor stretches a jump into a column.
        float lift = (floor - py) / (float)releaseHeight;
        lift *= lift * (3 - 2 * lift);
        if (lift < 1) TraceTread(px, py, floor, devices.Terrain);

        float across = -light.X * 1.28f;
        float wallScale = 1.42f + 0.52f * light.Y;
        float depth = 0.48f + 0.24f * light.Y;
        float hips = Math.Max(34, 11 / depth);
        for (int j = 0; j < Feet; j++)
        {
            float h = Feet - 1 - j;
            // The near edge is the lip of the floor. Beyond the back edge the
            // silhouette continues up the wall, stretching for low lights.
            float rear = h * depth;
            float vertical = rear < 11 ? m_inset * (1 - rear / 11) : -(rear - 11) / depth * wallScale;
            // On the wall, keep the head and shoulders roughly in line above
            // the hips. A full-height shear smears the outline into a streak.
            float reach = h - 0.78f * Math.Max(0, h - hips);
            int offset = (int)(across * (reach + lift * (30 - reach)));
            int radius = rear < 11 && lift < 0.5f ? 2 : 1;
            float tread = (1 - Math.Clamp((rear - 11) / 15, 0, 1)) * (1 - lift);
            vertical += lift * (m_inset - h * 1.08f - light.Y * 16 - vertical);
            if (m_mounted)
            {
                // Little clearance behind a wall fixture. Keep the projection
                // close to its housing, even for a grazing light.
                offset = (int)(-light.X * 15);
                vertical = -h - light.Y * 12;
            }
            for (int i = 0; i < Silhouette.Width; i++)
            {
                if (Silhouette.Pixels[j * Silhouette.Width + i] == 0) continue;
                int x = Origin + i - Centre + offset;
                if (x < 3 || x >= Span - 3) continue;
                int y = Origin + (int)(vertical + m_floor[x] * tread);
                if (y < 3 || y >= Span - 3) continue;
                for (int dy = -radius; dy <= radius; dy++)
                    Array.Fill(m_shadow, (byte)1, (y + dy) * Span + x - radius, radius * 2 + 1);
            }
        }
        return true;
    }

    private void TraceTread(int px, int py, int floor, BreakableTerrain deck)
    {
        m_floor[Origin] = floor - py;
        for (int side = -1; side <= 1; side += 2)
        {
            int level = floor;
            for (int i = Origin + side; i > 0 && i < Span; i += side)
            {
                int x = px + i - Origin;
                if (Map.Solid(x, level - 1) || deck.Contains(x, level - 1)) level--;
                else if (!Map.Solid(x, level) && !deck.Contains(x, level)) level++;
                m_floor[i] = Math.Clamp(level - py, -64, 112);
            }
        }
    }

    public float Transmission(int x, int y, float strength, ref float wallShadow)
    {
        int dx = x - m_x, dy = y - m_y;
        if (Math.Abs(dx) >= Origin - 4 || Math.Abs(dy) >= Origin - 4) return 1;
        int at = (dy + Origin) * Span + dx + Origin;
        int coverage = m_shadow[at] * 4 + m_shadow[at - 3] + m_shadow[at + 3] +
            m_shadow[at - 3 * Span] + m_shadow[at + 3 * Span];
        float blocked = 0.11f * coverage * m_opacity;
        // Keep the silhouette visible through overlapping pools of light. Fade
        // the extra contrast out at the floor and towards the edge of the lamp.
        if (blocked > 0 && (dy < 0 || m_mounted))
        {
            float wall = (m_mounted ? 1 : Math.Min(1, -dy / 10f)) * Math.Min(1, strength * 12);
            wallShadow = Math.Max(wallShadow, blocked * wall * 0.56f);
        }
        return 1 - blocked;
    }

    public void DrawForwardShadow(PixelSurface target, int cameraX, int cameraY, BreakableTerrain deck)
    {
        if (m_backLights.Count == 0) return;
        int floor = m_y;
        while (floor < m_y + 12 && !Map.Solid(m_x, floor) && !deck.Contains(m_x, floor)) floor++;
        int lift = floor - m_y;
        if (lift >= 12) return;
        TraceTread(m_x, m_y, floor, deck);

        // Only the first few rows of the projection fit between the boots
        // and the front lip. Trace each row back through the posed ankles.
        const int depth = 7, span = 96;
        Span<float> row = stackalloc float[span * 2];
        for (int v = 0; v < depth; v++)
        {
            row.Clear();
            float fraction = v / (11f + v);
            bool contact = v == 0 && m_grounded;
            foreach (var lamp in m_backLights)
            {
                // Foreshorten the legs into the tread. Sample a band so
                // both feet can leave the ground mid-stride without a pop.
                float h = Math.Max(32, floor + m_inset - lamp.Y) * fraction - lift;
                if (h <= -1 || h >= Feet - 2) continue;
                int source = (Feet - 1 - (int)h) * Silhouette.Width;
                float strength = lamp.Strength * Math.Min(1, h + 1);
                float upperStrength = contact ? strength : strength * 0.55f;
                for (int u = -span; u < span; u++)
                {
                    int sx = Centre + u + (int)MathF.Round((lamp.X - m_x - u) * fraction);
                    if ((uint)sx >= Silhouette.Width) continue;
                    int at = source + sx;
                    float shade = Silhouette.Pixels[at] != 0 ? strength :
                        Silhouette.Pixels[at - 2 * Silhouette.Width] != 0 ? upperStrength : 0;
                    row[span + u] = Math.Max(row[span + u], shade);
                }
            }

            // Broaden the penumbra and fade it towards the viewer.
            int radius = 1 + v / 2;
            float opacity = 120 * (1 - v * v / (float)(depth * depth)) / (2 * radius + 1);
            float coverage = 0;
            for (int i = 0; i < row.Length; i++)
            {
                coverage += row[i];
                if (i > radius * 2) coverage -= row[i - radius * 2 - 1];
                if (coverage < 0.01f) continue;
                int dx = i - radius - span;
                int tread = m_y + m_floor[Origin + dx];
                if (!Map.Solid(m_x + dx, tread) && !deck.Contains(m_x + dx, tread)) continue;
                int x = m_x + dx - cameraX, y = tread + m_inset + v - cameraY;
                if ((uint)x >= target.Width || (uint)y >= target.Height) continue;
                // One sole sits a source pixel higher in the standing poses.
                // Tuck the contact row under both boots before drawing the figure.
                int top = contact ? Math.Max(0, y - 2) : y;
                for (int j = top; j <= y; j++)
                {
                    int at = j * target.Width + x;
                    target.Pixels[at] = PixelSurface.Blend(target.Pixels[at], 0, (int)(opacity * coverage));
                }
            }
        }
    }

    private void DrawContact(PixelSurface target, int x, int y, int opacity)
    {
        int radius = m_contactRadius, depth = Math.Min(6, 2 + radius / 5);
        for (int row = Math.Max(0, y - depth); row < Math.Min(target.Height, y + depth); row++)
        for (int col = Math.Max(0, x - radius); col < Math.Min(target.Width, x + radius); col++)
        {
            float dx = (col - x) / (float)radius, dy = (row - y) / (float)depth;
            float weight = 1 - dx * dx - dy * dy;
            if (weight <= 0) continue;
            int index = row * target.Width + col;
            target.Pixels[index] = PixelSurface.Blend(target.Pixels[index], 0, (int)(opacity * 0.42f * weight));
        }
    }

    public void Draw(PixelSurface target, int cameraX, int cameraY)
    {
        int px = m_x - cameraX, py = m_y + m_inset - cameraY;
        if (m_grounded && (m_bodyAlpha.HasValue || m_height >= 36))
            DrawContact(target, px, py, m_bodyAlpha ?? 255);
        var figure = Silhouette;
        int stride = figure.Width;
        for (int j = 0; j < figure.Height; j++)
        for (int i = 0; i < stride; i++)
        {
            int k = j * stride + i;
            int pixel = figure.Pixels[k];
            if (pixel == 0) continue;
            int x = px + i - Centre, y = py + j - Feet;
            if ((uint)x >= target.Width || (uint)y >= target.Height) continue;
            var normal = new Vector2(0, 0);
            // Estimate the edge normal at three distances to catch fine and broad features.
            for (int r = 2; r <= 6; r += 2)
            {
                normal.X += Solid(k - r) - Solid(k + r);
                normal.Y += Solid(k - r * stride) - Solid(k + r * stride);
            }
            normal /= 3;
            var diffuse = Vector3.Zero;
            var rim = Vector3.Zero;
            var position = new Vector2(i - Centre, j - Feet + m_height);
            // Combine the dome's surface normal with the original bevels,
            // spikes and barrel so highlights roll across the whole face.
            if (m_roundRadius > 0)
                normal = normal * 0.55f + Vector2.Clamp(position / m_roundRadius, -Vector2.One, Vector2.One) * 0.85f;
            foreach (var source in m_lights)
            {
                float intensity = Math.Clamp(source.Middle + Vector2.Dot(position, source.Gradient), 0, 1);
                float facing = Math.Clamp(Vector2.Dot(normal, source.Direction), 0, 1);
                var colour = source.Colour * intensity;
                diffuse += colour * (0.19f + 0.8f * facing);
                rim += colour * facing;
            }
            var ambient = new Vector3(0.53f, 0.59f, 0.68f);
            if (m_armourAmbient is { } room)
            {
                // Let the room colour the dark plates while preserving the visor and gun highlights.
                int grey = ((pixel >> 16 & 255) + 2 * (pixel >> 8 & 255) + (pixel & 255)) / 4;
                float highlight = Math.Clamp((grey - 50) / 85f, 0, 1);
                ambient = Vector3.Lerp(room, ambient, 0.52f + 0.48f * highlight);
                int mix = Math.Clamp((86 - grey) * 3, 0, 155);
                if (mix > 0) pixel = PixelSurface.Blend(pixel, grey * 0x010101 + 0x0a0e10, mix);
            }
            var gain = ambient + LevelLighting.Compress(diffuse);
            if (m_roundRadius > 0)
            {
                float r2 = Math.Min(1, position.LengthSquared() / (m_roundRadius * m_roundRadius));
                gain *= 1 - 0.24f * r2;
            }
            rim = LevelLighting.Compress(rim) * 48;
            int lit = LevelLighting.Tint(pixel, gain, 0);
            int shaded = unchecked((int)0xff000000) |
                Math.Min(255, (lit >> 16 & 255) + (int)rim.X) << 16 |
                Math.Min(255, (lit >> 8 & 255) + (int)rim.Y) << 8 |
                Math.Min(255, (lit & 255) + (int)rim.Z);
            int at = y * target.Width + x;
            target.Pixels[at] = m_bodyAlpha is < 255 ? PixelSurface.Blend(target.Pixels[at], shaded, m_bodyAlpha.Value) : shaded;
        }
        float reflection = m_bodyAlpha is int alpha ? 0.55f * alpha / 255 : 1;
        foreach (var patch in WetFloor.Patches)
            patch.Reflect(target, figure, m_x, m_y, m_inset, cameraX, cameraY, reflection);

        int Solid(int index) => (uint)index < figure.Pixels.Length && figure.Pixels[index] != 0 ? 1 : 0;
    }
}
