using System.Numerics;

namespace Disabuse;

/// <summary>Metal torn from a robot. Shares the corpse fragments' bounce and spin.</summary>
internal sealed class ArmourShard
{
    private readonly DeathPart m_piece;
    private int m_age = 1;
    private const int Lifetime = 240;

    public ArmourShard(Sprite image, int u, int v, int facing, int x, int y, Vector2 velocity, bool plate)
    {
        int width = plate ? 18 : 8, height = plate ? 12 : 6;
        int variant = Math.Abs((x + y) % 3);
        int edge = variant switch { 0 => 0xffcf87, 1 => 0xc6d8ed, _ => 0xc59266 };
        bool Inside(int dx, int dy)
        {
            if (!plate) return dy >= -3 && Math.Abs(dx - dy / 2) <= 4;
            return OnPlate(dx, dy) && (variant != 1 || dx + dy < 5) && (variant != 2 || dx - dy > -6);
        }
        var pixels = new int[width * height];
        for (int row = 0; row < height; row += 2)
        for (int col = 0; col < width; col += 2)
        {
            int dx = col - width / 2, dy = row - height / 2;
            if (!Inside(dx, dy)) continue;
            int px = Math.Clamp(u + dx, 0, image.Width - 1);
            int py = Math.Clamp(v + dy, 0, image.Height - 1);
            int colour = image.Pixel(px, py);
            // A freshly torn edge catches the light even on the dark side of the suit.
            if (!Inside(dx, dy - 2)) colour = edge;
            else if (colour == 0) colour = 0x353e4a;
            int i = row * width + (facing > 0 ? col : width - col - 2);
            pixels[i] = pixels[i + 1] = pixels[i + width] = pixels[i + width + 1] =
                colour | unchecked((int)0xff000000);
        }
        m_piece = new DeathPart(Sprite.QuarterTurns(width, height, pixels),
            new Vector2(x, y + height / 2), velocity, velocity.X < 0 ? -3 : 3);
    }

    internal static bool OnPlate(int dx, int dy) =>
        dy is >= -6 and <= 4 && Math.Abs(dx + dy / 2) + Math.Abs(dy) <= 10;

    public bool Update(Factory game)
    {
        if (++m_age >= Lifetime) return false;
        if (m_piece.Move(game.Devices, m_age) > 5)
            game.Sparks.Add(new SparkBurst(m_piece.X, m_piece.Y - 2, game.Tick, -Vector2.UnitY, small: true));
        return true;
    }

    public void AddFigure(LevelLighting lighting, int left, int top)
    {
        if (m_piece.X - left < -32 || m_piece.X - left > Factory.Width + 32 ||
            m_piece.Y - top is < -32 or > Factory.Height + 32) return;
        m_piece.AddFigure(lighting, DeathKind.Normal, m_age, Math.Min(255, (Lifetime - m_age) * 6));
    }
}
