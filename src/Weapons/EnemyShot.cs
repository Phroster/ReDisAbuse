using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class EnemyShot
{
    private const int Damage = 5;
    private readonly Vector2 m_direction;
    private readonly bool m_orange, m_turret;
    private readonly int m_lifetime;
    private int m_speed, m_age;
    private bool m_reportPending;
    public Vector2 Velocity => m_direction * (m_speed * 0.5f);
    public LightSource Light => m_orange
        ? new(X, Y, 92, 84, new Vector3(1.18f, 0.27f, 0.08f), 0xff4920)
        : new(X, Y, 92, 84, new Vector3(1.1f, 0.77f, 0.16f), 0xffbb19);
    private Vector2 m_position;
    public int X => (int)m_position.X;
    public int Y => (int)m_position.Y;

    public EnemyShot(int x, int y, int targetX, int targetY)
    {
        m_position = new Vector2(x, y);
        m_direction = Vector2.Normalize(new Vector2(targetX, targetY) - m_position);
        m_speed = 18;
        m_lifetime = 50; // 450 pixels at nine pixels per tick.
    }

    public EnemyShot(int x, int y, Vector2 direction, bool orange)
    {
        m_position = new Vector2(x, y);
        m_direction = direction;
        m_turret = true;
        m_reportPending = true;
        m_orange = orange;
        // fire_object selects the round by gun type, ignoring spray.bullet_speed.
        m_speed = orange ? 6 : 15;
        m_lifetime = (orange ? 40 : 6) * 4;
    }

    public bool ReportDue(Factory game)
    {
        if (!m_reportPending) return false;
        int margin = m_age == 0 ? 80 : 12;
        if (X < game.Camera - margin || X >= game.Camera + Factory.Width + margin ||
            Y < game.CameraY - margin || Y >= game.CameraY + Factory.Height + margin) return false;
        m_reportPending = false;
        return true;
    }

    public bool Move(Factory game)
    {
        // One shareware tick is four updates here, and one original pixel is two.
        if (m_turret && m_age % 4 == 0) m_speed = m_speed * 6 / 5;
        int steps = (m_speed + (m_age++ & 1)) / 2;
        for (int i = 0; i < steps; i++)
        {
            var next = m_position + m_direction;
            if (Map.Solid((int)next.X, (int)next.Y) || game.Devices.StopsShot((int)next.X, (int)next.Y) ||
                game.Devices.RockAt((int)next.X, (int)next.Y) != null)
            {
                ProjectileEffects.Impact(game, X, Y, SparkBurst.SurfaceNormal(game.Devices, X, Y), m_turret);
                return false;
            }
            m_position = next;
            if (game.PlayerVisible && Math.Abs(game.X - X) <= 13 && Y >= game.Y - 54 && Y < game.Y)
            {
                game.HurtPlayer(Damage, DeathKind.Electrical);
                return false;
            }
            // Ants ignore each other's shots, but the ceiling guns can catch them in the crossfire.
            if (!m_turret) continue;
            foreach (var ant in game.Ants)
            {
                if (!ant.Active || !ant.Contains(X, Y, game.Tick)) continue;
                ant.Damage(game, Damage, X, m_direction.X);
                game.Sparks.Add(new SparkBurst(X, Y, game.Tick, -m_direction, organic: true));
                game.Play("impact", 0.75f, X, original: "anthit");
                return false;
            }
        }
        return m_age < m_lifetime;
    }

    public void Draw(PixelSurface frame, int cameraX, int cameraY)
    {
        int x = X - cameraX, y = Y - cameraY;
        int tx = x - (int)(m_direction.X * 16), ty = y - (int)(m_direction.Y * 16);
        ProjectileEffects.Glow(frame, x, y, tx, ty, 12, m_orange ? 0xff4920 : 0xffbb19);
        frame.Line(tx - 1, ty - 1, x - 1, y - 1, m_orange ? 0xff1600 : 0xbc9008, 3);
        frame.Line(tx, ty, x, y, m_orange ? 0xff9140 : 0xffffc8, 1);
        frame.Rect(x - 1, y - 1, 3, 3, 0xffffec);
    }
}
