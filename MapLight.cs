namespace Disabuse;

/// <summary>
/// Level 1 uses omnidirectional, half-plane and quadrant lights. Positions and
/// radii use world pixels. A shift of one halves the reach on that axis.
/// </summary>
internal sealed record MapLight(int X, int Y, int XShift, int YShift, int Inner, int Radius, int Kind,
    int SensorId = 0, int Steps = 0, int RadiusStep = 0)
{
    public int RadiusX => Radius >> XShift;
    public int RadiusY => Radius >> YShift;

    public float Intensity(int dx, int dy)
    {
        // Allow a narrow penumbra on the back of a directional lamp.
        int outsideX = Kind is 3 or 5 or 8 ? -dx : Kind is 4 or 6 or 7 ? dx : 0;
        int outsideY = Kind is 2 or 7 or 8 ? -dy : Kind is 1 or 5 or 6 ? dy : 0;
        float edge = Math.Clamp(1 - Math.Max(outsideX, outsideY) / 32f, 0, 1);
        // The original falloff approximates distance as the longer axis plus
        // half the shorter one, after applying the horizontal and vertical shifts.
        int x = Math.Abs(dx) << XShift;
        int y = Math.Abs(dy) << YShift;
        int distance = Math.Max(x, y) + Math.Min(x, y) / 2;
        return edge * Math.Max(0, Radius - distance) / (Radius - Inner);
    }
}
