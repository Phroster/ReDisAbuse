using System.Numerics;
using System.Runtime.InteropServices.JavaScript;

[assembly: System.Runtime.Versioning.SupportedOSPlatform("browser")]

namespace Disabuse;

internal static partial class BrowserGame
{
    private static readonly int[] Frame = GC.AllocateArray<int>(Factory.Width * Factory.Height, pinned: true);
    private static Factory s_game;

    public static void Main() { }

    [JSImport("chooseDisc", "host")]
    private static partial void ChooseDisc();

    /// <summary>Returns whether the original sounds are here.</summary>
    [JSExport]
    public static bool Start()
    {
        Factory.RestoreBrowserFiles();
        SoundStore.Restore();
        s_game = new Factory(true, autoPlay: true, savePath: "/saves/level01.sav");
        s_game.DiscRequested += ChooseDisc;
        if (OriginalSounds.Available) s_game.ShowTitle();
        else s_game.Lock();
        return OriginalSounds.Available;
    }

    /// <summary>Import from the player's disc image, and Windows' instruments if they gave those too.</summary>
    [JSExport]
    public static void Insert(byte[] disc, byte[] instruments)
    {
        File.WriteAllBytes("/abuse.iso", disc);
        if (instruments.Length > 0) File.WriteAllBytes(InstrumentBank.BrowserPath, instruments);
        s_game.ImportDisc("/abuse.iso");
    }

    [JSExport]
    public static unsafe int Tick(double elapsed)
    {
        s_game.Update(elapsed);
        s_game.CopyFrame(Frame);
        fixed (int* p = Frame) return (int)p;
    }

    [JSExport]
    public static void Input(string name, bool pressed, bool pad)
    {
        if (!Enum.TryParse<Key>(name, out var key)) return;
        if (pad) s_game.SetGamepadKey(key, pressed);
        else s_game.SetKey(key, pressed);
    }

    [JSExport]
    public static void Aim(double x, double y) => s_game.SetGamepadAim(new Vector2((float)x, (float)y));
    [JSExport]
    public static void Pointer(int x, int y, int buttons, bool pressed) =>
        s_game.Pointer(x, y, (buttons & 1) != 0, (buttons & 2) != 0, pressed);
    [JSExport]
    public static void Wheel(double delta) => s_game.ScrollWeapons(delta);
    [JSExport]
    public static void Clear() => s_game.ClearInput();
}
