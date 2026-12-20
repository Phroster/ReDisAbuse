using System.Runtime.InteropServices.JavaScript;

namespace Disabuse;

internal sealed partial class Factory
{
    // Keep the desktop checkpoint format and timestamps in the browser's virtual filesystem.
    [JSImport("save", "host")]
    private static partial void SaveFile(string file, string data);

    [JSImport("load", "host")]
    private static partial string LoadFile(string file);

    partial void Persist(string file)
    {
        string path = "/saves/" + file;
        if (File.Exists(path)) SaveFile(file, Convert.ToBase64String(File.ReadAllBytes(path)));
    }

    internal static void RestoreBrowserFiles()
    {
        Directory.CreateDirectory("/saves");
        foreach (string file in new[] { "difficulty.txt", "level01.sav", "level02.sav", "level03.sav" })
        {
            var value = LoadFile(file).Split(':', 2);
            if (value.Length != 2 || !long.TryParse(value[0], out long time)) continue;
            try
            {
                string path = "/saves/" + file;
                File.WriteAllBytes(path, Convert.FromBase64String(value[1]));
                File.SetLastWriteTimeUtc(path, DateTimeOffset.FromUnixTimeMilliseconds(time).UtcDateTime);
            }
            catch (Exception e) when (e is FormatException or ArgumentOutOfRangeException or IOException)
            {
                // A damaged local entry shouldn't stop other levels loading.
            }
        }
    }
}
