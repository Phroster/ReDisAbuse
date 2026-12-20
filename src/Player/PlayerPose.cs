using System.Numerics;
using static Disabuse.Factory;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// The lower body follows movement. The 24 torso frames rotate independently,
/// starting at horizontal and turning upwards in 15 degree steps.
/// </summary>
internal readonly struct PlayerPose
{
    private static readonly Sprite[] Idle = Sequence("stopped", 1, 6);
    private static readonly Sprite[] Run = Sequence("4wlk", 1, 10);
    private static readonly Sprite[] Land = Sequence("4jmp", 3, 3);
    private static readonly Sprite[] FastIdle = Sequence("fastIdle", 7, 6);
    private static readonly Sprite[] FastRun = Sequence("4fst", 1, 10);
    private static readonly Sprite[] FastLand = Sequence("4fjp", 4, 3);
    private static readonly Sprite[] Plasma = Sequence("4gma", 1, 24);
    private static readonly Sprite[] Grenade = Sequence("4gre", 1, 24);
    private static readonly Sprite[] Rocket = Sequence("4gro", 1, 24);
    private static readonly Sprite[] Firebomb = Sequence("4gfi", 1, 24);

    // Tip of each frame in doubled pixels, relative to the common bottom anchor.
    private static readonly (int X, int Y)[] Tips =
    [
        (30, -38), (30, -43), (30, -51), (26, -62), (20, -72), (11, -81),
        (-3, -84), (-15, -80), (-25, -73), (-33, -62), (-34, -51), (-34, -45),
        (-32, -38), (-29, -31), (-25, -27), (-21, -25), (-15, -21), (-9, -19),
        (-3, -19), (1, -19), (8, -21), (16, -22), (23, -27), (27, -31)
    ];

    public Sprite Legs { get; }
    public Sprite Torso { get; }
    public int TorsoBase { get; }
    public Vector2 Pivot { get; }
    public Vector2 Tip { get; }
    public (int X, int Y) Crosshair { get; }

    public PlayerPose(Factory game)
    {
        bool fast = game.SpeedActive;
        if (!game.Grounded)
            Legs = fast ? Get(game.Falling ? "4fjp3" : "4fjp2") : Get(game.Falling ? "jump_down" : "jump_up");
        else if (game.Walking)
            Legs = (fast ? FastRun : Run)[game.RunFrame];
        else if (game.LandingAge < Land.Length * 3)
            Legs = (fast ? FastLand : Land)[game.LandingAge / 3];
        else
            Legs = (fast ? FastIdle : Idle)[game.Tick / 8 % Idle.Length];

        // Match the waist even for the tall, overhead poses.
        var tops = game.Weapons.Selected switch
        {
            PickupKind.Grenades => Grenade,
            PickupKind.Rockets => Rocket,
            PickupKind.Firebombs => Firebomb,
            _ => Plasma
        };
        TorsoBase = tops[0].Height - Legs.Height;
        int x = (int)game.X, feet = (int)game.Y + BootInset;
        int y = feet + TorsoBase;
        Pivot = new Vector2(x, y - 38);
        // Breathing and running move the artwork, but shouldn't make a
        // stationary pointer alternate between two adjacent poses.
        int px = x - (int)game.Camera, py = feet - 38 - (int)game.CameraY;
        Crosshair = game.PointerTarget ?? (Math.Clamp(px + game.Facing * 100, 8, Width - 9),
            Math.Clamp(py, 8, Height - 9));
        int dx = (Crosshair.X - px) * game.Facing, dy = py - Crosshair.Y;
        var stick = game.StickAim;
        double angle = stick == Vector2.Zero ? Math.Atan2(dy, dx) : Math.Atan2(-stick.Y, stick.X * game.Facing);
        int sector = (int)Math.Round(angle * tops.Length / Math.Tau);
        int index = (sector + tops.Length) % tops.Length;
        Torso = tops[index];
        Tip = new Vector2(x + game.Facing * Tips[index].X, y + Tips[index].Y);
        if (stick != Vector2.Zero)
        {
            // Keep the sight independent of the animated muzzle and the 15-degree sprite steps.
            float reach = 180;
            if (stick.X != 0) reach = Math.Min(reach, ((stick.X > 0 ? Width - 9 : 8) - px) / stick.X);
            if (stick.Y != 0) reach = Math.Min(reach, ((stick.Y > 0 ? Height - 9 : 8) - py) / stick.Y);
            var target = new Vector2(px, py) + stick * Math.Max(0, reach);
            Crosshair = (Math.Clamp((int)MathF.Round(target.X), 8, Width - 9),
                Math.Clamp((int)MathF.Round(target.Y), 8, Height - 9));
        }
    }

    public Vector2 AimDirection(Factory game)
    {
        var forward = new Vector2(game.Facing, 0);
        if (game.PointerTarget == null && game.StickAim == Vector2.Zero) return forward;
        var target = new Vector2(Crosshair.X + (int)game.Camera, Crosshair.Y + (int)game.CameraY);
        var offset = target - Tip;
        // At the very edge the sight may be right on top of the gun.
        if (game.StickAim != Vector2.Zero && Vector2.Dot(offset, game.StickAim) < 20) return game.StickAim;
        // A cursor inside the figure must never send a shot back through it.
        if (Vector2.Dot(offset, Tip - Pivot) <= 0) offset = target - Pivot;
        return offset.LengthSquared() > 0 ? Vector2.Normalize(offset) : forward;
    }
}
