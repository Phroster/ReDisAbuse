using System.Buffers.Binary;
using System.Text;

namespace Disabuse;

/// <summary>
/// Read the LHA archives on the disc. Each .DAT file is a DOS program with its archive on the end.
/// </summary>
internal static class LhaArchive
{
    /// <summary>Returns a loader for each file. The result is empty if there's no archive.</summary>
    public static Dictionary<string, Func<byte[]>> Open(byte[] data)
    {
        var files = new Dictionary<string, Func<byte[]>>(StringComparer.OrdinalIgnoreCase);
        int pos = 0;
        while (pos < data.Length && !IsHeader(data, pos)) pos++;
        while (IsHeader(data, pos))
        {
            var header = data.AsSpan(pos, data[pos] + 2);
            int start = pos + header.Length;
            int packed = BinaryPrimitives.ReadInt32LittleEndian(header[7..]);
            int size = BinaryPrimitives.ReadInt32LittleEndian(header[11..]);
            int length = header[21];
            ushort checksum = BinaryPrimitives.ReadUInt16LittleEndian(header[(22 + length)..]);
            bool stored = header[5] == '0';
            string name = Encoding.ASCII.GetString(header.Slice(22, length)).Replace('\\', '/');
            if (packed < 0 || size < 0 || packed > data.Length - start) throw new InvalidDataException("Damaged archive");
            files[name] = () =>
            {
                var file = stored ? data[start..(start + size)] : new Decoder(data, start, start + packed).Unpack(size);
                return Crc(file) == checksum ? file : throw new InvalidDataException($"{name} is damaged");
            };
            pos = start + packed;
        }
        return files;
    }

    // The disc only uses level 0 headers, with files either stored (lh0) or packed (lh5).
    private static bool IsHeader(byte[] data, int pos)
    {
        if (pos + 24 > data.Length || data[pos] < 22 || pos + data[pos] + 2 > data.Length) return false;
        if (data[pos + 2] != '-' || data[pos + 3] != 'l' || data[pos + 4] != 'h' || data[pos + 5] is not ((byte)'0' or (byte)'5') ||
            data[pos + 6] != '-' || data[pos + 20] != 0 || data[pos + 21] + 22 > data[pos]) return false;
        byte sum = 0;
        foreach (byte value in data.AsSpan(pos + 2, data[pos])) sum += value;
        return sum == data[pos + 1];
    }

    private static ushort Crc(byte[] data)
    {
        int crc = 0;
        foreach (byte value in data)
        {
            crc ^= value;
            for (int i = 0; i < 8; i++) crc = crc >> 1 ^ (crc & 1) * 0xa001;
        }
        return (ushort)crc;
    }

    /// <summary>Huffman codes over an 8 KB sliding window.</summary>
    private sealed class Decoder(byte[] data, int pos, int end)
    {
        private int m_bit;

        public byte[] Unpack(int size)
        {
            var output = new byte[size];
            Codes symbols = null, offsets = null;
            int left = 0;
            for (int at = 0; at < size;)
            {
                if (left == 0)
                {
                    left = Bits(16);
                    symbols = ReadSymbols(ReadLengths(5, 3));
                    offsets = ReadLengths(4, -1);
                }
                left--;
                int symbol = symbols.Next(this);
                if (symbol < 256)
                {
                    output[at++] = (byte)symbol;
                    continue;
                }
                int offset = offsets.Next(this);
                if (offset > 1) offset = (1 << offset - 1) + Bits(offset - 1);
                int from = at - offset - 1;
                if (from < 0) throw new InvalidDataException("Damaged archive");
                for (int i = symbol - 253; i > 0 && at < size; i--) output[at++] = output[from++];
            }
            return output;
        }

        private int Bit()
        {
            if (pos >= end) throw new InvalidDataException("Damaged archive");
            int bit = data[pos] >> 7 - m_bit & 1;
            if (++m_bit == 8)
            {
                m_bit = 0;
                pos++;
            }
            return bit;
        }

        private int Bits(int count)
        {
            int value = 0;
            while (count-- > 0) value = value << 1 | Bit();
            return value;
        }

        private Codes ReadLengths(int width, int gap)
        {
            int count = Bits(width);
            if (count == 0) return new Codes(Bits(width));
            var lengths = new List<int>();
            while (lengths.Count < count)
            {
                int length = Bits(3);
                if (length == 7)
                    while (Bit() == 1) length++;
                lengths.Add(length);
                // Symbols 3 to 5 are often unused, so the format packs that gap into two bits.
                if (lengths.Count == gap) lengths.AddRange(new int[Bits(2)]);
            }
            return new Codes(lengths);
        }

        private Codes ReadSymbols(Codes codes)
        {
            int count = Bits(9);
            if (count == 0) return new Codes(Bits(9));
            var lengths = new List<int>();
            while (lengths.Count < count)
            {
                int code = codes.Next(this);
                if (code > 2) lengths.Add(code - 2);
                else lengths.AddRange(new int[code switch { 0 => 1, 1 => 3 + Bits(4), _ => 20 + Bits(9) }]);
            }
            return new Codes(lengths);
        }

        /// <summary>Canonical codes: shorter ones first, then in symbol order.</summary>
        private sealed class Codes
        {
            private readonly int[] m_counts = new int[17];
            private readonly int[] m_symbols;
            private readonly int m_only = -1;

            public Codes(int only) => m_only = only;

            public Codes(List<int> lengths)
            {
                foreach (int length in lengths.Where(l => l > 0)) m_counts[length]++;
                m_symbols = Enumerable.Range(0, lengths.Count).Where(i => lengths[i] > 0).OrderBy(i => lengths[i]).ToArray();
            }

            public int Next(Decoder input)
            {
                if (m_only >= 0) return m_only;
                int code = 0, first = 0, index = 0;
                for (int length = 1; length <= 16; length++)
                {
                    code |= input.Bit();
                    int count = m_counts[length];
                    if (code - first < count) return m_symbols[index + code - first];
                    index += count;
                    first = first + count << 1;
                    code <<= 1;
                }
                throw new InvalidDataException("Damaged archive");
            }
        }
    }
}
