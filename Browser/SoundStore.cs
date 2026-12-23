using System.Runtime.InteropServices.JavaScript;

namespace Disabuse;

/// <summary>
/// The page keeps the imported sounds in the browser's own database. The virtual filesystem only
/// lists their names, so the game finds each cue as it does on the desktop.
/// </summary>
internal static partial class SoundStore
{
    public const string Folder = "/original";

    [JSImport("storedSounds", "host")]
    private static partial string Stored();
    [JSImport("keepSound", "host")]
    private static partial void Keep(string file, byte[] data);
    [JSImport("keepSounds", "host")]
    private static partial void Commit();

    /// <summary>List the sounds from an earlier visit. Call this before anything looks for a cue.</summary>
    public static void Restore()
    {
        string names = Stored();
        if (names == "") return;
        Directory.CreateDirectory(Folder);
        foreach (string name in names.Split('\n')) File.WriteAllBytes(Path.Combine(Folder, name), []);
    }

    public static void Imported()
    {
        foreach (string path in Directory.GetFiles(Folder))
        {
            Keep(Path.GetFileName(path), File.ReadAllBytes(path));
            File.WriteAllBytes(path, []);
        }
        Commit();
    }

    // The page's own mixer shapes the sound.
    public static void AttachMaster() { }
    public static void DetachMaster() { }
}
