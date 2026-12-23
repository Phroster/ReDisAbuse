using System.IO.Compression;
using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// Artwork and map data for the campaign levels. The build needs only the packed resource.
/// </summary>
internal static class FactoryArt
{
    public static LevelMap Campaign { get; private set; }
    public static LevelMap LevelTwo { get; private set; }
    public static LevelMap LevelThree { get; private set; }
    // Legacy drawing and physics helpers share Map. Bind it only for the duration
    // of a synchronous session callback, including transitions during that callback.
    [ThreadStatic] private static (Factory Game, LevelMap Loading) s_scope;
    public static LevelMap Map => s_scope.Loading ?? s_scope.Game?.Level ?? Campaign;

    internal readonly ref struct MapScope
    {
        private readonly (Factory Game, LevelMap Loading) m_previous;

        public MapScope(Factory game)
        {
            m_previous = s_scope;
            s_scope = (game, null);
        }

        // Reading a save from the title screen may target a different map.
        public MapScope(LevelMap map)
        {
            m_previous = s_scope;
            s_scope = (null, map);
        }

        public void Dispose() => s_scope = m_previous;
    }

    private static readonly Dictionary<string, Sprite> Sprites;
    static FactoryArt() => Sprites = Load();
    public static Sprite Get(string name) => Sprites[name];

    public static Sprite[] Sequence(string prefix, int first, int count) =>
        Enumerable.Range(first, count).Select(i => Get(prefix + i)).ToArray();

    private static Dictionary<string, Sprite> Load()
    {
        using var stream = typeof(FactoryArt).Assembly.GetManifestResourceStream("Disabuse.Factory.art.gz");
        using var gzip = new GZipStream(stream, CompressionMode.Decompress);
        // Sprite decoding reads one palette index at a time.
        using var data = new BufferedStream(gzip, 32768);
        using var reader = new BinaryReader(data);

        // The DOS palette is quite dark under the CRT filter. Lift the mid-tones
        // of the foreground without washing out the black edges of the figures.
        var original = new int[256];
        var lit = new int[256];
        int Lift(int value) => (int)Math.Round(255 * Math.Pow(value / 255.0, 0.75));
        reader.ReadBytes(3);
        for (int i = 1; i < original.Length; i++)
        {
            int r = reader.ReadByte(), g = reader.ReadByte(), b = reader.ReadByte();
            const int opaque = unchecked((int)0xff000000);
            original[i] = opaque | r << 16 | g << 8 | b;
            lit[i] = opaque | Lift(r) << 16 | Lift(g) << 8 | Lift(b);
        }

        int[] ReadTint()
        {
            var tint = new int[256];
            reader.ReadBytes(3);
            for (int i = 1; i < tint.Length; i++)
                tint[i] = unchecked((int)0xff000000) | Lift(reader.ReadByte()) << 16 |
                          Lift(reader.ReadByte()) << 8 | Lift(reader.ReadByte());
            return tint;
        }
        var blue = ReadTint();
        var orange = ReadTint();

        // Use the same curve on both sides of a diagonal join. The dark backing
        // and the bevel of a ramp often share colours within a single tile.
        var steel = new int[256];
        for (int i = 1; i < steel.Length; i++)
        {
            int rgb = original[i];
            int brightness = ((rgb >> 16 & 255) + 2 * (rgb >> 8 & 255) + (rgb & 255)) / 4;
            int highlight = Math.Clamp((brightness - 28) * 6, 0, 255);
            int shadow = PixelSurface.Blend(rgb, 0x081322, 98);
            steel[i] = PixelSurface.Blend(shadow, lit[i], highlight);
        }

        Dictionary<string, Sprite> images = [];
        while (reader.ReadString() is { Length: > 0 } name)
        {
            int[] palette = name switch
            {
                _ when name.StartsWith("city", StringComparison.Ordinal) => original,
                _ when name.StartsWith("steel", StringComparison.Ordinal) => steel,
                _ => lit
            };
            if (name.StartsWith("ant/", StringComparison.Ordinal))
                images.Add(name[4..], new Sprite(reader, palette, blue));
            else if (name.StartsWith("turret/", StringComparison.Ordinal))
                images.Add(name, new Sprite(reader, palette, orange));
            else
                images.Add(name, new Sprite(reader, palette));
        }
        var levels = System.Text.Json.JsonSerializer.Deserialize(data, LevelJson.Default.LevelMapArray);
        (Campaign, LevelTwo, LevelThree) = (levels[0], levels[1], levels[2]);
        for (int i = 0; i < levels.Length; i++)
        {
            levels[i].Number = i + 1;
            levels[i].BuildCollision();
        }
        return images;
    }
}
