using System.Buffers.Binary;

namespace Disabuse;

internal enum SongEventKind { Note = 9, Controller = 11, Program = 12, Bend = 14 }

internal readonly record struct SongEvent(int Tick, SongEventKind Kind, int Channel, int A, int B, int Duration);

/// <summary>An original song: MIDI events with Human Machine Interfaces' own track headers and loop points.</summary>
internal sealed class HmiSong
{
    public List<SongEvent> Events { get; }
    public int LoopStart { get; }
    public int LoopEnd { get; }

    public HmiSong(byte[] data)
    {
        if (!data.AsSpan().StartsWith("HMI-MIDISONG061595"u8)) throw new InvalidDataException("Unknown song format");
        var events = new List<SongEvent>();
        int count = Int(0xe4), table = Int(0xe8);
        for (int track = 0; track < count; track++)
        {
            int start = Int(table + 4 * track), pos = start + Int(start + 0x57), tick = 0, status = 0;
            while (true)
            {
                tick += Variable(ref pos);
                int value = data[pos];
                if (value == 0xfe)
                {
                    // Every track has branch points, but only the first one starts and ends the loop.
                    switch (data[pos + 1])
                    {
                        case 0x10: pos += data[pos + 4] + 9; break;
                        case 0x14: LoopStart = tick; pos += 4; break;
                        case 0x15: LoopEnd = tick; pos += 8; break;
                        default: throw new InvalidDataException("Unknown song event");
                    }
                    continue;
                }
                if (value == 0xff)
                {
                    if (data[pos + 1] == 0x2f) break;
                    pos += 2;
                    int skip = Variable(ref pos);
                    pos += skip;
                    continue;
                }
                if (value >= 0x80)
                {
                    status = value;
                    pos++;
                }
                int kind = status >> 4, a = data[pos++];
                int b = kind is 12 or 13 ? 0 : data[pos++];
                // A note carries its own length instead of a separate note off.
                int duration = kind == 9 ? Variable(ref pos) : 0;
                events.Add(new SongEvent(tick, (SongEventKind)kind, status & 15, a, b, duration));
            }
        }
        if (LoopEnd <= LoopStart) throw new InvalidDataException("Song has no loop");
        Events = events.OrderBy(e => e.Tick).ToList();

        int Int(int at) => BinaryPrimitives.ReadInt32LittleEndian(data.AsSpan(at));

        int Variable(ref int at)
        {
            int result = 0;
            while (true)
            {
                int next = data[at++];
                result = result << 7 | next & 127;
                if (next < 128) return result;
            }
        }
    }
}
