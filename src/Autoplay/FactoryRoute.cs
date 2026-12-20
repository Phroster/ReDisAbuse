using System.Numerics;
using static Disabuse.FactoryRoute.Action;

namespace Disabuse;

/// <summary>
/// Follow the landings in the later factories. Y is boot height, so a moving
/// lift or a fall through a hatch can't be mistaken for arrival on a floor.
/// </summary>
internal sealed class FactoryRoute(LevelMap level)
{
    private const int LookTicks = 34;
    internal enum Action { Walk, Look, Activate, Climb, Leap, JumpSwitch, Break, Rise, Cross, LavaPad, Drop, Ride, Cache }

    private static readonly (int X, int Y, Action Action)[] Second =
    [
        // Unbolt the twin shutters upstairs before taking the long lift.
        (86, 1414, Look), (86, 1174, Climb), (500, 1174, Walk), (868, 1144, Leap),
        (868, 1144, Activate), (86, 1174, Walk), (86, 1414, Climb),
        (1290, 1474, Activate), (1290, 784, Look), (236, 604, Activate), (1680, 784, Activate),

        // Drop into the gun room. The switch is above two linked ladders.
        (1808, 1984, Look), (2008, 1984, Walk), (2008, 1594, Climb),
        (2008, 1594, Activate), (2008, 1984, Climb), (2398, 1984, Walk),
        (2522, 1900, Leap), (2522, 1900, Activate),

        // Pass the save point, double back under it and open the lift room.
        (3052, 1684, Look), (3428, 1834, Walk), (3148, 1834, Activate),
        (4230, 2044, Activate), (4230, 1864, Walk), (4590, 1864, Activate),
        (4230, 1864, Activate), (4230, 2044, Walk), (3570, 2554, Look),
        (3750, 2554, Activate), (3750, 2374, Walk),

        // The two outside switches release the trapdoor. Leave the middle one off.
        (4510, 2374, Activate), (4648, 2374, Activate), (4648, 2584, Walk),
        (5440, 2794, Look), (5732, 2794, Walk), (5732, 2434, Climb),
        (5658, 2344, Leap), (5426, 2254, Leap), (5426, 2524, Climb),
        (5486, 2524, Activate), (5426, 2524, Walk), (5426, 2254, Climb),
        (5640, 2254, Walk), (5898, 2434, Leap), (5992, 2344, Leap),
        (6098, 2254, Leap), (6098, 2254, Activate),

        // Upper gallery, then the return pad to the lower corridor.
        (4050, 1264, Activate), (4050, 1144, Walk), (4114, 1144, Walk),
        (3986, 1144, Activate), (4050, 1144, Activate), (4050, 1264, Walk),
        (3600, 1264, Activate), (1890, 2794, Activate), (1890, 2614, Look),
        // Let the first grenade pass before jumping into the air jets.
        (2082, 2614, Look), (2690, 2614, Leap), (2690, 2614, Activate),
        (1890, 2794, Walk), (1890, 2614, Leap), (1502, 2614, Activate),

        // Alternate sides of the stairwell. Each jump starts from a solid landing.
        (1732, 2614, Walk), (1650, 2524, Leap), (1783, 2434, Leap),
        (1652, 2354, Leap), (1776, 2254, Leap), (1755, 2254, Walk), (1569, 2194, Leap),
        (1110, 2164, Walk), (1110, 1834, Climb), (728, 2428, Break),

        // Restock and activate the scanner that opens the final shutter.
        (1042, 2524, Walk), (1010, 2524, Leap), (928, 2524, Activate),
        (142, 2734, Walk), (142, 2652, JumpSwitch),
        (210, 2734, Walk), (210, 2614, Leap), (210, 2614, Activate),
        (210, 2494, Walk), (86, 1744, Climb), (210, 1744, Activate)
    ];

    private static readonly (int X, int Y, Action Action)[] Third =
    [
        // The lower switch unlocks the lift above the starting shaft.
        (1432, 244, Look), (1920, 1084, Look), (2350, 1084, Walk), (1710, 1084, Activate),
        (1710, 1354, Walk), (2332, 1354, Activate), (1710, 1354, Activate),
        (1710, 1084, Walk), (1930, 1084, Walk), (1830, 964, Leap), (1830, 964, Activate),
        (1830, 784, Walk), (1845, 784, Walk), (2000, 784, Leap), (2310, 784, Walk),
        (1995, 784, Walk), (1840, 784, Leap), (1648, 784, Walk), (1648, 604, Climb),
        (810, 604, Activate), (810, 694, Walk), (585, 784, Walk),
        (1158, 784, Activate),

        // Steer left as the hatch drops us past the cache. Shoot both
        // cracked panels before entering, then return to the same shaft.
        (626, 1093, Cache), (135, 1294, Look), (270, 1204, Leap), (387, 1096, Leap), (930, 2014, Look),

        // Jump straight up the narrow gap before steering onto the ledge.
        (1462, 2014, Walk), (1410, 1924, Rise), (1550, 1864, Leap),
        (2004, 1864, Activate), (1460, 2014, Drop), (82, 2014, Walk), (400, 2014, Walk),
        (320, 1924, Leap), (245, 1864, Leap), (90, 1864, Activate),
        (90, 1714, Walk), (346, 1714, Walk), (390, 1624, Leap), (490, 1550, Leap),
        (930, 1414, Walk), (1380, 1624, Activate),

        // Hit the high switch over the ramp, then double back below the jet.
        (3570, 1624, Drop), (3570, 1534, Leap), (3570, 1534, Activate),
        (3946, 1196, JumpSwitch), (3430, 1624, Drop),
        (4060, 1624, Walk), (4200, 1525, Leap),
        (4540, 1414, Walk), (4690, 1414, Cross), (4780, 1414, Walk),
        (4930, 1414, Cross), (5020, 1414, Walk), (5170, 1414, Cross),
        (5260, 1414, Walk), (5410, 1414, Cross), (5580, 1414, LavaPad),

        // Open the twin doors. The switch beyond them starts a timed ambush
        // and eventually drops the floor onto the pad in the return shaft.
        (4110, 484, Activate), (4110, 904, Walk), (3818, 904, Activate),
        (3620, 904, Walk), (3550, 814, Leap), (3440, 724, Leap),
        (3150, 994, Walk), (3150, 994, Ride), (3150, 394, Walk),
        (2690, 424, Activate), (2440, 350, Drop), (2940, 424, Drop), (2940, 506, Drop), (2878, 506, Activate),
        (3240, 2494, Look), (3830, 2494, Walk), (5250, 2584, Drop), (5010, 2584, Activate)
    ];

    private readonly (int X, int Y, Action Action)[] m_route = level == FactoryArt.LevelThree ? Third : Second;
    private int m_goal, m_fightSince, m_lastThreat, m_holdUntil, m_lastTransfer;
    private bool m_jumped;
    public bool CanDetour => m_route[m_goal].Action is Action.Walk or Action.Look or Action.Activate;
    public int Move { get; private set; }
    public int Vertical { get; private set; }
    public bool Use { get; private set; }
    public bool Jump { get; private set; }
    public Vector2? Block { get; private set; }
    public Vector2? Glance { get; private set; }

    public void Update(Factory game, bool fighting, bool blueAnt)
    {
        var (x, y, action) = m_route[m_goal];
        if (action == Action.LavaPad)
        {
            // Both pads lead up from the lava chamber, even if we missed a jump.
            if (game.Y > y + 200) y = 1744;
            action = Action.Activate;
        }
        double dx = x - game.X, dy = y - game.Y;
        Move = Math.Abs(dx) < 10 ? 0 : Math.Sign(dx);
        Vertical = 0;
        Use = Jump = false;
        Block = Glance = null;
        if (game.Transfers != m_lastTransfer)
        {
            m_lastTransfer = game.Transfers;
            m_holdUntil = game.Tick + LookTicks;
        }
        if (game.Tick < m_holdUntil)
        {
            Move = 0;
            Glance = new Vector2(Math.Sign(dx) * 125, -65 * MathF.Sin((m_holdUntil - game.Tick) * MathF.PI / LookTicks));
            return;
        }

        if (action == Action.Climb && (Move == 0 || game.Climbing))
        {
            Move = 0;
            if (Math.Abs(dy) > 2 || game.Climbing)
            {
                Vertical = Math.Sign(dy);
                return;
            }
        }

        bool atHeight = Math.Abs(dy) < 12;
        bool arrived = Move == 0 && atHeight && game.Grounded;
        if (action == Action.Rise && game.Y > y) Move = 0;
        if (action is Action.Leap or Action.JumpSwitch or Action.Rise or Action.Cross)
        {
            if (action == Action.Cross && game.Y > y + 100)
            {
                m_goal = Array.FindIndex(m_route, m_goal, goal => goal.Action == Action.LavaPad);
                m_jumped = false;
                return;
            }
            if (!m_jumped || !atHeight)
            {
                Jump = game.Grounded;
                m_jumped |= Jump;
                return;
            }
            if (action == Action.JumpSwitch && Move == 0) arrived = true;
        }
        if (action == Action.Cache && arrived)
        {
            foreach (var panel in game.Devices.Terrain.Sections)
            {
                if (panel.Broken || panel.Trigger != null || panel.CentreX is < 400 or > 540 ||
                    panel.CentreY is < 910 or > 1030) continue;
                Block = new Vector2(panel.CentreX, panel.CentreY);
                return;
            }
        }
        if (action == Action.Break && game.Y < 1900)
            Block = new Vector2((int)game.X - 110, (int)game.Y - 29);

        if (arrived && action == Action.Ride && game.Devices.LiftUnder(game.X, game.Y) is not { DeltaY: 0 }) return;
        if (arrived && action == Action.Activate && game.Devices.LiftUnder(game.X, game.Y) is { DeltaY: not 0 }) return;
        if (arrived)
        {
            Use = action is Action.Activate or Action.JumpSwitch or Action.Ride;
            if (action == Action.Look) m_holdUntil = game.Tick + LookTicks;
            else if (action is Action.Leap or Action.JumpSwitch) m_holdUntil = game.Tick + 10;
            else if (Use && game.Devices.LiftUnder(game.X, game.Y) == null) m_holdUntil = game.Tick + 12;
            if (m_goal < m_route.Length - 1) m_goal++;
            m_jumped = false;
            m_fightSince = 0;
            return;
        }
        // When badly hurt, drop back to cover instead of standing on the
        // exposed switch platform trading shots with the grenade thrower.
        if (action == Action.Walk && dy > 100 && game.Health <= Factory.MaxHealth / 2) return;

        // Separate attacks along the same passage each deserve a chance
        // to clear. Brief gaps in line of sight still count as one fight.
        if (fighting)
        {
            if (game.Tick - m_lastThreat > 45) m_fightSince = 0;
            m_lastThreat = game.Tick;
        }
        if (fighting && game.Grounded && Math.Abs(dx) > 48 &&
            action is Action.Walk or Action.Activate or Action.Look && game.Devices.LiftUnder(game.X, game.Y) == null)
        {
            if (m_fightSince == 0) m_fightSince = game.Tick;
            // A blue ant can take fifteen plasma hits. Allow for missed shots
            // while it bounds across the corridor, but never wait indefinitely.
            if (game.Tick - m_fightSince < (blueAnt ? 330 : 200)) Move = 0;
        }
    }
}
