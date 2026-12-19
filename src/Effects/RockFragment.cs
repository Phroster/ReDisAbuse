using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class RockFragment(int x, int y, int vx, int vy)
{
    private static readonly Sprite Image = Get("bsmall");
    private int m_age;
    private double m_x = x, m_y = y;
    private int X => (int)m_x;
    private int Y => (int)m_y;

    public bool Update(Factory game)
    {
        if (m_age++ % 4 == 0) vy++;
        m_x += vx * 0.5;
        m_y += vy * 0.5;
        if (Map.Solid(X + Math.Sign(vx) * 22, Y - 26))
        {
            m_x -= vx * 0.5;
            vx = -vx;
        }
        if (vy < 0 && Map.Solid(X, Y - 44)) vy = -vy;
        if (vy <= 0 || !Map.Solid(X, Y)) return true;
        int floor = Map.FloorBelow(X, Y - vy);
        game.ShakeCocoons(X, floor - 8, 0.3f);
        game.Sparks.Add(new SparkBurst(X, floor - 8, game.Tick));
        game.Dust.Add(new LandingDust(X, floor, game.Tick, 0.55f));
        game.Play("crack" + m_age % 4, 0.36f, X, original: "rock");
        FallingRock.HurtNearby(game, X, floor, 80, 15);
        return false;
    }

    public void AddFigure(LevelLighting lighting)
    {
        var figure = lighting.AddFigure(X, Y, 26, false);
        Image.DrawFigure(figure, ActorLighting.Centre, ActorLighting.Feet - Image.Height, vx < 0);
    }
}
