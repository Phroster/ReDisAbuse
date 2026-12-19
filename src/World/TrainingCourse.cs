using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>A short practice route built from the factory tile set.</summary>
internal static class TrainingCourse
{
    public static LevelMap Map { get; } = Build();

    private static LevelMap Build()
    {
        const int columns = 84, rows = 16;
        var tiles = new int[rows][];
        for (int row = 0; row < rows; row++)
        {
            tiles[row] = new int[columns];
            for (int col = 0; col < columns; col++)
            {
                bool post = col % 6 == 0;
                tiles[row][col] = row switch
                {
                    3 => 67,
                    4 => post ? 107 : 418 + col % 3,
                    5 => post ? 107 : 220 + col % 2,
                    6 or 7 => post ? 107 : 142,
                    8 => post ? 107 : col % 2 == 0 ? 212 : 223,
                    9 => post ? 107 : 137,
                    10 => (col % 6) switch { 0 => 107, 1 => 234, 5 => 236, _ => 235 },
                    11 => col % 2 == 0 ? 26 : 47,
                    _ => 28
                };
            }
            tiles[row][0] = 10;
            tiles[row][columns - 1] = 11;
        }

        // Glazed firing bays face the skyline. Red sill lights mark the rocket range.
        for (int col = 37; col < 57; col++)
        {
            bool rib = col % 5 == 0;
            for (int row = 5; row <= 9; row++)
                tiles[row][col] = rib ? 359 : row == 5 ? 110 : row == 9 ? 135 : 105;
            tiles[10][col] = rib ? 359 : col % 2 == 0 ? 208 : 209;
        }
        for (int col = 19; col <= 33; col++)
        {
            tiles[6][col] = col % 3 == 0 ? 318 : 315;
            tiles[7][col] = col % 3 == 0 ? 352 : 322;
            tiles[8][col] = col % 3 == 0 ? 355 : 305;
        }

        // A low hurdle, a lintel above the shutter and a sealed divider between ranges.
        for (int col = 7; col <= 8; col++)
        {
            tiles[9][col] = 26;
            tiles[10][col] = 28;
        }
        for (int row = 4; row <= 10; row++)
        {
            if (row < 7) tiles[row][17] = 67;
            tiles[row][35] = 11;
            tiles[row][36] = 10;
        }

        var factory = FactoryArt.Campaign;
        var map = new LevelMap
        {
            Foreground = tiles, Bounds = factory.Bounds, Scroll = factory.Scroll,
            Background = factory.Background, Ambient = 46,
            Objects =
            [
                new(1, "START", 148, 334, 0, []),
                new(2, "SWITCH_ONCE", 875, 318, 0, []),
                new(3, "SWITCH_DOOR", 1036, 354, 0, [2]),
                new(4, "MBULLET_ICON20", 1170, 320, 0, []),
                new(5, "ANT_ROOF", 1540, 180, 15, [], Health: 6),
                new(6, "HEALTH", 1780, 312, 0, []),
                new(7, "TP_DOOR", 1990, 336, 0, [8]),
                new(8, "TP_DOOR", 2330, 336, 0, [7]),
                new(9, "ROCKET_ICON2", 2510, 320, 0, []),
                new(10, "ANT_ROOF", 2870, 180, 15, [], Health: 10),
                new(11, "ANT_ROOF", 3020, 180, 15, [], Health: 10),
                new(12, "POWER_FAST", 3410, 312, 0, []),
                new(13, "NEXT_LEVEL", 4850, 342, 2, [14]),
                new(14, "NEXT_LEVEL_TOP", 4850, 252, 0, [13])
            ],
            Lights = new[] { 180, 480, 875, 1170, 1540, 1780, 1990, 2330, 2510, 2900, 3100, 3410, 3770, 4130, 4490, 4850 }
                .Select(x => new MapLight(x, 159, 0, 0, 18, 275, 2))
                .Append(new MapLight(690, 338, 0, 0, 8, 140, 1)).ToArray()
        };
        map.BuildCollision();
        return map;
    }

    public static void DrawHint(PixelSurface frame, Factory game)
    {
        bool pad = game.UsingGamepad;
        var (step, hint) = game.X switch
        {
            < 270 => (1, pad ? "MOVE RIGHT WITH THE STICK OR D-PAD" : "MOVE RIGHT WITH D OR RIGHT ARROW"),
            < 550 => (2, pad ? "HOLD RIGHT AND TAP THE SOUTH BUTTON" : "HOLD RIGHT AND TAP W OR UP TO JUMP"),
            < 1090 when !game.Devices.Enabled(game.Devices.Switches[0]) =>
                (3, "PRESS DOWN AT THE SWITCH"),
            < 1090 => (3, "GO THROUGH THE OPEN DOOR"),
            < 1260 => (4, "WALK OVER THE AMMO TO LOAD YOUR GUN"),
            < 1720 when game.Ants[0].Health > 0 => (5, pad ? "HOLD THE WEST BUTTON TO FIRE" : "AIM WITH THE MOUSE / LEFT CLICK TO FIRE"),
            < 2220 => (6, "PRESS DOWN IN THE BLUE PORTAL"),
            < 2530 => (7, "PICK UP THE ROCKETS"),
            < 3170 => (8, pad ? "FIRE / LEFT BUMPER CHANGES WEAPON" : "FIRE AT THE ANTS / WHEEL CHANGES WEAPON"),
            < 3450 when !game.HasSpeed => (9, "PICK UP THE LIGHTNING BOLT"),
            < 4520 when game.SpeedActive => (10, "SUPER SPEED / RELEASE TO SLOW DOWN"),
            < 4520 when game.HasSpeed => (10, pad ? "HOLD THE EAST BUTTON TO RUN" : "DOUBLE TAP RIGHT OR D / HOLD TO RUN"),
            _ => (11, "PRESS DOWN AT THE EXIT")
        };
        var target = step switch
        {
            3 when !game.Devices.Enabled(game.Devices.Switches[0]) => game.Devices.Switches[0],
            6 => game.Devices.Portals[0],
            11 => game.Devices.Exit,
            _ => null
        };
        if (target != null)
        {
            int x = target.X - (int)game.Camera;
            int y = target.Y - (int)game.CameraY - 102 + (int)(3 * Math.Sin(game.Tick * 0.09));
            int color = Math.Abs(target.X - game.X) < 45 ? 0x56f5ef : 0xff923e;
            for (int i = 0; i < 5; i++)
                frame.Rect(x - 10 + i * 2, y + i * 2, 21 - i * 4, 2, color);
        }

        int left = (Factory.Width - 458) / 2;
        frame.Rect(left, 38, 458, 39, 0x09131b);
        frame.Rect(left, 38, 3, 39, 0xff923e);
        frame.Text(left + 15, 53, $"{step:00}", 2, 0xff923e);
        frame.Text(left + 49, 53, hint, 2, 0xfff4db);
    }
}
