using DTC.Core.Gaming;
using Raylib_cs;

namespace Disabuse;

/// <summary>Where the imported sounds live, and the DOS game's loudness for the whole mix.</summary>
internal static class SoundStore
{
    // Keep these beside the saves. The game's own folder can be read-only, and an update replaces it.
    public static readonly string Folder = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Disabuse", "Original");

    // The DOS mixer summed every effect at full volume. Match its drive, but round off
    // the peaks where it would have clipped.
    private const float Drive = 1.35f, Knee = 0.65f;
    private static readonly AudioCallback<float> Master = samples =>
    {
        foreach (ref float sample in samples)
        {
            float size = Math.Abs(sample) * Drive;
            if (size > Knee) size = Knee + (1 - Knee) * MathF.Tanh((size - Knee) / (1 - Knee));
            sample = MathF.CopySign(size, sample);
        }
    };

    public static void Imported() { }
    public static void AttachMaster() => Raylib.AttachAudioMixedProcessor(Master);
    public static void DetachMaster() => Raylib.DetachAudioMixedProcessor(Master);
}
