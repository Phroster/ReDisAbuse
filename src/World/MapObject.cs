namespace Disabuse;

internal sealed record MapObject(int Id, string Kind, int X, int Y, int State, int[] Links,
    int Health = 0, int RangeX = 0, int RangeY = 0, int Direction = 1, int SpawnCount = 0,
    int Delay = 0, int Variant = 0, int Frame = 0, int OffX = 0, int OffY = 0,
    int StartAngle = 0, int EndAngle = 0, int AngleStep = 0, int JumpX = 0, int JumpY = 0)
{
    public bool Senses(double x, double y) =>
        Kind == "SENSOR" && Math.Abs(x - X) < RangeX && Math.Abs(y - Y) < RangeY;
}
