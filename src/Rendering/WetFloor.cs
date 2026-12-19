using DTC.Core.Gaming;

namespace Disabuse;

internal static class WetFloor
{
    // Level 1. Centre in world pixels, row of flat metal treads, half-width.
    private static readonly (int Centre, int Row, int Radius)[] Locations =
    [
        (758, 5, 52), (202, 25, 61), (864, 25, 49), (1476, 25, 56),
        (2198, 28, 54), (3890, 38, 43), (2408, 43, 57), (1423, 56, 49),
        (1612, 74, 46), (1432, 83, 55), (1764, 97, 48), (2792, 97, 64),
        (3896, 97, 47), (3672, 110, 56), (4252, 110, 65)
    ];

    private static readonly WetPatch[] CampaignPatches = Place().ToArray();
    public static WetPatch[] Patches => FactoryArt.Map == FactoryArt.Campaign ? CampaignPatches : [];

    private static IEnumerable<WetPatch> Place()
    {
        // Reserve the full grille at its snapped position before creating any
        // water, so reflections, landing dust and wet footprints all agree.
        var map = FactoryArt.Campaign;
        foreach (var (centre, row, radius) in Locations)
        {
            int y = map.FloorBelow(centre, row * LevelMap.TileHeight) + Factory.BootInset;
            if (map.Lights.Any(l => Math.Abs(l.X - centre) < radius + LevelMap.TileWidth &&
                SteamVent.TryLocate(map, l, out var vent) && Math.Abs(vent.Y - y) < 12 &&
                Math.Abs(vent.X - centre) < radius + SteamVent.HalfWidth)) continue;
            yield return new WetPatch(map, centre, row, radius);
        }
    }

    public static void Draw(PixelSurface frame, Factory game, LevelLighting lighting)
    {
        foreach (var patch in Patches) patch.Draw(frame, game, lighting);
    }
}
