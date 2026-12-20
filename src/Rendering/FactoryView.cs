using DTC.Core.Gaming;
using static Disabuse.Factory;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class FactoryView
{
    private readonly PixelSurface m_frame = new(Width, Height);
    private readonly Foundry m_foundry = new();
    private readonly List<SteamWake> m_wakes = [];
    private readonly Bloom m_bloom = new();
    private readonly SmokeLayer m_smoke = new(Width, Height);
    private const int Dark = 0x070d17, Orange = 0xff923e, Cyan = 0x56f5ef, White = 0xfff4db;
    public Hud Hud { get; } = new();

    public void StirSteam(SteamWake wake)
    {
        if (wake.Dx != 0 || wake.Dy != 0) m_wakes.Add(wake);
    }

    public void UpdateSteam(Factory game, float speed, bool reset = false)
    {
        // Steam runs at 30 Hz. Keep both ticks of travel, even if a shot has already hit.
        if (reset) m_wakes.Clear();
        else if (game.Tick % 2 != 0) return;
        foreach (var vent in m_foundry.Lighting.Vents)
            vent.Flow.Update(game, speed, m_wakes, reset);
        m_wakes.Clear();
    }

    public ReadOnlySpan<int> Draw(Factory game)
    {
        var f = m_frame;
        int t = game.Tick, c = (int)game.Camera;
        int cy = (int)game.CameraY;
        var lighting = m_foundry.Lighting;
        lighting.BeginFrame();
        foreach (var gun in game.Devices.Turrets)
        {
            if (gun.Health <= 0 || gun.X - c < -80 || gun.X - c > Width + 80 || gun.Y - cy is < -80 or > Height + 80) continue;
            var sprite = gun.Image;
            int radius = sprite.Height / 2;
            var housing = lighting.AddFigure(gun.X, gun.Y + radius, radius, false, roundRadius: radius, mounted: true);
            sprite.Draw(housing, ActorLighting.Centre - sprite.Anchor, ActorLighting.Feet - sprite.Height);
        }
        foreach (var debris in game.Debris) debris.AddPlates(lighting, c, cy);
        foreach (var crack in game.Devices.Cracks) crack.AddFigure(lighting, c, cy);
        foreach (var ant in game.Ants) ant.Remains?.AddBody(lighting, c, cy, t);
        foreach (var ant in game.Ants)
        {
            int x = ant.X - c, y = ant.Y - cy;
            // Include figures just outside the viewport while their shadows can reach it.
            if (!ant.Visible || x < -144 || x > Width + 144 || y < -120 || y > Height + 144) continue;
            var figure = lighting.AddFigure(ant.X, ant.Y, ant.CentreHeight, ant.Grounded, ant.Inset,
                ant.PodOpacity(game), mounted: ant.Pod != null);
            ant.DrawFigure(figure, t);
        }
        foreach (var robot in game.Devices.Robots)
            if (robot.X - c > -160 && robot.X - c < Width + 160 && robot.Y - cy is > -120 and < Height + 144)
                robot.AddFigure(lighting);
        foreach (var shard in game.Armour) shard.AddFigure(lighting, c, cy);
        int px = (int)game.X - c, py = (int)game.Y - cy;
        var pose = game.PlayerVisible ? new PlayerPose(game) : default;
        if (game.PlayerVisible)
        {
            if (game.SpeedActive)
            {
                var trail = game.SpeedTrail;
                for (int age = 4; age >= 2; age -= 2)
                {
                    if (trail.Length < age) continue;
                    var (x, y) = trail[age - 1];
                    if (x == (int)game.X && y == (int)game.Y) continue;
                    var ghost = lighting.AddFigure(x, y, 30, false, BootInset, bodyAlpha: age == 4 ? 80 : 160);
                    Pose(game, pose, ghost);
                }
            }
            var player = lighting.AddFigure((int)game.X, (int)game.Y, 30, game.Grounded, BootInset);
            if (game.Revival is { Rebuilding: true } revival) revival.DrawBody(player);
            else if (game.InTransit) game.Transfer.DrawBody(player);
            else Pose(game, pose, player);
        }
        else
            game.Death?.AddFigures(lighting);
        foreach (var rock in game.Devices.Rocks)
            if (!rock.Broken && rock.X - c >= -100 && rock.X - c <= Width + 100 && rock.Y - cy is >= 0 and <= Height + 100)
                rock.AddFigure(lighting);
        foreach (var piece in game.Devices.Fragments) piece.AddFigure(lighting);
        m_foundry.Draw(f, game);
        foreach (var vent in lighting.Vents)
            if (!game.Devices.Terrain.Contains(vent.X, vent.Y - BootInset - 1))
                vent.Draw(f, lighting, c, cy);
        game.Tracks.Draw(f, lighting, c, cy, t);
        foreach (var ant in game.Ants) ant.Remains?.DrawPool(f, game, lighting);
        game.Death?.DrawPool(f, game, lighting);
        game.Devices.Terrain.DrawFire(f, c, cy, t, lighting.WarningActive ? lighting : null);
        foreach (var field in game.Fires) field.Draw(f, c, cy, false);
        foreach (var strand in game.Strands)
            if (!strand.Foreground) strand.Draw(f, c, cy, game.Devices);
        lighting.DrawFigures(f, c, cy);
        foreach (var strand in game.Strands)
            if (strand.Foreground) strand.Draw(f, c, cy, game.Devices);
        foreach (var ant in game.Ants) ant.DrawFire(f, c, cy);
        foreach (var pickup in game.Devices.Pickups) pickup.Draw(f, c, cy, t);
        if (game.Hit > 0) f.Glow(px, py - 30, 92, 90, 0xff3917, (byte)(game.Hit * 150 / HitTicks));
        foreach (var shot in game.Shots) shot.Draw(f, c, cy);
        foreach (var shot in game.Explosives) shot.Draw(f, c, cy);
        foreach (var shot in game.EnemyShots) shot.Draw(f, c, cy);
        int flashAge = t - game.Flash.Tick;
        if (flashAge < 5) f.Glow(game.Flash.X - c, game.Flash.Y - cy, 30, 21, PlasmaBolt.FlashColour, (byte)(186 - flashAge * 37));
        Atmosphere(game, c, cy);
        game.Transfer?.Draw(f, game);
        game.Revival?.Draw(f, c, cy);
        m_bloom.Apply(f);
        if (game.Death is { } death)
        {
            if (death.Age < 10) Shake(f, death.Age, 3);
            SignalLost(f, death.Age, game.AutoPlaying, game.CanRestore);
            return f.Pixels;
        }
        if (game.LandingSpeed > 11 && game.LandingAge < 10)
            Shake(f, game.LandingAge, game.LandingSpeed - 11);
        Hud.Draw(f, game, lighting);
        if (game.StationMessage is { } text && game.MessageAge < 88)
        {
            int opacity = Math.Clamp(Math.Min(game.MessageAge * 36, (88 - game.MessageAge) * 10), 0, 255);
            int textWidth = PixelFont.Default.MeasureText(text, 2).Width;
            int left = Math.Clamp(px - textWidth / 2, 6, Width - textWidth - 6);
            int top = Math.Max(10, py - 108 - game.MessageAge / 6);
            f.Text(left, top + 2, text, 2, Dark, opacity);
            f.Text(left, top, text, 2, text == "SAVED" ? Cyan : Orange, opacity);
        }
        if (game.ConfirmingQuit) return f.Pixels;
        if (game.Training && game.PlayerVisible && !game.InTransit && !game.Paused) TrainingCourse.DrawHint(f, game);
        if (game.Paused) DrawPause();
        if (!game.PlayerVisible) return f.Pixels;
        var aim = pose.Crosshair;
        for (int k = -1; k <= 1; k += 2)
        {
            f.Rect(aim.X + 6 * k - 2, aim.Y - 1, 5, 3, Dark);
            f.Rect(aim.X - 1, aim.Y + 6 * k - 2, 3, 5, Dark);
            f.Rect(aim.X + 6 * k - 1, aim.Y, 3, 1, Cyan);
            f.Rect(aim.X, aim.Y + 6 * k - 1, 1, 3, Cyan);
        }
        return f.Pixels;
    }

    // Move the finished scene only. The cursor, aim and camera tracking stay steady.
    private static void Shake(PixelSurface frame, int age, float amplitude)
    {
        float strength = amplitude * (1 - age / 10f);
        int shift = (int)MathF.Round(-strength * MathF.Cos(age * 1.12f));
        if (shift == 0) return;
        var pixels = frame.Pixels.AsSpan();
        int rows = Math.Abs(shift);
        int from = shift < 0 ? rows : 0, to = shift > 0 ? rows : 0;
        pixels.Slice(from * Width, (Height - rows) * Width).CopyTo(pixels[(to * Width)..]);
        int edge = shift < 0 ? Height - rows - 1 : rows;
        for (int i = 1; i <= rows; i++)
            pixels.Slice(edge * Width, Width).CopyTo(pixels[((edge - Math.Sign(shift) * i) * Width)..]);
    }

    private static readonly Sprite[] Climb = Sequence("4lad", 1, 10);

    internal static void Pose(Factory game, PlayerPose pose, PixelSurface f)
    {
        const int x = ActorLighting.Centre, feet = ActorLighting.Feet;
        bool flip = game.Facing < 0;
        if (game.Climbing)
        {
            var rung = Climb[(int)game.Y / 6 % Climb.Length];
            rung.DrawFigure(f, x, feet - rung.Height, false);
        }
        else if (game.Hit > HitTicks - 8)
        {
            // The flinch is a complete figure, unlike the normal two-part poses.
            var recoil = Get("4flh2");
            recoil.Draw(f, x - recoil.Width / 2, feet - recoil.Height, flip);
        }
        else
        {
            pose.Legs.DrawFigure(f, x, feet - pose.Legs.Height, game.Walking ? game.RunningLeft : flip);
            new FootPlant(game.BootOffset, 30).Apply(f, pose.Legs.Height);
            pose.Torso.DrawFigure(f, x, feet + pose.TorsoBase - pose.Torso.Height, flip);
        }
    }

    private void Atmosphere(Factory game, int camera, int cameraY)
    {
        int t = game.Tick;
        if (game.Smoke.Count > 0 || game.Dust.Count > 0)
        {
            m_smoke.Clear();
            foreach (var dust in game.Dust)
                dust.Draw(m_smoke, camera, cameraY, t);
            foreach (var puff in game.Smoke)
                puff.Draw(m_smoke, camera, cameraY, t);
            DrawSmoke(camera, cameraY);
        }
        foreach (var debris in game.Debris)
            debris.Draw(m_frame, m_foundry.Lighting, camera, cameraY);
        foreach (var burst in game.Sparks)
            burst.Draw(m_frame, camera, cameraY);
    }

    private void DrawSmoke(int camera, int cameraY)
    {
        var f = m_frame;
        for (int i = 0; i < f.Pixels.Length; i++)
        {
            var (alpha, soot) = m_smoke[i];
            if (alpha == 0) continue;
            int shade = PixelSurface.Blend(0xb7c8cd, 0x212633, soot);
            int lit = m_foundry.Lighting.Smoke(camera + i % Width, cameraY + i / Width, shade);
            f.Pixels[i] = PixelSurface.Blend(f.Pixels[i], lit, alpha);
        }
    }

    private static void SignalLost(PixelSurface frame, int age, bool demo, bool restore)
    {
        if (age <= 62) return;
        // Cool the room gradually, retaining some colour in live lights and reflections.
        int fade = Math.Min(200, (age - 62) * 3);
        foreach (ref int pixel in frame.Pixels.AsSpan())
        {
            int grey = (54 * (pixel >> 16 & 255) + 183 * (pixel >> 8 & 255) + 19 * (pixel & 255)) >> 9;
            pixel = PixelSurface.Blend(pixel, grey * 0x010101 + 0x01040a, fade);
        }
        int title = Math.Clamp((age - 90) * 7, 0, 255);
        if (title == 0) return;
        int titleX = Width / 2 - 108;
        frame.Text(titleX, 121, "SIGNAL LOST", 4, Dark, title);
        frame.Text(titleX, 119, "SIGNAL LOST", 4, Orange, title);
        if (demo) return;
        int prompt = Math.Clamp((age - 118) * 7, 0, 255);
        string message = restore ? "RESTORING CHECKPOINT" : "RESTARTING";
        int x = (Width - PixelFont.Default.MeasureText(message, 2).Width) / 2;
        frame.Text(x, 157, message, 2, Dark, prompt);
        frame.Text(x, 155, message, 2, White, prompt);
    }

    private void DrawPause()
    {
        var f = m_frame;
        const string label = "PAUSED";
        const int y = 220;
        f.Rect(Width / 2 - 175, y - 20, 350, 60, Dark);
        f.Text(Width / 2 - PixelFont.Default.MeasureText(label, 4).Width / 2, y, label, 4, Orange);
    }
}
