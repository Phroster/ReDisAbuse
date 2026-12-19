using System.Buffers.Binary;
using System.Text;

namespace Disabuse;

/// <summary>
/// Read files from an ISO 9660 disc image. Raw .bin tracks wrap each 2048-byte block in a larger sector.
/// </summary>
internal static class DiscImage
{
    private const int Block = 2048;

    /// <summary>Returns a loader for each file, or null if this isn't a disc image.</summary>
    public static Dictionary<string, Func<byte[]>> Open(string path)
    {
        if (new FileInfo(path).Length < 17 * Block) return null;
        foreach (var (sector, offset) in new[] { (Block, 0), (2352, 16), (2352, 24) })
        {
            var volume = Read(path, sector, offset, 16, Block);
            if (volume.Length < Block || Encoding.ASCII.GetString(volume, 1, 5) != "CD001") continue;
            var files = new Dictionary<string, Func<byte[]>>(StringComparer.OrdinalIgnoreCase);
            AddFolder(volume.AsSpan(156), "", 0);
            return files;

            void AddFolder(ReadOnlySpan<byte> record, string prefix, int depth)
            {
                var (start, size) = Extent(record);
                var folder = Read(path, sector, offset, start, size);
                for (int i = 0; i < folder.Length;)
                {
                    int length = folder[i];
                    if (length == 0)
                    {
                        // Records never cross a block, so the rest of this one is padding.
                        i = (i / Block + 1) * Block;
                        continue;
                    }
                    var entry = folder.AsSpan(i, length);
                    i += length;
                    // The first two entries are the folder itself and its parent.
                    if (entry[32] == 1 && entry[33] < 2) continue;
                    string name = prefix + Encoding.ASCII.GetString(entry.Slice(33, entry[32])).Split(';')[0];
                    if ((entry[25] & 2) == 0)
                    {
                        var (first, bytes) = Extent(entry);
                        files[name] = () => Read(path, sector, offset, first, bytes);
                    }
                    else if (depth < 8) AddFolder(entry, name + "/", depth + 1);
                }
            }
        }
        return null;
    }

    private static (int Start, int Size) Extent(ReadOnlySpan<byte> record) =>
        (BinaryPrimitives.ReadInt32LittleEndian(record[2..]), BinaryPrimitives.ReadInt32LittleEndian(record[10..]));

    private static byte[] Read(string path, int sector, int offset, int start, int size)
    {
        using var file = File.OpenRead(path);
        if (start < 0 || size < 0 || size > file.Length) throw new InvalidDataException("Damaged disc image");
        var data = new byte[size];
        int done = 0;
        for (long block = start; done < size; block++)
        {
            file.Position = block * sector + offset;
            int count = Math.Min(Block, size - done);
            if (file.ReadAtLeast(data.AsSpan(done, count), count, false) < count) return data[..done];
            done += count;
        }
        return data;
    }
}
