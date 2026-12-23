using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// A tiny cloth mesh. A fourth arm can branch from the middle of a fork.
/// Only the last particle on each arm is fixed to the scenery.
/// </summary>
internal sealed class GutStrand
{
    private const int Links = 8, Capacity = 24, FadeTicks = 2 * 60;
    private readonly Vector2[] m_points, m_previous;
    private readonly float[] m_lengths;
    private readonly bool[] m_attached;
    private readonly Vector2 m_origin;
    private readonly float m_phase;
    private const int ShootTicks = 16;
    private readonly int m_branchRoot;
    private int m_age, m_fadeTicks;
    private bool m_sleeping;
    private readonly record struct Anchor(Vector2 Point, bool Rear);
    private readonly bool[] m_backWall;
    public bool Foreground { get; }

    private GutStrand(Vector2 origin, ReadOnlySpan<Anchor> anchors, int branchRoot, bool foreground, float kick)
    {
        m_origin = origin;
        m_branchRoot = branchRoot;
        m_backWall = new bool[anchors.Length];
        Foreground = foreground;
        m_phase = anchors[0].Point.X + anchors[0].Point.Y;
        m_lengths = new float[anchors.Length];
        m_attached = new bool[anchors.Length];
        m_points = new Vector2[1 + Links * anchors.Length];
        m_previous = new Vector2[m_points.Length];
        // Balance tension around the shared junction. A small amount of slack
        // lets the weight of the tissue pull it below the initial centre.
        var centre = Centre(anchors[..Math.Min(3, anchors.Length)]);
        var axis = Vector2.Normalize(anchors[0].Point - centre);
        var impulse = new Vector2(-axis.Y, axis.X) * kick;
        m_points[0] = centre;
        m_previous[0] = centre - impulse;
        for (int arm = 0; arm < anchors.Length; arm++)
        {
            m_attached[arm] = true;
            m_backWall[arm] = anchors[arm].Rear;
            int root = arm == 3 ? branchRoot : 0;
            var start = m_points[root];
            m_lengths[arm] = Vector2.Distance(start, anchors[arm].Point) * (1.03f + 0.012f * arm) / Links;
            for (int j = 1; j <= Links; j++)
            {
                int i = arm * Links + j;
                float t = j / (float)Links;
                m_points[i] = Vector2.Lerp(start, anchors[arm].Point, t);
                m_previous[i] = Vector2.Lerp(m_previous[root], anchors[arm].Point, t);
            }
        }
    }

    private static Vector2 Centre(ReadOnlySpan<Anchor> anchors)
    {
        var centre = Vector2.Zero;
        foreach (var anchor in anchors) centre += anchor.Point;
        return centre / anchors.Length;
    }

    private static bool Solid(MapDevices devices, Vector2 p) =>
        Map.Solid((int)p.X, (int)p.Y) || devices.StopsShot((int)p.X, (int)p.Y);

    private static bool BackWallAt(Vector2 point)
    {
        int x = (int)point.X, y = (int)point.Y;
        int tile = Map.Foreground[y / LevelMap.TileHeight][x / LevelMap.TileWidth];
        return Get($"steel{tile}").Opaque(x % LevelMap.TileWidth, y % LevelMap.TileHeight);
    }

    public static void Burst(List<GutStrand> strands, Factory game, int x, int y)
    {
        var origin = new Vector2(x, y);
        if (Solid(game.Devices, origin)) return;
        int seed = game.Tick * 397 + x * 31 + y;
        float Noise() => (float)ParticleNoise.RandomUnit(seed++);
        // Sample a fan rather than opposing rays. In a long corridor the
        // solid scenery behind the actors can catch an arm before the roof.
        bool fork = game.Training || Noise() < 0.85f;
        bool foreground = Noise() < 0.25f;
        // Both training bays have 214 pixels of headroom. Reach the ceiling
        // even from a floor kill and keep the fork off the rear scenery.
        int reach = game.Training ? 240 : 110 + (int)(Noise() * 88);
        int span = game.Training ? 260 : 140 + (int)(Noise() * 104);
        Span<Anchor> hits = stackalloc Anchor[18];
        int count = 0;
        bool allowRear = !game.Training && Noise() < 0.65f;
        float rotation = Noise() * MathF.Tau;
        for (int ray = 0; ray < hits.Length; ray++)
        {
            float angle = rotation + (ray + Noise() * 0.5f) * MathF.Tau / hits.Length;
            var step = new Vector2(MathF.Cos(angle), MathF.Sin(angle));
            int depth = 34 + (int)(Noise() * (reach - 36));
            bool shortRay = allowRear && step.Y < 0 && Noise() < 0.65f;
            for (int distance = 1; distance <= reach; distance++)
            {
                var point = origin + step * distance;
                if (Solid(game.Devices, point))
                {
                    if (distance >= 6) hits[count++] = new Anchor(point, false);
                    break;
                }
                if (!allowRear || distance != (shortRay ? depth : reach)) continue;
                if (!BackWallAt(point)) continue;
                hits[count++] = new Anchor(point, true);
                break;
            }
        }

        // Prefer broad triangles with a floor or side anchor. Fall back to a
        // single span in cramped passages where a fork would fold onto itself.
        Span<Anchor> anchors = stackalloc Anchor[4];
        int arms = 0;
        float best = 0;
        for (int i = 0; i < count; i++)
        for (int j = i + 1; j < count; j++)
        {
            var a = hits[i].Point;
            var b = hits[j].Point;
            float ab = Vector2.Distance(a, b);
            if (ab < 38 || ab > span) continue;
            bool bothRear = hits[i].Rear && hits[j].Rear;
            // A long floor-to-floor span sinks into the tiles. Prefer a raised end.
            float pairScore = ab + (Math.Min(a.Y, b.Y) < y ? span : 0);
            if (arms < 3 && !bothRear && pairScore > best)
            {
                anchors[0] = hits[i];
                anchors[1] = hits[j];
                arms = 2;
                best = pairScore;
            }
            if (!fork) continue;
            for (int k = j + 1; k < count; k++)
            {
                var c = hits[k].Point;
                if (bothRear && hits[k].Rear) continue;
                float ac = Vector2.Distance(a, c), bc = Vector2.Distance(b, c);
                if (ac < 38 || bc < 38 || ac > span || bc > span) continue;
                float area = MathF.Abs((b.X - a.X) * (c.Y - a.Y) - (b.Y - a.Y) * (c.X - a.X));
                if (area < Math.Max(ab, Math.Max(ac, bc)) * 34) continue;
                float score = area * (0.5f + Noise());
                if (score <= best) continue;
                best = score;
                anchors[0] = hits[i];
                anchors[1] = hits[j];
                anchors[2] = hits[k];
                arms = 3;
            }
        }
        if (arms == 0) return;
        // In tall rooms the ceiling can be out of reach. Catch a low span on
        // the rear wall, keeping the nearer solid anchor and the original length limits.
        if (arms == 2 && anchors[0].Point.Y >= y && anchors[1].Point.Y >= y)
        {
            if (anchors[0].Rear || (!anchors[1].Rear &&
                Vector2.DistanceSquared(origin, anchors[1].Point) < Vector2.DistanceSquared(origin, anchors[0].Point)))
                (anchors[0], anchors[1]) = (anchors[1], anchors[0]);
            var step = Vector2.Normalize(new Vector2(Noise() - 0.5f, -1));
            Anchor raised = default;
            for (int d = 1; d <= reach; d++)
            {
                var point = origin + step * d;
                bool solid = Solid(game.Devices, point);
                if (d >= 38 && Vector2.Distance(point, anchors[0].Point) <= span && (solid || BackWallAt(point)))
                    raised = new Anchor(point, !solid);
                if (solid) break;
            }
            if (raised != default) anchors[1] = raised;
        }
        int branchRoot = 0;
        if (arms == 3 && Noise() < 0.28f)
        {
            // Pick a free anchor roughly perpendicular to a long arm. Share
            // its middle particle so tension travels through both junctions.
            var centre = Centre(anchors[..3]);
            float bestBranch = 0;
            foreach (var hit in hits[..count])
            {
                bool spaced = true;
                foreach (var anchor in anchors[..3])
                {
                    float gap = Vector2.Distance(anchor.Point, hit.Point);
                    if (gap < 38 || gap > span) spaced = false;
                }
                if (!spaced) continue;
                for (int arm = 0; arm < 3; arm++)
                {
                    var axis = anchors[arm].Point - centre;
                    var joint = centre + axis * 0.5f;
                    var branch = hit.Point - joint;
                    if (axis.Length() < 54 || branch.Length() < 36 || branch.Length() > reach) continue;
                    float alignment = MathF.Abs(Vector2.Dot(Vector2.Normalize(axis), Vector2.Normalize(branch)));
                    if (alignment > 0.68f) continue;
                    float score = axis.Length() * (1 - alignment);
                    // Trace inwards since the anchor itself can be solid.
                    if (score <= bestBranch || !game.ClearPath((int)hit.Point.X, (int)hit.Point.Y,
                            (int)joint.X, (int)joint.Y)) continue;
                    bestBranch = score;
                    branchRoot = arm * Links + Links / 2;
                    anchors[3] = hit;
                }
            }
            if (branchRoot != 0) arms++;
        }
        strands.Add(new GutStrand(origin, anchors[..arms], branchRoot, foreground, Noise() < 0.5f ? -4 : 4));
    }

    private bool Pinned(int i) => i > 0 && i % Links == 0 && m_attached[i / Links - 1];

    public void Stir(SteamWake wake)
    {
        if (m_sleeping) return;
        var centre = new Vector2(wake.X, wake.Y);
        float radius = wake.Projectile ? 23 : 54;
        var push = new Vector2(wake.Dx, wake.Dy) * (wake.Projectile ? 0.045f : 0.14f);
        for (int i = 0; i < m_points.Length; i++)
        {
            if (Pinned(i)) continue;
            float weight = 1 - Vector2.DistanceSquared(centre, m_points[i]) / (radius * radius);
            if (weight > 0) m_previous[i] -= push * weight * weight;
        }
    }

    private int Parent(int i)
    {
        if (i == 3 * Links + 1) return m_branchRoot;
        return (i - 1) % Links == 0 ? 0 : i - 1;
    }

    public static void UpdateAll(List<GutStrand> strands, MapDevices devices, int cx, int cy)
    {
        // Count supported sets newest first. A fade already in progress finishes
        // even if another set loses its last anchor in the meantime.
        int kept = 0;
        for (int i = strands.Count - 1; i >= 0; i--)
        {
            var strand = strands[i];
            if (!strand.Supported(devices))
            {
                strands.RemoveAt(i);
                continue;
            }
            if (strand.m_fadeTicks > 0 || kept >= Capacity)
            {
                if (++strand.m_fadeTicks >= FadeTicks)
                {
                    strands.RemoveAt(i);
                    continue;
                }
            }
            else kept++;

            strand.m_age++;
            strand.m_sleeping = !strand.NearCamera(cx, cy);
            if (!strand.m_sleeping) strand.Simulate(devices);
        }
    }

    private bool NearCamera(int cx, int cy) =>
        Math.Abs(m_origin.X - cx - Factory.Width / 2) <= Factory.Width / 2 + 270 &&
        Math.Abs(m_origin.Y - cy - Factory.Height / 2) <= Factory.Height / 2 + 270;

    private bool Supported(MapDevices devices)
    {
        // A door can open or a floor plate can give way. The released end
        // hangs from the remaining anchors instead of sticking to empty air.
        bool supported = false;
        for (int arm = 0; arm < m_attached.Length; arm++)
        {
            if (!m_attached[arm]) continue;
            m_attached[arm] = m_backWall[arm] || Solid(devices, m_points[(arm + 1) * Links]);
            supported |= m_attached[arm];
        }
        return supported;
    }

    private void Simulate(MapDevices devices)
    {
        for (int i = 0; i < m_points.Length; i++)
        {
            if (Pinned(i)) continue;
            var p = m_points[i];
            var velocity = (p - m_previous[i]) * 0.96f;
            m_previous[i] = p;
            float drift = MathF.Sin(m_phase + m_age * 0.085f + i * 0.25f) * 0.018f;
            m_points[i] += velocity + new Vector2(drift, 0.11f);
        }
        for (int pass = 0; pass < 5; pass++)
        for (int i = 1; i < m_points.Length; i++)
        {
            int parent = Parent(i);
            var delta = m_points[i] - m_points[parent];
            float distance = delta.Length();
            float length = m_lengths[(i - 1) / Links];
            if (distance <= length) continue;
            var correction = delta * (1 - length / distance);
            bool pinned = Pinned(i);
            m_points[parent] += correction * (pinned ? 1 : 0.5f);
            if (!pinned) m_points[i] -= correction * 0.5f;
        }
        for (int i = 0; i < m_points.Length; i++)
            if (!Pinned(i) && Solid(devices, m_points[i])) m_points[i] = m_previous[i];
    }

    public void Draw(PixelSurface frame, int cx, int cy, MapDevices devices)
    {
        if (!NearCamera(cx, cy)) return;
        var camera = new Vector2(cx, cy);
        float reach = Math.Min(1, (m_age + 1) / (float)ShootTicks);
        float branchReach = Math.Clamp(reach * 2 - 1, 0, 1);
        var joint = Vector2.Lerp(m_origin, m_points[m_branchRoot], reach);
        int fade = 255 * (FadeTicks - m_fadeTicks) / FadeTicks;
        Vector2 Point(int i) => (i > 3 * Links
            ? Vector2.Lerp(joint, m_points[i], branchReach)
            : Vector2.Lerp(m_origin, m_points[i], reach)) - camera;

        for (int i = 1; i < m_points.Length; i++)
        {
            int arm = (i - 1) / Links;
            if (arm == 3 && branchReach == 0) break;
            bool attached = m_attached[arm] && reach == 1;
            var a = Point(Parent(i));
            var b = Point(i);
            int steps = Math.Max(1, (int)MathF.Ceiling(Vector2.Distance(a, b)));
            for (int j = 0; j <= steps; j++)
            {
                float t = j / (float)steps;
                var p = Vector2.Lerp(a, b, t);
                float u = (i - 1) % Links + t;
                // Deform the same folds with the mesh instead of shimmering in screen space.
                float phase = m_phase + (i - 1 + t) * 2.7f;
                float swell = MathF.Max(0, MathF.Sin(phase));
                float radius = 1.65f + swell * swell * 1.15f + MathF.Max(0, 1 - u) * 1.7f;
                float contact = attached ? Math.Clamp((u - Links + 1.6f) / 1.3f, 0, 1) : 0;
                Stamp((int)p.X, (int)p.Y, radius, MathF.Sin(phase * 3.2f), contact);
            }
        }

        void Stamp(int x, int y, float radius, float fold, float contact)
        {
            int r = (int)radius;
            float rr = radius * radius;
            for (int v = -r; v <= r; v++)
            for (int u = -r; u <= r; u++)
            {
                if ((uint)(x + u) >= frame.Width || (uint)(y + v) >= frame.Height) continue;
                int d = u * u + v * v;
                if (d > rr) continue;
                // Even the near layer tucks behind the lip of solid scenery.
                int wx = cx + x + u, wy = cy + y + v;
                if (Map.Solid(wx, wy) || contact > 0 && devices.StopsShot(wx, wy)) continue;
                float light = 1 - d / rr - (u + v) * 0.18f;
                int colour = light < 0.18f ? 0x210712 : light < 0.52f ? 0x440a17 :
                    light > 0.94f && fold > 0.68f ? 0xb84a48 : fold < -0.45f ? 0x600d19 : 0x811724;
                if (contact > 0) colour = PixelSurface.Blend(colour, 0x17050c, (int)(contact * 240));
                ref int pixel = ref frame.Pixels[(y + v) * frame.Width + x + u];
                pixel = fade == 255 ? unchecked((int)0xff000000) | colour : PixelSurface.Blend(pixel, colour, fade);
            }
        }
    }
}
