using DTC.Core.Gaming;
using Raylib_cs;

namespace Disabuse;

/// <summary>
/// The original effects and music, imported from the player's own disc. The game has no other sounds.
/// Files are named cue-0.wav, cue-1.wav and so on. Each use moves on to the next.
/// </summary>
internal static class OriginalSounds
{
    private static readonly char[] Digits = "0123456789".ToCharArray();
    // Keep these beside the saves. The game's own folder can be read-only, and an update replaces it.
    private static readonly string Folder = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Disabuse", "Original");
    private static Dictionary<string, Queue<string>> s_cues = Load();

    /// <summary>Imports go here first, so a failed one leaves the current sounds alone.</summary>
    public static string ImportFolder => Folder + ".new";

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

    public static bool Available => SoundImporter.CueNames.All(s_cues.ContainsKey);

    /// <summary>An earlier version of the game made the import, and this one needs more from the disc.</summary>
    public static bool Outdated => s_cues.Count > 0 && !Available;

    private static Dictionary<string, Queue<string>> Load() => !Directory.Exists(Folder) ? [] :
        Directory.GetFiles(Folder, "*-*.wav").Order(StringComparer.Ordinal)
            .GroupBy(path => Path.GetFileName(path).Split('-')[0])
            .ToDictionary(group => group.Key, group => new Queue<string>(group));

    /// <summary>Switch to the files in the import folder. Close any that are playing first.</summary>
    public static void Replace()
    {
        try
        {
            if (Directory.Exists(Folder)) Directory.Delete(Folder, true);
            Directory.Move(ImportFolder, Folder);
        }
        finally
        {
            s_cues = Load();
        }
    }

    /// <summary>Returns null for a sound the original never had. Numbered variants share one cue.</summary>
    public static string Find(string name)
    {
        if (!s_cues.TryGetValue(name.TrimEnd(Digits), out var files)) return null;
        string path = files.Dequeue();
        files.Enqueue(path);
        return path;
    }

    public static MusicTrack? Song(string name) =>
        Find(name) is { } path ? new MusicTrack(path, 0.7f) { LoopWholeTrack = true } : null;

    public static void AttachMaster() => Raylib.AttachAudioMixedProcessor(Master);
    public static void DetachMaster() => Raylib.DetachAudioMixedProcessor(Master);
}
