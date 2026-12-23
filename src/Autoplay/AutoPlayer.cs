using System.Numerics;
using static Disabuse.Factory;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// Knows the route through the factory. Combat decisions use the current
/// view of the room and feed the same movement and attack logic as a player.
/// </summary>
internal sealed class AutoPlayer(LevelMap level)
{
    private const int LookTicks = 52;
    private static readonly MapObject Exit = Campaign.Find("NEXT_LEVEL");
    private static readonly MapObject Battery = Campaign.Linked(Campaign.Objects.First(o =>
        o.Kind == "SPRAY_GUN" && Campaign.Linked(o).Kind == "SWITCH"));
    private static readonly AutoGoal[] Route =
    [
        new(334, 150, ExploreTo: 1300),                         // Starting passage
        new(90, 746, LookAround: true), new(1050, 746, Use: true),
        new(1270, 746, LookAround: true), new(2010, 836),
        new(2170, 836, ExploreTo: 2330),                        // Ceiling nest
        new(690, 1310, Use: true), new(690, 1684, LookAround: true), // Ride the lift
        new(2308, 1676), new(2130, 2224, LookAround: true),     // Trigger the collapsing floor
        new(1986, 2210), new(1818, 2210), new(1674, 2210),     // Land on the grenade packs after dodging
        new(Battery.X, Battery.Y, Use: true, LookAround: true), // Draw pursuing ants under the guns
        new(1020, 2330, Drop: true), new(1098, 2480, ExploreTo: 1600),
        new(990, 2900, LookAround: true), new(1900, 2890, LookAround: true),
        new(4350, 2880, Use: true), new(4350, 1440, LookAround: true), // Ride the second lift up
        new(3810, 1440, Use: true), new(3870, 2600, Drop: true), // Centre the fall through the trapdoors
        new(3390, 3290, LookAround: true),                      // Wait for the lower hatch
        new(4680, 3290, Use: true), new(2940, 2090, Use: true),
        new(2826, 1280, Use: true), new(2640, 1280, Use: true),  // Redirect the pad at the console
        new(2832, 2510), new(3040, 2510), new(2936, 2510, Use: true),
        new(3490, 1140, LookAround: true), new(4320, 1140, Use: true),
        new(3540, 414, Drop: true), new(3410, 628, ExploreTo: 3150),
        new(4500, 628, LookAround: true), new(Exit.X, Exit.Y - 12, Use: true)
    ];

    private readonly FactoryRoute m_route = level.Number >= 2 ? new FactoryRoute(level) : null;
    private int m_goal, m_lastTransfer;
    private int m_lookUntil, m_fireAfter, m_fightSince, m_lastThreat;
    private int m_exploringSince, m_enterAfter;
    private Ant m_target;
    private bool m_jumpingForHeart;
    private Vector2 m_previous, m_aim;
    public int Move { get; private set; }
    public int Vertical => m_route?.Vertical ?? 0;
    public bool Use { get; private set; }
    public bool Jump { get; private set; }
    public bool Fire { get; private set; }
    public (int X, int Y) Aim { get; private set; }

    public void Update(Factory game)
    {
        if (m_route != null)
        {
            FollowRoute(game);
            return;
        }
        var goal = Route[m_goal];
        double dx = goal.X - game.X;
        Move = Math.Abs(dx) < 10 ? 0 : Math.Sign(dx);
        Use = Jump = false;
        int x = (int)game.X, y = (int)game.Y - 29;
        if (game.Transfers != m_lastTransfer)
        {
            m_lastTransfer = game.Transfers;
            m_target = null;
            m_fightSince = 0;
            m_lookUntil = game.Tick + LookTicks;
        }

        var target = ChooseTarget(game, x, y, out int nearby);
        if (target != null && target != m_target)
            m_fireAfter = game.Tick + (nearby > 0 ? 3 : m_target == null ? 11 : 5);

        // A hostile interrupts the sweep. Keep aiming at a live turret
        // instead of looking past it when we step out of a teleporter.
        if (game.Tick < m_lookUntil && game.Grounded && target == null)
        {
            Move = 0;
            var gun = ChooseTurret(game, x, y);
            if (gun != null && game.Weapons.Ready) game.Weapons.Select(PickupKind.Bullets);
            float t = 1 - (m_lookUntil - game.Tick) / (float)LookTicks;
            float height = Math.Abs(dx) < 300 ? 46 : 95;
            var glance = new Vector2(Math.Sign(dx) * (80 + 100 * t), -height * MathF.Sin(t * MathF.PI));
            AimAt(game, null, gun, x, y, glance);
            m_target = null;
            return;
        }
        m_lookUntil = 0;
        Vector2? wall = null;
        bool arrived = Move == 0 && game.Y >= goal.Depth && (game.Grounded || goal.Drop);
        if (goal.ExploreTo != 0)
        {
            if (arrived && m_exploringSince == 0) m_exploringSince = game.Tick;
            // Skip a missed ledge or a room that could stall the recording.
            if (game.Y > goal.Depth + 100 || m_exploringSince != 0 && game.Tick - m_exploringSince > 600)
                NextGoal();
            else if (m_exploringSince != 0)
            {
                Move = 0;
                if (target == null && game.Grounded && Explore(game, goal, out wall))
                    NextGoal();
            }
        }
        else if (arrived && game.Devices.LiftUnder(game.X, game.Y) is not { DeltaY: not 0 })
        {
            if (goal.LookAround) m_lookUntil = game.Tick + 1 + LookTicks;
            Use = goal.Use;
            NextGoal();
        }
        if (game.Grounded && Math.Abs(dx) > 48 && game.Devices.LiftUnder(game.X, game.Y) == null)
        {
            // Hold the room through a burst and the gaps between successive
            // attackers. Move on if the same fight stops making progress.
            bool onTrap = game.Devices.Terrain.Contains(x, (int)game.Y + 1);
            if (target != null && !onTrap)
            {
                if (game.Tick - m_lastThreat > 24 || m_fightSince == 0) m_fightSince = game.Tick;
                m_lastThreat = game.Tick;
                if (game.Tick - m_fightSince < 180 && nearby == 0) Move = 0;
            }
            else if (!onTrap && m_fightSince > 0 && game.Tick - m_lastThreat < 19) Move = 0;
            if (m_exploringSince == 0 && nearby == 0 && !onTrap && !goal.Drop &&
                (target == null || game.Health <= MaxHealth / 2))
                SeekPickup(game, x, y, includeAmmo: target == null && ChooseTurret(game, x, y) == null);
            // Jumping left here lands back on the starting walkway, above the ramp to the lift.
            bool enteringRamp = goal.Depth == 1310 && x is > 1830 and < 2200;
            Jump = !enteringRamp && (nearby > 0 && target.Grounded || IncomingShot(game, x, y));
        }

        // Don't stop for a heart or a fight under a falling boulder.
        foreach (var rock in game.Devices.Rocks)
            if (rock.Released && !rock.Broken && rock.X - x is >= -55 and <= 100 && rock.Y < game.Y &&
                Math.Abs(dx) > 48)
            {
                Move = Math.Sign(dx);
                Jump = false;
                break;
            }

        // Jump a fallen boulder if a fight kept us from running underneath.
        // Breaking one at point-blank range leaves no room to dodge the fragments.
        if (game.Grounded && Move != 0)
            foreach (var rock in game.Devices.Rocks)
                if (rock.Released && rock.Blocks(x + Move * 5, (int)game.Y))
                    Jump = true;

        var turret = target == null && wall == null ? ChooseTurret(game, x, y) : null;
        if (game.Weapons.Ready && turret != null)
            game.Weapons.Select(PickupKind.Bullets);
        else if (game.Weapons.Ready && (target != null || wall != null))
        {
            int range = target == null ? 0 : Math.Abs(target.X - x);
            // If the arc keeps missing a ceiling panel, finish it with a straight shot.
            bool tryGrenade = wall != null ? game.Tick - m_exploringSince < 160 : range is > 75 and < 240;
            game.Weapons.Select(range > 75 && game.Firebombs > 0 && target.Grounded ? PickupKind.Firebombs
                : range > 90 && game.Rockets > 0 ? PickupKind.Rockets
                : tryGrenade && game.Grenades > 0 ? PickupKind.Grenades
                : PickupKind.Bullets);
        }
        AimAt(game, target, wall ?? turret, x, y);
        if (target != null && game.Tick < m_fireAfter) Fire = false;
        m_target = target;
    }

    private void FollowRoute(Factory game)
    {
        int x = (int)game.X, y = (int)game.Y - 29;
        var ant = ChooseTarget(game, x, y, out int nearby);
        var robot = nearby == 0 ? ChooseRobot(game, x, y) : null;
        if (robot != null) ant = null;
        Vector2? fixture = robot != null ? new Vector2(robot.BodyX, robot.CentreY)
            : ant == null ? ChooseTurret(game, x, y) : null;
        int previousMove = Move;
        // A leaping ant can disappear behind the lip of an alcove. Don't
        // run underneath it as soon as we lose the shot.
        bool overhead = ant == null && m_target is { Active: true, Grounded: false } &&
                        Math.Abs(m_target.X - x) < 200 && y - m_target.CentreY is > 0 and < 160;
        m_route.Update(game, ant != null || fixture != null || overhead, ant?.Blue == true);
        Move = m_route.Move;
        Jump = m_route.Jump;
        Use = m_route.Use;
        if (robot is { IsCleaner: true } && game.Grounded && !Jump && !Use && Math.Abs(game.Y - robot.Y) < 52)
        {
            // Give the rollers room while firing, without backing off a ledge.
            int away = Math.Sign(x - robot.BodyX);
            int distance = Math.Abs(robot.BodyX - x);
            const int danger = 130;
            int clearance = previousMove == away ? 195 : danger;
            Move = distance < clearance && CanBackUp(x, (int)game.Y, away) ? away : 0;
            Jump = Move == 0 && distance < danger;
        }
        // Leave room to fire under low ceilings and when a blue ant can
        // survive the burst and land on us at the end of a long dive.
        int feet = (int)game.Y;
        bool lowCeiling = ant != null && (!Map.Fits(x - 48, feet - 62) || !Map.Fits(x + 48, feet - 62));
        if ((lowCeiling || ant?.Blue == true) && game.Grounded && !Jump && !Use && Move == 0 && Math.Abs(ant.Y - game.Y) < 56 &&
            Math.Abs(ant.X - x) < 110)
        {
            int away = x == ant.X ? -game.Facing : Math.Sign(x - ant.X);
            if (CanBackUp(x, feet, away)) Move = away;
        }
        if (ant == null && fixture == null) fixture = m_route.Block;
        if (game.Grounded) m_jumpingForHeart = false;
        if (m_jumpingForHeart)
            Move = 0;
        else if (m_route.CanDetour && game.Grounded && !Jump && !Use && Move != 0 && !overhead &&
                 fixture == null && ant == null && game.Devices.LiftUnder(game.X, game.Y) == null)
            SeekPickup(game, x, y, includeAmmo: true);
        if (game.Weapons.Ready)
        {
            // Keep a few grenades for the tougher blue ants and machines.
            bool grenade = robot != null || game.Level == LevelTwo && m_route.Block != null ||
                           game.Level == LevelThree && ant != null && Math.Abs(ant.X - x) < 215 ||
                           ant != null && (ant.Blue || game.Grenades > 4 || lowCeiling) && Math.Abs(ant.X - x) is > 65 and < 235;
            bool swarm = game.Level == LevelThree && ant != null && NearActiveSwitch(game.Devices, x, y);
            game.Weapons.Select(swarm && game.Firebombs > 0 && ant.Grounded ? PickupKind.Firebombs
                : (robot != null || swarm) && game.Rockets > 0 ? PickupKind.Rockets
                : grenade && game.Grenades > 0 ? PickupKind.Grenades : PickupKind.Bullets);
        }
        if (ant != null && ant != m_target) m_fireAfter = game.Tick + (nearby > 0 ? 2 : 5);
        AimAt(game, ant, fixture, x, y, m_route.Glance);
        if (ant != null && game.Tick < m_fireAfter) Fire = false;
        if (!overhead) m_target = ant;
    }

    private static bool NearActiveSwitch(MapDevices devices, int x, int y)
    {
        foreach (var button in devices.Switches)
            if (devices.Enabled(button) && Math.Abs(button.X - x) < 350 && Math.Abs(button.Y - y) < 80) return true;
        return false;
    }

    private static bool CanBackUp(int x, int feet, int direction) =>
        Map.Fits(x + direction * 6, feet) && Map.Solid(x + direction * 24, feet + 4);

    private static FactoryRobot ChooseRobot(Factory game, int x, int y)
    {
        FactoryRobot target = null;
        int best = 340;
        foreach (var robot in game.Devices.Robots)
        {
            if (!robot.Active || robot.BodyX - game.CombatLeft is < 8 or >= StandardWidth - 8 ||
                robot.CentreY - game.CameraY is < 8 or >= Height - 8) continue;
            int distance = Math.Abs(robot.BodyX - x) + Math.Abs(robot.CentreY - y);
            if (distance >= best || !game.ClearPath(x, y, robot.BodyX, robot.CentreY)) continue;
            best = distance;
            target = robot;
        }
        return target;
    }

    private void NextGoal()
    {
        if (m_goal < Route.Length - 1) m_goal++;
        m_exploringSince = m_enterAfter = 0;
    }

    private bool Explore(Factory game, AutoGoal goal, out Vector2? wall)
    {
        wall = null;
        int x = (int)game.X, y = (int)game.Y - 32;
        int direction = Math.Sign(goal.ExploreTo - goal.X);
        int best = int.MaxValue;
        foreach (var piece in game.Devices.Terrain.Sections)
        {
            if (piece.Broken || piece.Trigger != null || piece.CentreY > y + 16 || y - piece.CentreY > 180 ||
                !goal.InRoom(piece.CentreX)) continue;
            bool overhead = piece.Top + piece.Height < y - 50;
            int u = overhead ? piece.CentreX : direction > 0 ? piece.Left : piece.Left + piece.Width - 1;
            int v = overhead ? piece.Top + piece.Height - 1 : piece.CentreY;
            if (u - game.CombatLeft is < 8 or >= StandardWidth - 8 || v - game.CameraY is < 8 or >= Height - 8 ||
                !game.ClearPath(x, y, overhead ? u : u - direction, overhead ? v + 1 : v)) continue;
            // Prefer the exposed weak panel that releases the rest of the wall.
            int score = Math.Abs(u - x) + Math.Abs(v - y) - (piece.OpensPassage ? 180 : 0);
            if (score >= best) continue;
            best = score;
            wall = new Vector2(u, v);
        }
        if (wall != null)
        {
            m_enterAfter = game.Tick + 34;
            return false;
        }
        if (game.Tick < m_enterAfter) return false;

        // Walk through every pack, including drops from the ceiling. Revisit
        // anything missed during combat before rejoining the main route.
        int next = goal.ExploreTo;
        int nearest = int.MaxValue;
        foreach (var item in game.Devices.Pickups)
        {
            if (!item.Available || item.IsHeart && game.Health == MaxHealth ||
                !goal.InRoom(item.X) || Math.Abs(item.CentreY - y) > 64) continue;
            int distance = Math.Abs(item.X - x);
            if (distance >= nearest) continue;
            nearest = distance;
            next = item.X;
        }
        Move = Math.Sign(next - x);
        return nearest == int.MaxValue && Math.Abs(next - x) < 10;
    }

    private Ant ChooseTarget(Factory game, int x, int y, out int nearby)
    {
        nearby = 0;
        Ant best = null;
        float bestScore = float.MaxValue;
        foreach (var ant in game.Ants)
        {
            if (!ant.Active || ant.Burning || ant.X - game.CombatLeft is < 8 or >= StandardWidth - 8 ||
                ant.CentreY - game.CameraY is < 8 or >= Height - 8) continue;
            int dx = ant.X - x, dy = ant.CentreY - y;
            float range = MathF.Sqrt(dx * dx + dy * dy);
            if (range > 325 || !game.ClearPath(x, y, ant.X, ant.CentreY)) continue;
            if (range < 78) nearby++;
            // Prefer a clear threat in our lane and finish a burst before switching targets.
            float score = range + Math.Abs(dy) * 0.35f;
            if (ant == m_target) score -= 54;
            if (ant.Health <= PlasmaBolt.Damage) score -= 32;
            if (range < 70) score -= 80;
            if (score >= bestScore) continue;
            bestScore = score;
            best = ant;
        }
        return best;
    }

    private static Vector2? ChooseTurret(Factory game, int x, int y)
    {
        Vector2? target = null;
        int best = 325 * 325;
        foreach (var gun in game.Devices.Turrets)
        {
            if (!gun.Active || gun.TargetX - game.CombatLeft is < 8 or >= StandardWidth - 8 ||
                gun.TargetY - game.CameraY is < 8 or >= Height - 8) continue;
            int dx = gun.TargetX - x, dy = gun.TargetY - y;
            int distance = dx * dx + dy * dy;
            if (distance >= best || !game.ClearPath(x, y, gun.TargetX, gun.TargetY)) continue;
            best = distance;
            target = new Vector2(gun.TargetX, gun.TargetY);
        }
        return target;
    }

    private void AimAt(Factory game, Ant ant, Vector2? fixture, int x, int y, Vector2? glance = null)
    {
        var origin = new Vector2(x, y);
        var point = fixture ?? origin + (glance ?? new Vector2(game.Facing * 126, 0));
        if (ant != null)
        {
            point = new Vector2(ant.X, ant.CentreY);
            var velocity = ant == m_target ? point - m_previous : Vector2.Zero;
            m_previous = point;
            float travel = Math.Max(0, Vector2.Distance(origin, point) - 30) / PlasmaBolt.Speed;
            var lead = point + Vector2.Clamp(velocity * travel, new Vector2(-36, -28), new Vector2(36, 28));
            if (game.ClearPath(x, y, (int)lead.X, (int)lead.Y)) point = lead;
            // Land short of the ant so the fire skips through the group along the floor.
            if (game.Weapons.Selected == PickupKind.Firebombs && ant.Grounded && Math.Abs(ant.Y - game.Y) < 10)
                point.Y = ant.Y + 12;
        }

        if (game.Weapons.Selected == PickupKind.Grenades && (ant != null || fixture != null))
        {
            float ticks = Math.Max(0, Vector2.Distance(point, origin) - 30) / 10;
            point.Y -= 0.125f * ticks * ticks;
        }

        // Sweep the crosshair between threats. Snap back into view after a transfer.
        if (game.Tick == 0 || Vector2.DistanceSquared(m_aim, origin) > StandardWidth * StandardWidth)
            m_aim = point;
        var delta = point - m_aim;
        float speed = ant == null ? 12 : 32;
        m_aim += delta * Math.Min(1, speed / Math.Max(1, delta.Length()));
        int left = (int)game.CombatLeft;
        Aim = (Math.Clamp((int)m_aim.X - left, 8, StandardWidth - 9) + left - (int)game.Camera,
               Math.Clamp((int)m_aim.Y - (int)game.CameraY, 8, Height - 9));
        Fire = (ant != null || fixture != null) && Vector2.DistanceSquared(point, m_aim) < 12 * 12;
    }

    private void SeekPickup(Factory game, int x, int y, bool includeAmmo = false)
    {
        int reach = 115;
        foreach (var item in game.Devices.Pickups)
        {
            if (!item.Available || item.Kind == PickupKind.Speed || game.Devices.ReservedForPortal(item)) continue;
            if (item.IsHeart ? game.Health >= MaxHealth : !includeAmmo || game.Weapons[item.Kind] >= Weapons.Capacity) continue;
            int height = y - item.CentreY;
            bool overhead = item.IsHeart && m_route != null && height is > 24 and <= 125;
            if (!overhead && Math.Abs(height) > 24) continue;
            int distance = Math.Abs(item.X - x);
            // Stop just before a ceiling slot so momentum carries us beneath it.
            if (overhead && (distance > 12 || Math.Sign(item.X - x) != Move)) continue;
            if (distance >= reach || !item.IsHeart && distance > 75) continue;
            if (!game.ClearPath(x, y, item.X, item.CentreY)) continue;
            // Don't chase a heart across a shaft.
            int direction = Math.Sign(item.X - x);
            int step = 0;
            while (step < distance && Map.Solid(x + step * direction, y + 34)) step += 6;
            if (step < distance) continue;
            if (overhead)
            {
                // Drop back through the same slot before continuing.
                if (!Map.Fits(x, (int)game.Y - height)) continue;
                Jump = m_jumpingForHeart = true;
                Move = 0;
                return;
            }
            reach = distance;
            Move = direction;
        }
    }

    private bool IncomingShot(Factory game, int x, int y)
    {
        foreach (var shot in game.EnemyShots)
        {
            var relative = shot.Velocity - new Vector2(Move * (float)RunSpeed, 0);
            var offset = new Vector2(x - shot.X, y - shot.Y);
            float time = Vector2.Dot(offset, relative) / relative.LengthSquared();
            if (time is > 0 and < 15 && Vector2.DistanceSquared(offset, relative * time) < 32 * 32)
                return true;
        }
        return false;
    }
}
