using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class SpecialShot
{
    private static readonly Sprite[] Spin = Sequence("grenade", 1, 8);
    private readonly MovingFire m_flame;
    private readonly PickupKind m_kind;
    private readonly bool m_hostile;
    private int Damage => Weapons.Damage(m_kind);
    private readonly Vector2 m_tip;
    private Vector2 m_position, m_velocity;
    private int m_age, m_bounces;
    private FloorFire m_trail;

    public int X => (int)m_position.X;
    public int Y => (int)m_position.Y;
    public LightSource Light => m_kind == PickupKind.Grenades
        ? new(X, Y, 44, 34, new Vector3(0.7f, 0.18f, 0.05f))
        : new(X, Y, 106, 85, new Vector3(1.35f, 0.62f, 0.14f), 0xff9125);

    public SpecialShot(int x, int y, Vector2 velocity)
    {
        m_kind = PickupKind.Grenades;
        m_position = new Vector2(x, y);
        m_velocity = velocity;
        m_hostile = true;
        m_age = 1;
    }

    public SpecialShot(Factory game, PickupKind kind)
    {
        var pose = new PlayerPose(game);
        m_kind = kind;
        if (kind == PickupKind.Firebombs) m_flame = new MovingFire(game.Tick);
        m_position = pose.Pivot;
        m_tip = pose.Tip;
        var aim = pose.AimDirection(game);
        m_velocity = aim * (kind == PickupKind.Rockets ? 7 : 10);
    }

    public bool Move(Factory game)
    {
        // Sweep from the waist on the first tick too, so the tip can't reach through a door.
        if (m_age > 0)
        {
            if (m_kind == PickupKind.Rockets) Guide(game);
            else m_velocity.Y += 0.25f;
        }
        m_flame?.Travel(m_velocity);
        var start = m_position;
        var end = m_age++ == 0 ? m_tip : start + m_velocity;
        int steps = (int)MathF.Ceiling(Vector2.Distance(start, end));
        for (int i = 1; i <= steps; i++)
        {
            var next = Vector2.Lerp(start, end, i / (float)steps);
            int x = (int)next.X, y = (int)next.Y;
            if (Map.Solid(x, y) || game.Devices.StopsShot(x, y))
            {
                if (game.Devices.Terrain.Contains(x, y))
                    game.Devices.Terrain.Hit(x, y, game.Tick, Damage);
                else if (Bounce(game)) return true;
                return Explode(game);
            }
            m_position = next;
            if (m_hostile && Math.Abs(game.X - X) < 14 && Y > game.Y - 52 && Y < game.Y)
                return Explode(game);
            if (!m_hostile && game.Devices.RobotAt(X, Y) != null) return Explode(game);
            if (game.Devices.TurretAt(X, Y) != null || game.Devices.RockAt(X, Y) != null) return Explode(game);
            foreach (var ant in game.Ants)
                if (ant.Active && ant.Contains(X, Y, game.Tick)) return Explode(game, ant);
        }
        if (m_age >= 90) return Explode(game);
        if (m_kind == PickupKind.Rockets)
        {
            // Overlapping exhaust wisps linger behind each turn of the rocket.
            double noise = ParticleNoise.RandomUnit(game.Tick * 397 + X);
            game.Smoke.Add(new SmokePuff(X - m_velocity.X, Y - m_velocity.Y, game.Tick,
                42 + (int)(noise * 16), -m_velocity.X + noise * 10 - 5, 0.69 + 0.32 * noise,
                0.45 + 0.18 * noise, 0.20 + 0.53 * noise));
        }
        else if (m_kind == PickupKind.Firebombs && m_age % 2 == 0)
            game.Smoke.Add(new SmokePuff(X, Y, game.Tick, 35, -m_velocity.X, 0.54, 0.28, 0.56));
        return true;
    }

    private void Guide(Factory game)
    {
        var direction = Vector2.Normalize(m_velocity);
        if (m_age > 6)
        {
            float best = 300;
            var desired = direction;
            foreach (var ant in game.Ants)
            {
                if (!ant.Active || ant.Burning) continue;
                Consider(ant.X, ant.CentreY);
            }
            foreach (var gun in game.Devices.Turrets)
                if (gun.Active) Consider(gun.TargetX, gun.TargetY);
            foreach (var robot in game.Devices.Robots)
                if (robot.CanLockOn(game.Devices)) Consider(robot.X, robot.CentreY);
            direction = Vector2.Normalize(Vector2.Lerp(direction, desired, 0.16f));

            void Consider(int x, int y)
            {
                var delta = new Vector2(x, y) - m_position;
                float distance = delta.Length();
                if (distance >= best || Vector2.Dot(direction, delta) <= distance * 0.82f ||
                    !game.ClearPath(X, Y, x, y)) return;
                best = distance;
                desired = delta / distance;
            }
        }
        m_velocity = direction * Math.Min(15, 7 + m_age * 0.55f);
    }

    private bool Bounce(Factory game)
    {
        if (m_kind == PickupKind.Rockets) return false;
        var normal = SparkBurst.SurfaceNormal(game.Devices, X, Y);
        if (Vector2.Dot(normal, m_velocity) >= 0) return false;
        if (m_kind == PickupKind.Grenades)
        {
            if (m_bounces++ != 0) return false;
            m_velocity = Vector2.Reflect(m_velocity, normal) * 0.58f;
            game.Play("clatter1", 0.46f, X);
        }
        else
        {
            if (normal.Y > -0.6f || m_bounces++ >= 5) return false;
            Burn(game, null, 52);
            int sign = m_velocity.X < 0 ? -1 : 1;
            m_velocity = new Vector2(sign * 5, -1.25f);
        }
        return true;
    }

    private bool Explode(Factory game, Ant direct = null)
    {
        Burn(game, direct, m_kind == PickupKind.Rockets ? 105 : 85);
        return false;
    }

    private void Burn(Factory game, Ant direct, int radius)
    {
        if (m_trail == null)
        {
            // The firebomb skips along the deck, feeding one continuous simulation.
            int run = m_kind == PickupKind.Firebombs ? (m_velocity.X < 0 ? -250 : 250) : 0;
            m_trail = new FloorFire(game.Devices.Terrain, Math.Min(X, X + run), Y, Math.Max(X, X + run), Y);
            game.Fires.Add(m_trail);
            game.Play("burst", 0.72f, X);
        }
        m_trail.Ignite(X, Y, radius / 10f);
        game.ShakeCocoons(X, Y, radius / 100f);
        game.Sparks.Add(new SparkBurst(X, Y, game.Tick));
        if (m_hostile)
        {
            float distance = Vector2.Distance(m_position, new Vector2((int)game.X, (int)game.Y - 24));
            if (distance < radius && game.ClearPath(X, Y, (int)game.X, (int)game.Y - 24))
                game.HurtPlayer(Math.Max(1, (int)(Damage * (1 - distance / radius))));
        }
        else foreach (var robot in game.Devices.Robots)
        {
            if (!robot.Active) continue;
            float distance = robot.Contains(X, Y) ? 0 : Vector2.Distance(m_position, new Vector2(robot.X, robot.CentreY));
            if (distance < radius && (distance == 0 || game.ClearPath(X, Y, robot.X, robot.CentreY)))
                robot.Damage(game, (int)(Damage * (1 - distance / radius)), X, Y,
                    distance == 0 ? m_velocity : new Vector2(robot.X - X, robot.CentreY - Y));
        }
        foreach (var rock in game.Devices.Rocks)
        {
            if (rock.Broken) continue;
            float distance = rock.Contains(X, Y) ? 0 : Vector2.Distance(m_position, new Vector2(rock.X, rock.CentreY));
            if (distance >= radius || distance > 0 && !game.ClearPath(X, Y, rock.X, rock.CentreY)) continue;
            rock.Damage((int)(Damage * (1 - distance / radius)));
        }
        foreach (var gun in game.Devices.Turrets)
        {
            if (!gun.Active) continue;
            float distance = gun.Contains(X, Y) ? 0 : Vector2.Distance(m_position, new Vector2(gun.TargetX, gun.TargetY));
            if (distance >= radius || distance > 0 && !game.ClearPath(X, Y, gun.TargetX, gun.TargetY)) continue;
            gun.Damage(game, (int)(Damage * (1 - distance / radius)));
        }
        foreach (var ant in game.Ants)
        {
            if (!ant.Active) continue;
            float distance = ant == direct ? 0 : Vector2.Distance(m_position, new Vector2(ant.X, ant.CentreY));
            if (distance >= radius || ant != direct && !game.ClearPath(X, Y, ant.X, ant.CentreY)) continue;
            int damage = (int)(Damage * (1 - distance / radius));
            if (damage == 0) continue;
            if (m_kind == PickupKind.Firebombs)
            {
                ant.Ignite(game.Tick, damage, X);
                continue;
            }
            ant.Damage(game, damage, X, Math.Sign(ant.X - X));
            game.Sparks.Add(new SparkBurst(ant.X, ant.CentreY, game.Tick, organic: true));
        }
    }

    public void Draw(PixelSurface frame, int cameraX, int cameraY)
    {
        int x = X - cameraX, y = Y - cameraY;
        if (m_kind == PickupKind.Rockets)
        {
            var tail = Vector2.Normalize(m_velocity) * 12;
            int u = x - (int)tail.X, v = y - (int)tail.Y;
            frame.Glow(u, v, 24, 16, 0xff6a12, 170);
            frame.Line(u - (int)tail.X, v - (int)tail.Y, u, v, 0xff9921, 3);
            frame.Line(u, v, x, y, 0x565968, 6);
            frame.Line(u, v - 1, x, y - 1, 0xc7ced1, 2);
            frame.Rect(x - 2, y - 2, 4, 4, 0xf84420);
            return;
        }
        if (m_flame != null)
        {
            m_flame.Draw(frame, x, y, 1, travelling: true);
            return;
        }
        var sprite = Spin[m_age / 3 % Spin.Length];
        sprite.Draw(frame, x - sprite.Width / 2, y - sprite.Height / 2, m_velocity.X < 0);
    }
}
