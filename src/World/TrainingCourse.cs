using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>A short practice route built from the factory tile set.</summary>
internal static class TrainingCourse
{
    public static LevelMap Map { get; } = Build();
    private static readonly MapObject Scanner = Map.Find("RESTART_POSITION");

    private static LevelMap Build()
    {
        const int columns = 96, rows = 16;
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
        for (int col = 49; col < 69; col++)
        {
            bool rib = col % 5 == 0;
            for (int row = 5; row <= 9; row++)
                tiles[row][col] = rib ? 359 : row == 5 ? 110 : row == 9 ? 135 : 105;
            tiles[10][col] = rib ? 359 : col % 2 == 0 ? 208 : 209;
        }
        for (int col = 31; col <= 45; col++)
        {
            tiles[6][col] = col % 3 == 0 ? 318 : 315;
            tiles[7][col] = col % 3 == 0 ? 352 : 322;
            tiles[8][col] = col % 3 == 0 ? 355 : 305;
        }

        // The hurdle uses the factory's paired end caps, side walls and floor joins.
        (tiles[9][7], tiles[9][8]) = (14, 15);
        (tiles[10][7], tiles[10][8]) = (11, 10);
        (tiles[11][7], tiles[11][8]) = (13, 12);

        // The shutter and lift use the same capped wall as the campaign doorways.
        void AddLintel(int col)
        {
            for (int row = 4; row < 7; row++)
                (tiles[row][col], tiles[row][col + 1]) = (11, 10);
            (tiles[7][col], tiles[7][col + 1]) = (43, 44);
        }

        AddLintel(16);

        // Sealed divider between ranges.
        for (int row = 4; row <= 10; row++)
        {
            tiles[row][47] = 11;
            tiles[row][48] = 10;
        }

        // Climb through the hatch, cross the gantry and ride down into the range.
        tiles[7][19] = 14;
        tiles[7][20] = 39;
        for (int col = 21; col <= 24; col++)
        {
            tiles[6][col] = col == 24 ? 236 : 235;
            tiles[7][col] = col == 24 ? 15 : col % 2 == 0 ? 26 : 47;
            for (int row = 8; row <= 10; row++)
                tiles[row][col] = col switch { 21 => 11, 24 => 10, _ => 28 };
        }
        for (int row = 8; row <= 10; row++) tiles[row][20] = 40;
        (tiles[11][21], tiles[11][22], tiles[11][23]) = (13, 28, 28);
        AddLintel(26);
        for (int row = 7; row <= 10; row++) tiles[row][25] = 127;
        (tiles[11][24], tiles[11][25], tiles[11][26]) = (12, 83, 93);

        var factory = FactoryArt.Campaign;
        var ladder = FactoryArt.LevelTwo.Bounds;
        var map = new LevelMap
        {
            Foreground = tiles, Scroll = factory.Scroll,
            Bounds = new(factory.Bounds) { [39] = ladder[39], [40] = ladder[40] },
            Background = factory.Background, Ambient = 46,
            Objects =
            [
                new(1, "START", 148, 334, 0, []),
                new(2, "SWITCH_ONCE", 875, 318, 0, []),
                new(3, "SWITCH_DOOR", 1020, 358, 0, [2]),
                new(4, "LADDER", 1200, 214, 0, [5]),
                new(5, "MARKER", 1260, 334, 0, []),
                new(6, "SMART_PLAT_SMALL", 1500, 238, 0, [7, 8]),
                new(7, "SENSOR", 1500, 238, 0, []),
                new(8, "SENSOR", 1500, 358, 0, []),
                new(9, "RESTART_POSITION", 1710, 312, 0, []),
                new(10, "MBULLET_ICON20", 1890, 320, 0, []),
                new(11, "ANT_ROOF", 2260, 180, 15, [], Health: 6),
                new(12, "HEALTH", 2500, 312, 0, []),
                new(13, "TP_DOOR", 2710, 336, 0, [14]),
                new(14, "TP_DOOR", 3050, 336, 0, [13]),
                new(15, "ROCKET_ICON2", 3230, 320, 0, []),
                new(16, "ANT_ROOF", 3590, 180, 15, [], Health: 10),
                new(17, "ANT_ROOF", 3740, 180, 15, [], Health: 10),
                new(18, "POWER_FAST", 4130, 312, 0, []),
                new(19, "NEXT_LEVEL", 5570, 342, 2, [20]),
                new(20, "NEXT_LEVEL_TOP", 5570, 252, 0, [19])
            ],
            Lights = new[] { 180, 480, 875, 1230, 1530, 1890, 2260, 2500, 2710, 3050, 3230, 3620, 3820, 4130, 4490, 4850, 5210, 5570 }
                .Select(x => new MapLight(x, 159, 0, 0, 18, 275, 2))
                .Append(new MapLight(690, 338, 0, 0, 8, 140, 1)).ToArray()
        };
        map.BuildCollision();
        return map;
    }

    public static void DrawHint(PixelSurface frame, Factory game)
    {
        bool pad = game.UsingGamepad;
        var lift = game.Devices.Lifts[0];
        var ladder = game.Devices.Ladders[0];
        var (step, hint) = game.X switch
        {
            < 270 => (1, pad ? "MOVE RIGHT WITH THE STICK OR D-PAD" : "MOVE RIGHT WITH D OR RIGHT ARROW"),
            < 550 => (2, pad ? "HOLD RIGHT AND TAP THE SOUTH BUTTON" : "HOLD RIGHT AND TAP W OR UP TO JUMP"),
            < 1090 when !game.Devices.Enabled(game.Devices.Switches[0]) =>
                (3, "PRESS DOWN AT THE SWITCH"),
            < 1090 => (3, "GO THROUGH THE OPEN DOOR"),
            < 1260 when game.Y > ladder.Start.Y =>
                (4, pad ? "STOP AT THE LADDER / HOLD UP" : "STOP AT THE LADDER / HOLD W OR UP"),
            < 1560 when !lift.Over(game.X) => (5, "WALK RIGHT ONTO THE LIFT"),
            < 1560 when lift.DeltaY != 0 => (5, "RIDE THE LIFT"),
            < 1560 when !lift.AtBottom => (5, "PRESS DOWN TO LOWER THE LIFT"),
            < 1560 => (5, "MOVE RIGHT OR PRESS UP TO RIDE BACK"),
            < 1770 when !game.CanRestore => (6, "PRESS DOWN AT THE SCANNER TO SAVE"),
            < 1770 when game.StationMessage == "SAVED" && game.MessageAge < 88 =>
                (6, "IF YOU DIE YOU RESTART HERE"),
            < 1980 => (7, "WALK OVER THE AMMO TO LOAD YOUR GUN"),
            < 2440 when game.Ants[0].Health > 0 => (8, pad ? "RIGHT STICK TO AIM / R2 OR RT TO FIRE" : "AIM WITH THE MOUSE / LEFT CLICK TO FIRE"),
            < 2940 => (9, "PRESS DOWN IN THE BLUE PORTAL"),
            < 3250 => (10, "PICK UP THE ROCKETS"),
            < 3890 => (11, pad ? "FIRE / BUMPERS CHANGE WEAPON" : "FIRE AT THE ANTS / WHEEL CHANGES WEAPON"),
            < 4170 when !game.HasSpeed => (12, "PICK UP THE LIGHTNING BOLT"),
            < 5240 when game.SpeedActive => (13, "SUPER SPEED / RELEASE TO SLOW DOWN"),
            < 5240 when game.HasSpeed => (13, pad ? "HOLD L2 OR LT TO RUN" : "DOUBLE TAP RIGHT OR D / HOLD TO RUN"),
            _ => (14, "PRESS DOWN AT THE EXIT")
        };
        var target = step switch
        {
            3 when !game.Devices.Enabled(game.Devices.Switches[0]) => game.Devices.Switches[0],
            6 when !game.CanRestore => Scanner,
            9 => game.Devices.Portals[0],
            14 => game.Devices.Exit,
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
