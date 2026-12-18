using DTC.Core.Gaming;
using static Disabuse.Factory;

namespace Disabuse;

/// <summary>
/// A recessed outlet on a flat tread, lit through its slots. X and Y locate
/// the mouth of the grille in world pixels.
/// </summary>
internal sealed class SteamVent(int x, int y)
{
    public const int HalfWidth = 15;
    public int X { get; } = x;
    public int Y { get; } = y;
    public SteamFlow Flow { get; } = new(x, y);

    public static bool TryLocate(LevelMap map, MapLight lamp, out (int X, int Y) vent)
    {
        vent = default;
        if (lamp.Kind != 1 || !map.Solid(lamp.X, lamp.Y)) return false;
        // These two pads already have their own illuminated machinery.
        if (map.Objects.Any(o => (o.Kind is "TELE2" or "NEXT_LEVEL") &&
            Math.Abs(o.X - lamp.X) < 32 && Math.Abs(o.Y - lamp.Y) < 32)) return false;

        int left = lamp.X / LevelMap.TileWidth * LevelMap.TileWidth;
        int x = Math.Clamp(lamp.X, left + 18, left + LevelMap.TileWidth - 18);
        int floor = lamp.Y;
        while (floor > lamp.Y - LevelMap.TileHeight && map.Solid(x, floor - 1)) floor--;
        if (map.Solid(x, floor - 1) || !map.Solid(x, floor)) return false;
        // Keep the base of each arc clear even before the field switches on.
        if (map.Objects.Any(o => o.Kind == "FORCE_FIELD" && Math.Abs(o.X - x) < 32 &&
            map.FloorBelow(o.X, o.Y) == floor)) return false;
        vent = (x, floor + BootInset);
        return true;
    }

    public void Draw(PixelSurface frame, LevelLighting lighting, int cx, int cy)
    {
        int x = X - cx, y = Y - cy;
        if (x < -100 || x > Width + 100 || y < -8 || y > Height + 126) return;

        // Recessed steel surround, dark crossbars and a pale light underneath.
        frame.Rect(x - 14, y - 4, 28, 4, 0x101920);
        frame.Rect(x - HalfWidth, y, HalfWidth * 2, 4, 0x101920);
        frame.Rect(x - 13, y + 4, 26, 2, 0x546573);
        frame.Rect(x - 12, y - 2, 24, 2, 0x274359);
        frame.Rect(x - 13, y, 26, 2, 0x274359);
        for (int i = -10; i <= 10; i += 4)
        {
            frame.Rect(x + i - 1, y - 2, 2, 4, 0x8abecc);
            frame.Rect(x + i - 1, y - 2, 2, 2, 0xc5f4ff);
        }
        frame.Glow(x, y, 32, 13, 0x81d9ff, 41);

        Flow.Draw(frame, lighting, cx, cy);
    }
}
