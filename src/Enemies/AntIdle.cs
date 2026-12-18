namespace Disabuse;

/// <summary>
/// The original stopped pose is the first walking frame. Cache the small
/// variations so lighting, shadows and hit tests all use the same silhouette.
/// </summary>
internal static class AntIdle
{
    private const int Margin = 6;
    private static readonly int[] Breath = [0, 1, 2, 3, 3, 2, 1, 0];
    private static readonly int[] Twitch = [1, 2, 3, 2, 1, 0, -1, -2, -1];
    private static readonly Sprite[,] Frames = BuildFrames();

    public static Sprite Pose(int tick, int id)
    {
        int phase = (tick + id * 37) / (8 + id % 4) % Breath.Length;
        int flick = (tick + id * 71) % (128 + id * 13 % 89) / 3;
        int tail = flick < Twitch.Length ? Twitch[flick] : 0;
        return Frames[Breath[phase], tail + 2];
    }

    private static Sprite[,] BuildFrames()
    {
        var source = FactoryArt.Get("awlk1");
        var frames = new Sprite[4, 6];
        for (int phase = 0; phase < 4; phase++)
        for (int tail = -2; tail <= 3; tail++)
            frames[phase, tail + 2] = Bend(source, phase, tail * 2);
        return frames;
    }

    private static Sprite Bend(Sprite source, int phase, int tail)
    {
        int width = source.Width + Margin;
        var pixels = new int[width * source.Height];
        for (int y = 0; y < source.Height; y++)
        for (int x = -Margin; x < source.Width; x++)
        {
            // On the doubled artwork the chest ends at row 32. Taper the
            // movement through the hips, leaving the planted claws untouched.
            float weight = Math.Clamp((42 - y) / 10f, 0, 1);
            float dip = phase == 3 ? Math.Clamp((x - 48) / 12f, 0, 1) : 0;
            int row = y - (int)MathF.Round(weight * (Math.Min(phase, 2) + dip));
            if (row < 0) continue;

            // The upright tail is clear of the body above row 24.
            int col = x;
            if (x < 24 && row < 24)
                col -= (int)MathF.Round(tail * (24 - row) / 24f);
            if (col >= 0) pixels[y * width + x + Margin] = source.Pixel(col, row);
        }
        var alternate = source.Alternate == null ? null : Bend(source.Alternate, phase, tail);
        return new Sprite(width, source.Height, pixels, source.Anchor + Margin, alternate);
    }
}
