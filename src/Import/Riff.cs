using System.Buffers.Binary;
using System.Text;

namespace Disabuse;

/// <summary>Walk the chunks in a RIFF file, the container behind WAV and DLS files.</summary>
internal static class Riff
{
    /// <summary>A list gives its own type as the tag, and a range that covers its contents.</summary>
    public static IEnumerable<(string Tag, int Start, int End)> Chunks(byte[] data, int pos, int end)
    {
        while (pos + 8 <= end)
        {
            string tag = Encoding.ASCII.GetString(data, pos, 4);
            int size = BinaryPrimitives.ReadInt32LittleEndian(data.AsSpan(pos + 4));
            if (size < 0 || size > end - pos - 8) throw new InvalidDataException("Damaged RIFF file");
            yield return tag is "RIFF" or "LIST"
                ? (Encoding.ASCII.GetString(data, pos + 8, 4), pos + 12, pos + 8 + size)
                : (tag, pos + 8, pos + 8 + size);
            pos += 8 + size + (size & 1);
        }
    }

    public static void WriteWave(string path, int rate, int channels, short[] samples)
    {
        using var file = new BinaryWriter(File.Create(path));
        int size = samples.Length * 2;
        file.Write("RIFF"u8);
        file.Write(36 + size);
        file.Write("WAVEfmt "u8);
        file.Write(16);
        file.Write((short)1);
        file.Write((short)channels);
        file.Write(rate);
        file.Write(rate * channels * 2);
        file.Write((short)(channels * 2));
        file.Write((short)16);
        file.Write("data"u8);
        file.Write(size);
        var bytes = new byte[size];
        for (int i = 0; i < samples.Length; i++) BinaryPrimitives.WriteInt16LittleEndian(bytes.AsSpan(i * 2), samples[i]);
        file.Write(bytes);
    }
}
