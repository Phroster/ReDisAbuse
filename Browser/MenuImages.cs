using System.Runtime.InteropServices.JavaScript;
using DTC.Core.Gaming;
using static Disabuse.Factory;

namespace Disabuse;

internal static partial class MenuImages
{
    [JSImport("image", "host")]
    private static partial int Image(string name, int address, int width, int height);

    public static unsafe int Title(int[] pixels, float scale)
    {
        fixed (int* p = pixels) return Image("title", (int)p, Width, Height);
    }

    public static unsafe PixelSurface Coffee()
    {
        int size = Image("coffee", 0, 0, 0);
        var result = new PixelSurface(size, size);
        fixed (int* p = result.Pixels) Image("coffee", (int)p, size, size);
        return result;
    }
}
