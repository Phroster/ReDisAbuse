using DTC.Core.Gaming;

namespace Disabuse;

/// <summary>
/// The original effects and music, imported from the player's own disc. The game has no other sounds.
/// Files are named cue-0.wav, cue-1.wav and so on. Each use moves on to the next.
/// </summary>
internal static class OriginalSounds
{
    private static readonly char[] Digits = "0123456789".ToCharArray();
    private static Dictionary<string, Queue<string>> s_cues = Load();

    /// <summary>Imports go here first, so a failed one leaves the current sounds alone.</summary>
    public static string ImportFolder => SoundStore.Folder + ".new";

    public static bool Available => SoundImporter.CueNames.All(s_cues.ContainsKey);

    /// <summary>An earlier version of the game made the import, and this one needs more from the disc.</summary>
    public static bool Outdated => s_cues.Count > 0 && !Available;

    private static Dictionary<string, Queue<string>> Load() => !Directory.Exists(SoundStore.Folder) ? [] :
        Directory.GetFiles(SoundStore.Folder, "*-*.wav").Order(StringComparer.Ordinal)
            .GroupBy(path => Path.GetFileName(path).Split('-')[0])
            .ToDictionary(group => group.Key, group => new Queue<string>(group));

    /// <summary>Switch to the files in the import folder. Close any that are playing first.</summary>
    public static void Replace()
    {
        try
        {
            if (Directory.Exists(SoundStore.Folder)) Directory.Delete(SoundStore.Folder, true);
            Directory.Move(ImportFolder, SoundStore.Folder);
            SoundStore.Imported();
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
}
