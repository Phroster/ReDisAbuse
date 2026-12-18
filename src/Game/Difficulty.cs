namespace Disabuse;

internal enum Difficulty : byte { Easy, Normal, Hard }

internal static class DifficultySettings
{
    // Keep the next new game independent of the difficulty in an older checkpoint.
    private static string PathFor(string savePath) =>
        Path.Combine(Path.GetDirectoryName(Path.GetFullPath(savePath)), "difficulty.txt");

    public static Difficulty Read(string savePath)
    {
        if (savePath == null) return Difficulty.Normal;
        try
        {
            string path = PathFor(savePath);
            if (File.Exists(path) && Enum.TryParse<Difficulty>(File.ReadAllText(path), out var value) &&
                Enum.IsDefined(value)) return value;
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        return Difficulty.Normal;
    }

    public static void Write(string savePath, Difficulty value)
    {
        if (savePath == null) return;
        try
        {
            string path = PathFor(savePath);
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            File.WriteAllText(path, value.ToString());
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException)
        {
            // A read-only profile can still play with the selected setting.
        }
    }
}
