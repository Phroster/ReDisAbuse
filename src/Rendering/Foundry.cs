using DTC.Core.Gaming;
using static Disabuse.Factory;
using static Disabuse.FactoryArt;
using static Disabuse.LevelMap;

namespace Disabuse;

/// <summary>
/// Draw just the visible tiles. The skyline moves behind the transparent parts
/// of the foreground at the scroll rate stored in the shareware map.
/// </summary>
internal sealed class Foundry
{
    public LevelLighting Lighting { get; } = new(Map);
    private readonly Dictionary<int, Sprite> m_tiles = Map.Bounds.Keys
        .ToDictionary(id => id, id => TileSmoothing.Apply(Get($"steel{id}")));
    private readonly Dictionary<int, Sprite> m_city = Map.Background.SelectMany(row => row)
        .Where(id => id != 0).Distinct().ToDictionary(id => id, id => Get($"city{id}"));
    private readonly Sprite[] m_gate = Sequence("door", 1, 6);
    private readonly Sprite[] m_portal = Sequence("portal", 1, 5);
    private readonly Sprite[] m_beam = Sequence("beam", 1, 5);
    private readonly Sprite[] m_push = Sequence("push", 1, 5);
    private readonly Sprite[] m_lava = Sequence("lava", 1, 15);
    private readonly AmbientOcclusion m_occlusion;

    // Centre each grille on the ceiling lip. Stagger the blades and their light together.
    public static ReadOnlySpan<VentilationFan> Fans => Map == Campaign ? s_fans : [];
    private static readonly VentilationFan[] s_fans =
    [
        new(720, 30, 0, rpm: 6.5),     // Behind the starting wall
        new(2100, 660, 31, rpm: 3.5),  // Just before the ceiling nest
        new(1320, 1560, 95, rpm: 8),   // Steam vents after the first lift
        new(2760, 2700, 58, rpm: 2),   // Above the collapsing deck
        new(3810, 3120, 117, rpm: 5)   // Lower passage to the teleporter
    ];

    public Foundry() => m_occlusion = new AmbientOcclusion(Map, m_tiles);

    public static float FanDraft(int x, int y, MapDevices devices)
    {
        float draft = 0;
        foreach (var fan in Fans) draft += fan.DraftAt(x, y, devices);
        return draft;
    }

    public void Draw(PixelSurface frame, Factory game)
    {
        int x = (int)game.Camera, y = (int)game.CameraY;
        var scroll = Map.Scroll;
        int bx = x * scroll[0] / scroll[1], by = y * scroll[2] / scroll[3];
        frame.Rect(0, 0, Width, Height, 0x0b111b);
        for (int j = by / 60; j < Map.Background.Length && j * 60 < by + Height; j++)
        for (int i = bx / 120; i < Map.Background[j].Length && i * 120 < bx + Width; i++)
            if (m_city.TryGetValue(Map.Background[j][i], out var tile))
                tile.Draw(frame, i * 120 - bx, j * 60 - by);

        for (int j = y / TileHeight; j * TileHeight < y + Height; j++)
        for (int i = x / TileWidth; i * TileWidth < x + Width; i++)
            m_tiles[Map.Foreground[j][i]].Draw(frame, i * TileWidth - x, j * TileHeight - y);

        game.WallBlood.Draw(frame, m_tiles, x, y, game.Tick);
        m_occlusion.Begin(x, y);
        foreach (var fan in Fans) fan.Draw(frame, m_occlusion, x, y, game.Tick);
        // Motes live in the open air of the playable layer. The moving doors,
        // consoles and lifts cover them, and the scene lights tint them.
        DrawDust(frame, game.Tick, game.Camera, game.CameraY);
        foreach (var gun in game.Devices.Turrets)
        {
            if (gun.Wreck?.Socket is not { } socket) continue;
            int left = gun.X - socket.Anchor, top = gun.Y - socket.Height / 2;
            m_occlusion.AddFixture(socket, left, top);
            socket.Draw(frame, left - x, top - y);
        }
        foreach (var original in Map.Objects)
        {
            var obj = original.Kind == "TELE2" ? game.Devices.Portal(original.Id) : original;
            int u = obj.X - x, v = obj.Y - y;
            if (u < -140 || u >= Width + 140 || v < -20 || v > Height + 210) continue;
            Sprite sprite = obj.Kind switch
            {
                "RESTART_POSITION" => Get("console"),
                "SWITCH" or "SWITCH_ONCE" => Get(game.Devices.Enabled(obj) ? "switch_on1" : "switch_off1"),
                "SWITCH_DOOR" => m_gate[5 - game.Devices.Frame(obj)],
                "TP_DOOR" => m_portal[game.Devices.Frame(obj)],
                "SPRING" => Get(game.Devices.Frame(obj) > 0 ? "spri1" : "spri4"),
                "PUSHER" => m_push[game.Devices.Blowing(obj) ? game.Tick / 4 % m_push.Length : 0],
                "LAVA" => m_lava[game.Tick / 4 % m_lava.Length],
                "INDICATOR" => Get(game.Devices.Enabled(Map.Linked(obj)) ? "indicator1" : "indicator0"),
                "STEP" when game.Devices.Enabled(Map.Linked(obj)) => Get("step"),
                "TELE2" => Get("pad"),
                "NEXT_LEVEL" => Get("end_port2"),
                "NEXT_LEVEL_TOP" => Get("end_port1"),
                "TELE_BEAM" => m_beam[game.Tick / 4 % m_beam.Length],
                _ => null
            };
            if (sprite == null) continue;
            int top = obj.Y - sprite.Height + 2;
            bool flip = obj.Direction < 0;
            int left = obj.X - (flip ? sprite.Width - sprite.Anchor : sprite.Anchor);
            if (obj.Kind != "TELE_BEAM") m_occlusion.AddFixture(sprite, left, top);
            int stepAlpha = 255;
            if (obj.Kind == "STEP")
            {
                int age = game.Devices.SwitchAge(Map.Linked(obj), game.Tick);
                if (age is >= 0 and < TransportBeam.StepTicks)
                {
                    float phase = age / (float)TransportBeam.StepTicks;
                    Lighting.AddBeam(new TransportBeam(sprite, left, top, flip, phase), fixture: true);
                    // The deck supports the player immediately. Keep its outline visible.
                    stepAlpha = 110 + (int)(145 * phase);
                }
            }
            sprite.Draw(frame, left - x, top - y, flip, opacity: stepAlpha);
            if (obj.Kind != "RESTART_POSITION") continue;
            ScanHand(frame, u - sprite.Anchor + 14, top - y + 44, (game.Tick + obj.X) % 300);

            // Station 16 sits beside the ladder below the starting ramp.
            if (obj.Id == 16)
            {
                const int ink = 0x9bddeb, opacity = 17;
                frame.Text(u + 4, top - y + 12, "DT", 2, ink, opacity);
                frame.Text(u + 22, top - y + 12, "C", 2, ink, opacity);
            }
        }
        foreach (var crack in game.Devices.Cracks) crack.Draw(frame, x, y, game.Devices.Terrain);
        game.Devices.Terrain.Draw(frame, x, y, m_occlusion);
        foreach (var lift in game.Devices.Lifts)
        {
            m_occlusion.AddFixture(lift.Platform, lift.Left, lift.Top);
            lift.Platform.Draw(frame, lift.Left - x, lift.Top - y);
        }

        Lighting.Apply(frame, game, m_occlusion);
        foreach (var pool in game.Devices.Lava)
            LavaBubbles.Draw(frame, pool, pool.X - x, pool.Y - y - m_lava[0].Height + 2, game.Tick);
        if (game.Difficulty == Difficulty.Easy) game.Devices.Terrain.DrawHints(frame, x, y, game.Tick);
        foreach (var fan in Fans) fan.DrawLight(frame, game.Devices.Terrain, x, y, game.Tick);
        foreach (var field in game.Devices.Fields) field.Draw(frame, x, y, game.Tick);
        foreach (var portal in game.Devices.Portals)
            frame.Glow(portal.X - x, portal.Y - y - 28, 79, 68, 0x56f5ef, 64);
        Teleport.DrawExitParticles(frame, game, game.Devices.Exit.X - x, game.Devices.Exit.Y - y);
        foreach (var gate in game.Devices.Gates)
        {
            int open = game.Devices.Frame(gate);
            if (open == 0) continue;
            // The near end of the sloping sill follows the facing of the door.
            int u = gate.X - x + gate.Direction * 14, v = gate.Y - y - 17;
            frame.Glow(u, v, 70, 40, 0xffb526, (byte)(open * 12));
            frame.Glow(u, v, 26, 10, 0xffdf73, (byte)(open * 15));
        }
    }

    // The glass is eight by six artwork pixels. Let the pale hand catch more
    // of the sweep than the dark glass, before the room lighting is applied.
    private static void ScanHand(PixelSurface frame, int x, int y, int age)
    {
        if (age >= 54) return;
        float centre = age / 3f - 3;
        for (int row = Math.Max(0, -y); row < Math.Min(12, frame.Height - y); row++)
        {
            float strength = 1 - Math.Abs(row + 0.5f - centre) / 3;
            if (strength <= 0) continue;
            for (int col = Math.Max(0, x); col < Math.Min(x + 16, frame.Width); col++)
            {
                ref int pixel = ref frame.Pixels[(y + row) * frame.Width + col];
                int alpha = (pixel & 255) > 48 ? 94 : 15;
                pixel = PixelSurface.Blend(pixel, 0x94fff4, (int)(alpha * strength * strength));
            }
        }
    }

    private static void DrawDust(PixelSurface frame, int tick, double camera, double cameraY)
    {
        // Stable seeds keep motes in place while paused and make captures repeatable.
        const int top = 0, height = Height;
        int span = Width + 2;
        double seconds = tick / 60.0;
        for (int i = 0; i < 52 * Width / StandardWidth; i++)
        {
            int seed = 1 + i * 6;
            double depth = ParticleNoise.RandomUnit(seed);
            double y = (height * ParticleNoise.RandomUnit(seed + 1) +
                        seconds * (4 + 10 * ParticleNoise.RandomUnit(seed + 2)) - cameraY * (0.62 + 0.32 * depth)) % height;
            if (y < 0) y += height;
            double drift = seconds * (12 * ParticleNoise.RandomUnit(seed + 3) - 4);
            double sway = 6 * Math.Sin(seconds * (0.5 + depth) + Math.Tau * ParticleNoise.RandomUnit(seed + 4));
            double x = span * ParticleNoise.RandomUnit(seed + 5) + drift + sway - camera * (0.62 + 0.32 * depth);
            int left = (int)((x % span + span) % span) - 1;
            int alpha = (int)((42 + 76 * depth) * Math.Min(1, Math.Min(y, height - y) / 32));
            for (int col = left; col <= left + (depth > 0.65 ? 1 : 0); col++)
            {
                if (col < 0 || col >= Width || Map.Solid((int)camera + col, (int)cameraY + (int)y)) continue;
                int index = (top + (int)y) * Width + col;
                frame.Pixels[index] = PixelSurface.Blend(frame.Pixels[index], 0xfff4db, alpha);
            }
        }
    }
}
