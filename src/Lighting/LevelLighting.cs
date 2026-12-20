using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.Factory;
using static Disabuse.LightSource;

namespace Disabuse;

/// <summary>
/// Accumulate light in a world-aligned grid, then interpolate at render resolution.
/// Each figure receives all nearby lights and projects at most two wall shadows.
/// </summary>
internal sealed class LevelLighting
{
    internal static readonly int Columns = (Width + Step - 1) / Step + 2;
    internal const int Rows = Height / Step + 2;
    private readonly Vector3[] m_grid = new Vector3[Columns * Rows];
    private readonly Vector3[] m_blocked = new Vector3[Columns * Rows];
    private readonly float[] m_wallShadow = new float[Columns * Rows];
    private readonly List<LightSource> m_visible = new(32);
    private readonly List<LightSource> m_pending = new(16);
    private readonly Action<LightSource> m_queueLight;
    private readonly LevelMap m_map;
    private readonly LightSource[] m_fixed;
    private readonly EmergencyLights m_emergency;
    public bool WarningActive => m_emergency.Active;
    public SteamVent[] Vents { get; }
    private readonly List<ActorLighting> m_actors = [];
    private readonly List<ActorLighting> m_shadows = [];
    private readonly List<(TransportBeam Beam, int AfterActor)> m_beams = [];
    private int m_actorCount, m_sourceCount;
    private readonly Vector3 m_ambient;
    private static readonly Vector3 Fire = new(1.55f, 0.74f, 0.32f);
    private int m_left, m_top;

    public LevelLighting(LevelMap map)
    {
        m_map = map;
        m_queueLight = m_pending.Add;
        m_emergency = new EmergencyLights(map);
        m_ambient = new Vector3(0.24f, 0.31f, 0.46f) * (map.Ambient / 63f);
        var lamps = new List<LightSource>();
        var vents = new List<SteamVent>();
        var lifts = map.Objects.Where(o => o.Kind == "SMART_PLAT_SMALL").Select(o => new MapLift(o)).ToArray();
        foreach (var light in map.Lights)
        {
            if (light.SensorId != 0 || light.Radius <= light.Inner) continue;
            // Skip the source too, otherwise a rejected grille still shines up through the deck as fill.
            if (light.Kind is 1 or 5 or 6 && lifts.Any(l => l.Sweeps(light.X, light.Y))) continue;
            if (SteamVent.TryLocate(map, light, out var vent))
            {
                if (lifts.Any(l => l.Sweeps(vent.X, vent.Y, SteamVent.HalfWidth, 6))) continue;
                vents.Add(new SteamVent(vent.X, vent.Y));
                var source = light with { X = vent.X, Y = vent.Y - BootInset - 1 };
                lamps.Add(new LightSource(map, source, new Vector3(0.43f, 0.61f, 0.72f)));
                continue;
            }
            lamps.Add(Fill(map, light));
        }

        for (int j = 0; j < map.Foreground.Length; j++)
        for (int i = 0; i < map.Foreground[j].Length; i++)
        {
            int x = i * LevelMap.TileWidth, y = j * LevelMap.TileHeight;
            switch (map.Foreground[j][i])
            {
                case 235: // Nine green pixels at the base of a skirting panel.
                    lamps.Add(new LightSource(map, new MapLight(x + 31, y + 27, 0, 0, 2, 106, 1),
                        new Vector3(0.34f, 0.84f, 0.27f), GreenStrip));
                    break;
                case 208:
                case 209:
                    int offset = map.Foreground[j][i] == 208 ? 50 : 13;
                    lamps.Add(new LightSource(map, new MapLight(x + offset, y + 21, 0, 0, 2, 72, 0),
                        new Vector3(0.96f, 0.17f, 0.09f), 0xff2108));
                    break;
            }
        }
        foreach (var panel in map.Objects.Where(o => o.Kind == "RESTART_POSITION"))
        {
            lamps.Add(new LightSource(map, new MapLight(panel.X, panel.Y - 58, 0, 0, 2, 144, 0),
                new Vector3(0.26f, 0.81f, 1.02f), 0x54eaff));
            // Centre of the six-by-four red lens in the doubled console artwork.
            lamps.Add(new LightSource(map, new MapLight(panel.X + 29, panel.Y - 24, 0, 0, 2, 34, 0),
                new Vector3(0.72f, 0.045f, 0.02f), PanelButton));
        }
        m_fixed = lamps.ToArray();
        Vents = vents.ToArray();
    }

    public void BeginFrame()
    {
        m_actorCount = 0;
        m_beams.Clear();
    }

    public void AddBeam(TransportBeam beam, bool fixture = false) =>
        m_beams.Add((beam, fixture ? 0 : m_actorCount));

    public PixelSurface AddFigure(int x, int y, int centreHeight, bool grounded, int inset = 0, int? bodyAlpha = null, int contactRadius = 48,
        int roundRadius = 0, bool mounted = false, bool shadeArmour = false)
    {
        if (m_actorCount == m_actors.Count) m_actors.Add(new ActorLighting());
        var actor = m_actors[m_actorCount++];
        actor.Begin(x, y, centreHeight, grounded, inset, bodyAlpha, contactRadius, roundRadius, mounted,
            shadeArmour ? m_ambient : null);
        return actor.Silhouette;
    }

    public void Apply(PixelSurface frame, Factory game, AmbientOcclusion occlusion)
    {
        int cx = (int)game.Camera, cy = (int)game.CameraY;
        int x = (int)game.X, y = (int)game.Y;
        m_left = occlusion.Left;
        m_top = occlusion.Top;
        occlusion.Resolve();
        for (int a = 0; a < m_actorCount; a++) m_actors[a].AddContact(occlusion);
        for (int i = 0; i < m_grid.Length; i++) m_grid[i] = m_ambient * occlusion.Transmission(i);
        Array.Clear(m_wallShadow);
        Array.Clear(m_blocked);
        m_visible.Clear();
        m_emergency.Update(game, m_queueLight);
        AddPending();
        // A lamp behind a secret wall only lights the room once exposed.
        foreach (var light in m_fixed)
            if (!game.Devices.Terrain.Contains(light.X, light.Y)) Add(light);
        foreach (var dimmer in game.Devices.Dimmers)
            if (dimmer.Current is { } lamp) Add(lamp);
        foreach (var field in game.Devices.Fields)
            if (field.Active) Add(field.Light);
        foreach (var gate in game.Devices.Gates)
        {
            float open = game.Devices.Frame(gate) / 5f;
            if (open > 0)
                Add(new LightSource(gate.X, gate.Y - 27, 212, 154, new Vector3(1.32f, 0.92f, 0.25f) * open));
        }
        foreach (var pool in game.Devices.Lava)
        {
            float flicker = 1 + 0.10f * MathF.Sin(game.Tick * 0.13f + pool.X);
            Add(new LightSource(pool.X, pool.Y - 16, 102, 98, new Vector3(0.88f, 0.22f, 0.04f) * flicker));
        }
        foreach (var button in game.Devices.Switches)
        {
            bool on = game.Devices.Enabled(button);
            Add(new LightSource(button.X, button.Y - (on ? 16 : 6), 54, 54,
                on ? new Vector3(0.13f, 0.65f, 0.24f) : new Vector3(0.72f, 0.09f, 0.05f)));
        }
        foreach (var portal in game.Devices.Portals)
            Add(new LightSource(portal.X, portal.Y - 28, 122, 98, new Vector3(0.12f, 1.08f, 0.98f)));
        foreach (var (beam, _) in m_beams) Add(beam.Light);
        if (game.Transfer != null) Add(game.Transfer.Light);
        if (game.Revival?.Light is { } scan) Add(scan);
        foreach (var pickup in game.Devices.Pickups)
            if (pickup.Light(game.Tick) is { } glow) Add(glow);
        foreach (var bolt in game.Shots)
            Add(new LightSource(bolt.X, bolt.Y, 126, 116, PlasmaBolt.LightColour * 1.31f, PlasmaBolt.GlowColour));
        foreach (var shot in game.Explosives) Add(shot.Light);
        foreach (var ant in game.Ants)
            if (ant.Burning) Add(ant.FireLight);
        foreach (var field in game.Fires) field.AddLights(m_queueLight);
        AddPending();
        foreach (var bolt in game.EnemyShots) Add(bolt.Light);
        game.Death?.AddLights(m_queueLight);
        game.Devices.Terrain.AddLights(game.Tick, m_queueLight);
        AddPending();
        var flash = game.Flash;
        if (game.Tick - flash.Tick < 5)
            Add(new LightSource(flash.X, flash.Y, 100, 94, PlasmaBolt.LightColour * (1 - (game.Tick - flash.Tick) / 5f),
                PlasmaBolt.GlowColour));
        foreach (var burst in game.Sparks)
        {
            int age = game.Tick - burst.Tick;
            if (burst.Electrical)
            {
                if (age < 6) Add(new LightSource(burst.X, burst.Y, 54, 48, new Vector3(0.25f, 0.65f, 1.2f) * (1 - age / 6f)));
            }
            else if (burst.Small)
            {
                if (age < 6) Add(new LightSource(burst.X, burst.Y, 60, 46, Fire * (0.56f * (1 - age / 6f))));
            }
            else if (age < 13) Add(new LightSource(burst.X, burst.Y, 112, 100, Fire * (1 - age / 13f)));
        }

        for (int a = 0; a < m_actorCount; a++)
        for (int i = 0; i < m_visible.Count; i++)
            m_actors[a].Consider(i, m_visible[i], game.Devices);

        // Only ambient and local fill are occluded. Direct lights retain their full colour.
        m_sourceCount = m_visible.Count;
        if (game.PlayerVisible)
            Add(new LightSource(x, y - 34, 164, 136, new Vector3(0.27f, 0.33f, 0.41f)));
        for (int i = 0; i < m_visible.Count; i++)
        {
            var light = m_visible[i];
            m_shadows.Clear();
            for (int a = 0; a < m_actorCount; a++)
                if (m_actors[a].Project(i, game.Devices))
                    m_shadows.Add(m_actors[a]);
            bool movingBlockers = false;
            foreach (var gate in game.Devices.Gates)
                if (Math.Abs(gate.X - light.X) <= light.Rx && gate.Y >= light.Y - light.Ry &&
                    gate.Y - 120 <= light.Y + light.Ry && game.Devices.Frame(gate) < 5)
                    movingBlockers = true;
            foreach (var lift in game.Devices.Lifts)
                if (lift.Overlaps(light.X, light.Y, light.Rx, light.Ry))
                    movingBlockers = true;
            int right = Math.Min(Columns - 1, (light.X + light.Rx - m_left) / Step);
            int bottom = Math.Min(Rows - 1, (light.Y + light.Ry - m_top) / Step);
            int left = Math.Max(0, (light.X - light.Rx - m_left) / Step);
            for (int j = Math.Max(0, (light.Y - light.Ry - m_top) / Step); j <= bottom; j++)
            for (int k = left; k <= right; k++)
            {
                int u = m_left + k * Step, v = m_top + j * Step;
                float strength = light.Sample(m_map, u, v);
                if (strength <= 0) continue;
                if (movingBlockers) strength *= Transmission(light, u, v, game.Devices);
                int index = j * Columns + k;
                float direct = i == m_sourceCount ? strength * occlusion.Transmission(index) : strength;
                for (int a = 0; a < m_shadows.Count; a++)
                    direct *= m_shadows[a].Transmission(u, v, strength, ref m_wallShadow[index]);
                if (m_shadows.Count > 0) m_blocked[index] += light.Colour * (strength - direct);
                m_grid[index] += light.Colour * direct;
            }
        }
        for (int i = 0; i < m_grid.Length; i++)
        {
            m_blocked[i] += m_grid[i] * m_wallShadow[i];
            m_grid[i] *= 1 - m_wallShadow[i];
        }
        Shade(frame, cx - m_left, cy - m_top, occlusion);
        // The local fill follows the player and has no physical source to reflect.
        for (int i = 0; i < m_sourceCount; i++)
            WindowReflections.Draw(frame, game, occlusion, m_visible[i]);
        WetFloor.Draw(frame, game, this);
        for (int a = 0; a < m_actorCount; a++)
            m_actors[a].DrawForwardShadow(frame, cx, cy, game.Devices.Terrain);
        foreach (var light in m_visible)
        {
            int u = light.X - cx, v = light.Y - cy;
            if (u < -60 || u > Width + 60 || v < -50 || v > Height + 50) continue;
            if (light.Emitter == GreenStrip)
            {
                // Let the actual strip feed bloom. Do not paint a halo over a closed gate.
                if (game.Devices.StopsShot(light.X, light.Y)) continue;
                int blend = (int)(light.Warning * 255);
                Glow(u, v, 20, 11, PixelSurface.Blend(GreenStrip, Beacon, blend), (byte)(42 * light.Power));
                Glow(u, v, 13, 4, PixelSurface.Blend(0xbaff5a, 0xff4632, blend), (byte)(88 * light.Power));
            }
            else if (light.Emitter == Beacon)
            {
                Glow(u, v, 34, 28, Beacon, (byte)(87 * light.Power));
                Glow(u, v, 10, 9, Beacon, (byte)(212 * light.Power));
                Glow(u, v, 6, 4, 0xffb397, (byte)(232 * light.Power));
            }
            else if (light.Emitter == PanelButton)
            {
                Glow(u, v, 16, 12, PanelButton, (byte)(54 * light.Power));
                Glow(u, v, 5, 4, 0xff4221, (byte)(147 * light.Power));
            }
            else if (light.Emitter == 0x54eaff)
                Glow(u, v, 48, 24, light.Emitter, 63);
            else if (light.Emitter == 0xff2108)
                Glow(u, v, 25, 14, light.Emitter, 74);
        }

        // Wall lamps are behind the lift. Clip their glow to the actual
        // sprite pixels, including the small steps along the bevel.
        void Glow(int u, int v, int rx, int ry, int colour, byte strength)
        {
            foreach (var lift in game.Devices.Lifts)
            {
                if (!lift.Overlaps(cx + u, cy + v, rx, ry)) continue;
                SoftEllipse.Draw(Width, Height, u, v, rx, ry, strength, (frame, lift, cx, cy, colour),
                    static (s, index, alpha) =>
                    {
                        if (s.lift.Covers(s.cx + index % Width, s.cy + index / Width)) return;
                        int p = s.frame.Pixels[index];
                        static int Add(int a, int b, int t) => Math.Min(255, (a & 255) + (b & 255) * t / 255);
                        s.frame.Pixels[index] = unchecked((int)0xff000000) |
                            Add(p >> 16, s.colour >> 16, alpha) << 16 |
                            Add(p >> 8, s.colour >> 8, alpha) << 8 | Add(p, s.colour, alpha);
                    });
                return;
            }
            frame.Glow(u, v, rx, ry, colour, strength);
        }

        // Preserve light order without capturing the frame in a delegate for each emitter.
        void AddPending()
        {
            foreach (var light in m_pending) Add(light);
            m_pending.Clear();
        }

        void Add(LightSource light)
        {
            if (light.X + light.Rx >= cx && light.X - light.Rx < cx + Width &&
                light.Y + light.Ry >= cy && light.Y - light.Ry < cy + Height)
            {
                light = light.AtTick(game.Tick);
                if (light.Emitter == GreenStrip) light = m_emergency.Strip(light);
                if (light.Power == 0) return;
                m_visible.Add(light);
                if (light.Emitter == GreenStrip && (light.Power < 1 || light.Warning > 0))
                {
                    // Dim the two rows of luminous paint as well as their emitted light.
                    int u = light.X - cx, v = light.Y - cy;
                    for (int j = Math.Max(0, v - 1); j < Math.Min(Height, v + 1); j++)
                    for (int k = Math.Max(0, u - 9); k < Math.Min(Width, u + 9); k++)
                    {
                        int p = j * Width + k;
                        if (light.Warning > 0)
                            frame.Pixels[p] = PixelSurface.Blend(frame.Pixels[p], 0xff2b1b, (int)(light.Warning * 255));
                        frame.Pixels[p] = PixelSurface.Blend(frame.Pixels[p], 0x152019, (int)((1 - light.Power) * 255));
                    }
                }
            }
        }
    }

    // Water and fresh blood reflect the same lamps, including moving occluders.
    public void FloorReflections(Span<Vector3> reflection, Factory game, int left, int floor)
    {
        reflection.Clear();
        for (int i = 0; i < m_sourceCount; i++)
        {
            var light = m_visible[i];
            int h = floor - light.Y;
            if (h < 0 || h > light.Ry) continue;
            float centre = light.X - left + (float)(game.Camera + Width / 2 - light.X) * 0.075f;
            const int reach = 32;
            if (centre < -reach || centre > reflection.Length + reach) continue;
            int x = left + Math.Clamp((int)centre, 0, reflection.Length - 1);
            float visible = light.SampleAt(m_map, x, floor - 2) *
                            Transmission(light, x, floor - 2, game.Devices);
            var colour = light.Colour * visible;
            for (int u = Math.Max(0, (int)centre - reach); u < Math.Min(reflection.Length, centre + reach); u++)
            {
                float d = u - centre;
                reflection[u] += colour * (1 / (1 + d * d * 0.03f) + 0.16f * (1 - Math.Abs(d) / reach));
            }
        }
    }

    // The HUD's top bevel reflects the scene from left to right. Average
    // vertical strips of the resolved light grid so shadows cut the glare too.
    public void BezelLight(Span<Vector3> strip)
    {
        for (int i = 0; i < strip.Length; i++)
        {
            int start = i * Columns / strip.Length, end = (i + 1) * Columns / strip.Length;
            Vector3 sum = default;
            for (int x = start; x < end; x++)
            for (int y = 1; y < Rows; y += 3)
            {
                var light = Vector3.Max(Vector3.Zero, m_grid[y * Columns + x] - m_ambient);
                sum += Vector3.Min(light, new Vector3(2));
            }
            strip[i] = Compress(sum * (3f / (Rows * (end - start))));
        }
    }

    public Vector3 FloorLight(int x, int y)
    {
        int col = Math.Clamp((x - m_left) / Step, 0, Columns - 1);
        int row = Math.Clamp((y - m_top) / Step, 0, Rows - 1);
        return Compress(m_grid[row * Columns + col]);
    }

    // Intersect the source-to-sample ray with each moving shutter or lift.
    internal static float Transmission(LightSource light, int x, int y, MapDevices devices)
    {
        float through = 1;
        foreach (var gate in devices.Gates)
        {
            if (devices.Frame(gate) == 5) continue;
            // The near edge of the slab occludes the far side of a floor strip.
            // Sample across its full width so the projected wedge moves as it lifts.
            int side = Math.Sign(light.X - gate.X);
            if (side == 0)
            {
                // Light beneath the shutter projects its rising lower edge up the back wall.
                float shadowHeight = Math.Clamp((devices.LowerEdge(gate) - y) / 6f, 0, 1);
                float shadowWidth = Math.Clamp((20 + (light.Y - y) * 0.1f - Math.Abs(x - gate.X)) / 7, 0, 1);
                if (gate.Y - 120 <= y) through *= 1 - 0.91f * shadowHeight * shadowWidth;
                continue;
            }
            if (side * (x - gate.X) > 16 || x == light.X) continue;
            int face = side * 16 + gate.X;
            float t = (face - light.X) / (float)(x - light.X);
            if (t < 0 || t > 1) continue;
            float crossing = light.Y + (y - light.Y) * t;
            if (crossing < gate.Y - 120 || crossing > gate.Y) continue;
            float gap = Math.Clamp((crossing - devices.LowerEdge(gate) + 3) / 6, 0, 1);
            float surface = Math.Clamp(1 - Math.Abs(x - face) / 18f, 0, 1);
            through *= Math.Max(gap, surface);
        }
        foreach (var lift in devices.Lifts)
            through *= lift.Transmission(light.X, light.Y, x, y);
        return through;
    }

    private void Shade(PixelSurface frame, int offsetX, int offsetY, AmbientOcclusion occlusion)
    {
        for (int y = 0; y < Height; y++)
        {
            float v = ((y + offsetY) % Step) / (float)Step;
            int row = (y + offsetY) / Step * Columns;
            var a = Compress(Vector3.Lerp(m_grid[row], m_grid[row + Columns], v));
            for (int x = -offsetX; x < Width; x += Step)
            {
                row++;
                var b = Compress(Vector3.Lerp(m_grid[row], m_grid[row + Columns], v));
                var delta = (b - a) / Step;
                bool shadow = m_blocked[row - 1] != Vector3.Zero || m_blocked[row] != Vector3.Zero ||
                              m_blocked[row - 1 + Columns] != Vector3.Zero || m_blocked[row + Columns] != Vector3.Zero;
                for (int k = 0; k < Step && x + k < Width; k++, a += delta)
                {
                    if (x + k < 0) continue;
                    int index = y * Width + x + k;
                    var light = a;
                    // Test at render resolution so the thin window bars keep their full shadow.
                    if (shadow && occlusion.ExposedGlass(x + k + offsetX, y + offsetY))
                        light = Vector3.Lerp(GlassLight(row - 1, v), GlassLight(row, v), k / (float)Step);
                    frame.Pixels[index] = Tint(frame.Pixels[index], light, 7);
                }
                a = b;
            }
        }
    }

    // Restore part of the light lost to figures before compressing highlights.
    private Vector3 GlassLight(int i, float v)
    {
        var top = m_grid[i] + m_blocked[i] * 0.65f;
        var bottom = m_grid[i + Columns] + m_blocked[i + Columns] * 0.65f;
        return Compress(Vector3.Lerp(top, bottom, v));
    }

    internal static Vector3 Compress(Vector3 light)
    {
        float peak = Math.Max(light.X, Math.Max(light.Y, light.Z));
        if (peak <= 0.86f) return light;
        float extra = peak - 0.86f;
        return light * ((0.86f + extra / (1 + 1.06f * extra)) / peak);
    }

    public int Smoke(int x, int y, int rgb)
    {
        int i = (y - m_top) / Step * Columns + (x - m_left) / Step;
        return Tint(rgb, Compress(m_grid[i]) * 0.79f + new Vector3(0.17f), 0);
    }

    public static int Tint(int rgb, Vector3 light, float scatter)
    {
        static int Channel(int value, float gain, float glow) =>
            Math.Min(255, (int)(((value & 255) + glow) * gain));
        return unchecked((int)0xff000000) | Channel(rgb >> 16, light.X, scatter) << 16 |
            Channel(rgb >> 8, light.Y, scatter) << 8 | Channel(rgb, light.Z, scatter);
    }

    public void DrawFigures(PixelSurface frame, int cameraX, int cameraY)
    {
        // Steps sit behind the actors. Robot beams sit just above their own body.
        foreach (var (beam, after) in m_beams)
            if (after == 0) beam.Draw(frame, cameraX, cameraY);
        for (int a = 0; a < m_actorCount; a++)
        {
            m_actors[a].Draw(frame, cameraX, cameraY);
            foreach (var (beam, after) in m_beams)
                if (after == a + 1) beam.Draw(frame, cameraX, cameraY);
        }
    }
}
