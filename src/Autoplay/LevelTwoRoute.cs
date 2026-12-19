using System.Numerics;
using static Disabuse.LevelTwoRoute.Action;

namespace Disabuse;

/// <summary>
/// Follow the landings in the second factory. Y is boot height, so a moving
/// lift or a fall through a hatch can't be mistaken for arrival on a floor.
/// </summary>
internal sealed class LevelTwoRoute
{
    private const int LookTicks = 34;
    internal enum Action { Walk, Look, Activate, Climb, Leap, JumpSwitch, Break }

    private static readonly (int X, int Y, Action Action)[] Route =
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

    private int m_goal, m_fightSince, m_lastThreat, m_holdUntil, m_lastTransfer;
    private bool m_jumped;
    public int Move { get; private set; }
    public int Vertical { get; private set; }
    public bool Use { get; private set; }
    public bool Jump { get; private set; }
    public Vector2? Block { get; private set; }
    public Vector2? Glance { get; private set; }

    public void Update(Factory game, bool fighting, bool blueAnt)
    {
        var (x, y, action) = Route[m_goal];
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
        if (action is Action.Leap or Action.JumpSwitch)
        {
            if (!m_jumped || !atHeight)
            {
                Jump = game.Grounded;
                m_jumped |= Jump;
                return;
            }
            if (action == Action.JumpSwitch && Move == 0) arrived = true;
        }
        if (action == Action.Break && game.Y < 1900)
            Block = new Vector2((int)game.X - 110, (int)game.Y - 29);

        if (arrived)
        {
            Use = action is Action.Activate or Action.JumpSwitch;
            if (action == Action.Look) m_holdUntil = game.Tick + LookTicks;
            else if (action is Action.Leap or Action.JumpSwitch) m_holdUntil = game.Tick + 10;
            else if (Use && game.Devices.LiftUnder(game.X, game.Y) == null) m_holdUntil = game.Tick + 12;
            if (m_goal < Route.Length - 1) m_goal++;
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
