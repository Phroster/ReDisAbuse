using System.Numerics;

namespace Disabuse;

internal struct PickupPixel(Vector2 position, Vector2 origin, int colour, Random random)
{
    public readonly Vector2 Offset = position - origin;
    public readonly int Colour = colour;
    public Vector2 Position = position;
    public Vector2 Previous = position;
    public Vector2 Drift = random.Next(22) == 0
        ? new Vector2(random.NextSingle() * 4 - 2, -random.NextSingle() * 2 - 1)
        : Vector2.Zero;
    public readonly int Delay = random.Next(9);
    public readonly int Duration = random.Next(12, 21);
    public readonly float Spread = random.NextSingle() * 0.88f;
}
