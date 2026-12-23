using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class PlasmaBolt
{
    public const int GlowColour = 0xff2414, FlashColour = 0xff5030;
    public const int Speed = 12;
    public const int Damage = 5;
    public static readonly Vector3 LightColour = new(1.48f, 0.20f, 0.11f);

    private readonly Vector2 m_direction, m_tip;
    private Vector2 m_position;
    private int m_distance;
    public int X => (int)m_position.X;
    public int Y => (int)m_position.Y;
    public float DirectionX => m_direction.X;
    public Vector2 ImpactNormal { get; private set; }
    public bool Expired => m_distance >= 700;

    public PlasmaBolt(Factory game)
    {
        var pose = new PlayerPose(game);
        m_position = pose.Pivot;
        m_tip = pose.Tip;
        m_direction = pose.AimDirection(game);
    }

    public bool Move(Factory game, out Ant enemy)
    {
        enemy = null;
        // Check the whole first segment up to the tip, including when against a wall.
        bool first = m_distance == 0;
        var start = m_position;
        int steps = first ? (int)MathF.Ceiling(Vector2.Distance(start, m_tip)) : Speed;
        for (int i = 1; i <= steps; i++)
        {
            var next = first ? Vector2.Lerp(start, m_tip, i / (float)steps) : m_position + m_direction;
            if (Map.Solid((int)next.X, (int)next.Y) || game.Devices.StopsShot((int)next.X, (int)next.Y))
            {
                ImpactNormal = SparkBurst.SurfaceNormal(game.Devices, X, Y);
                game.Devices.Terrain.Hit((int)next.X, (int)next.Y, game.Tick);
                return false;
            }
            m_position = next;
            m_distance++;
            if (Expired) return false;
            if (game.Devices.RobotAt(X, Y) is { } robot)
            {
                robot.Damage(game, Damage, X, Y, m_direction);
                ImpactNormal = -m_direction;
                return false;
            }
            if (game.Devices.RockAt(X, Y) is { } rock)
            {
                rock.Damage(Damage);
                ImpactNormal = -m_direction;
                return false;
            }
            if (game.Devices.TurretAt(X, Y) is { } gun)
            {
                gun.Damage(game, Damage);
                ImpactNormal = -m_direction;
                return false;
            }
            foreach (var ant in game.Ants)
            {
                if (!ant.Active || !ant.Contains(X, Y, game.Tick)) continue;

                // The ellipse only determines the spray direction at the visible hit.
                int radiusX = ant.Grounded ? 33 : 22;
                const int radiusY = 21;
                int dx = X - ant.X, dy = Y - ant.CentreY;
                var normal = new Vector2(dx * radiusY * radiusY, dy * radiusX * radiusX);
                ImpactNormal = Vector2.Dot(normal, m_direction) < 0 ? Vector2.Normalize(normal) : -m_direction;
                enemy = ant;
                return false;
            }
        }
        return true;
    }

    public void Draw(PixelSurface frame, int cameraX, int cameraY)
    {
        int x = X - cameraX, y = Y - cameraY;
        int dx = (int)(m_direction.X * 6), dy = (int)(m_direction.Y * 6);
        ProjectileEffects.Glow(frame, x, y, x - 2 * dx, y - 2 * dy, 14, GlowColour);
        frame.Line(x - 2 * dx, y - 2 * dy, x, y, 0xe7190a, 3);
        frame.Line(x - dx, y - dy, x, y, 0xffd8ba, 2);
        frame.Rect(x - 1, y - 1, 4, 4, 0xffffff);
    }
}
