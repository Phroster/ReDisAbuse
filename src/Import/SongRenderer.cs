using System.Numerics;

namespace Disabuse;

/// <summary>
/// Turn an original song into a WAV file. The game sent its music to a General MIDI device
/// such as a Roland Sound Canvas, so play the notes through the Roland set that Windows includes.
/// </summary>
internal sealed class SongRenderer
{
    private const int Rate = 32000; // The Sound Canvas also runs at 32 kHz.
    private const int TicksPerSecond = 120;
    private const double Tick = (double)Rate / TicksPerSecond;
    private const int Tail = 4 * Rate;
    private const int CutFade = Rate / 100;
    private const int Block = 16;

    private readonly InstrumentBank m_bank;
    private readonly Channel[] m_channels = Enumerable.Range(0, 16).Select(_ => new Channel()).ToArray();
    private readonly int m_length;
    // Left and right, without the reverb and for the reverb to use.
    private readonly float[][] m_dry, m_wet;

    public static void Render(byte[] song, InstrumentBank bank, string path)
    {
        Riff.WriteWave(path, Rate, 2, new SongRenderer(new HmiSong(song), bank).Mix());
    }

    private SongRenderer(HmiSong song, InstrumentBank bank)
    {
        m_bank = bank;
        var events = Unroll(song, out int ticks);
        m_length = (int)Math.Round(ticks * Tick);
        m_dry = [new float[m_length + Tail], new float[m_length + Tail]];
        m_wet = [new float[m_length + Tail], new float[m_length + Tail]];
        foreach (var note in ReadNotes(events)) Play(note);
    }

    /// <summary>
    /// The game loops the whole file. Give a song with a lead-in a few passes first. Otherwise leave
    /// out the silence before the loop.
    /// </summary>
    private static List<SongEvent> Unroll(HmiSong song, out int ticks)
    {
        int length = song.LoopEnd - song.LoopStart;
        bool leadIn = song.Events.Any(e => e.Kind == SongEventKind.Note && e.Tick < song.LoopStart);
        int begin = leadIn ? 0 : song.LoopStart;
        int passes = leadIn ? Math.Max(1, (150 * TicksPerSecond - song.LoopStart + length - 1) / length) : 1;
        var events = song.Events.Where(e => e.Tick < song.LoopEnd)
            .Select(e => e with { Tick = Math.Max(0, e.Tick - begin) }).ToList();
        var loop = song.Events.Where(e => e.Tick >= song.LoopStart && e.Tick < song.LoopEnd).ToList();
        for (int i = 1; i < passes; i++)
            events.AddRange(loop.Select(e => e with { Tick = e.Tick - begin + i * length }));
        ticks = song.LoopEnd - begin + (passes - 1) * length;
        return events;
    }

    private sealed class Note
    {
        public int Tick, Key, Velocity, Duration;
        public Channel Channel;
        public InstrumentBank.Region Region;
        public int? Cut;
    }

    private List<Note> ReadNotes(List<SongEvent> events)
    {
        var notes = new List<Note>();
        var playing = new Dictionary<(int Channel, bool Group, int Id), Note>();
        foreach (var e in events)
        {
            var channel = m_channels[e.Channel];
            switch (e.Kind)
            {
                case SongEventKind.Program: channel.Program = e.A; break;
                case SongEventKind.Bend:
                    channel.Bend.Set(e.Tick, ((e.B << 7 | e.A) - 8192) / 8192.0 * channel.BendRange);
                    break;
                case SongEventKind.Controller: channel.Control(e.Tick, e.A, e.B); break;
                case SongEventKind.Note when e.B > 0 &&
                    m_bank.Find(e.Channel, channel.Bank, channel.Program, e.A, e.B) is { } region:
                    var note = new Note
                    {
                        Tick = e.Tick, Channel = channel, Key = e.A, Velocity = e.B,
                        Duration = Math.Max(1, e.Duration), Region = region
                    };
                    notes.Add(note);
                    // A repeated key or a closing hi-hat cuts off the voice it replaces.
                    if ((region.Options & 1) == 0) CutOff((e.Channel, false, e.A));
                    if (region.Group > 0) CutOff((e.Channel, true, region.Group));
                    playing[(e.Channel, false, e.A)] = note;
                    if (region.Group > 0) playing[(e.Channel, true, region.Group)] = note;
                    break;
            }

            void CutOff((int, bool, int) voice)
            {
                if (playing.TryGetValue(voice, out var old) && old.Tick < e.Tick) old.Cut ??= e.Tick;
            }
        }
        return notes;
    }

    private void Play(Note note)
    {
        var (region, channel, art) = (note.Region, note.Channel, note.Region.Articulation);
        var wave = m_bank.GetWave(region.Wave);
        var sample = region.Sample ?? wave.Sample ?? new InstrumentBank.Sample(60, 0, 0, 0, 0);
        var pcm = wave.Samples;
        int loopEnd = sample.LoopStart + sample.LoopLength;
        if (loopEnd > pcm.Length) return;

        int start = (int)Math.Round(note.Tick * Tick);
        int held = note.Duration;
        while (held < 20 * TicksPerSecond && channel.Sustain.At(note.Tick + held) >= 64) held++;
        var volume = new Envelope(
            art.Seconds(0x206, 2, note.Velocity / 127.0), art.Seconds(0x207, 3, note.Key / 127.0),
            art.Value(0x20a, 1000) / 1000, art.Seconds(0x209), Math.Round(held * Tick) / Rate);
        var pitch = new Envelope(art.Seconds(0x30a), art.Seconds(0x30b), art.Value(0x30e) / 1000, art.Seconds(0x30d), volume.Held);
        int length = (int)((volume.Held + volume.Release * 0.75) * Rate);
        if (note.Cut is { } cut) length = Math.Min(length, (int)Math.Round((cut - note.Tick) * Tick) + CutFade);
        length = Math.Min(length, m_length + Tail - start);

        double sweep = art.Value(3, source: 5);
        double vibrato = art.Value(3, source: 1), wheel = art.Value(3, source: 1, control: 0x81);
        double vibratoSpeed = 440 * Math.Pow(2, (art.Value(0x104, -851.3) - 6900) / 1200);
        double vibratoDelay = art.Seconds(0x105);
        double gain = Math.Pow(note.Velocity / 127.0, 2) * Math.Pow(10, sample.Gain / 20);
        float send = (float)(channel.Reverb.At(note.Tick) / 127);

        double phase = 0;
        var (left, right) = Levels(0);
        for (int at = 0; at < length; at += Block)
        {
            double step = (double)wave.Rate / Rate * Math.Pow(2, Cents((double)at / Rate) / 1200);
            var (nextLeft, nextRight) = Levels(at + Block);
            float leftStep = (nextLeft - left) / Block, rightStep = (nextRight - right) / Block;
            for (int i = at; i < Math.Min(at + Block, length); i++)
            {
                if (sample.LoopLength > 0)
                    while (phase >= loopEnd) phase -= sample.LoopLength;
                else if (phase >= pcm.Length) return;
                float value = Interpolate(phase);
                if (note.Cut != null) value *= Math.Min(1, (length - i) / (float)CutFade);
                float l = value * left, r = value * right;
                m_dry[0][start + i] += l;
                m_dry[1][start + i] += r;
                m_wet[0][start + i] += l * send;
                m_wet[1][start + i] += r * send;
                left += leftStep;
                right += rightStep;
                phase += step;
            }
            (left, right) = (nextLeft, nextRight);
        }

        double Cents(double t)
        {
            double tick = note.Tick + t * TicksPerSecond;
            double cents = (note.Key - sample.Key) * 100 + sample.Cents + 100 * channel.Bend.At(tick) + sweep * pitch.Linear(t);
            double depth = vibrato + wheel * channel.Modulation.At(tick) / 127;
            if (depth != 0 && t > vibratoDelay) cents += depth * Math.Sin(2 * Math.PI * vibratoSpeed * (t - vibratoDelay));
            return cents;
        }

        (float, float) Levels(int at)
        {
            double t = (double)at / Rate, tick = note.Tick + t * TicksPerSecond;
            double level = gain * volume.Amplitude(t) *
                Math.Pow(channel.Volume.At(tick) / 127 * channel.Expression.At(tick) / 127, 2);
            double pan = Math.Clamp(channel.Pan.At(tick) / 127 + art.Value(4) / 1000, 0, 1) * Math.PI / 2;
            return ((float)(level * Math.Cos(pan)), (float)(level * Math.Sin(pan)));
        }

        float Interpolate(double position)
        {
            int i = (int)position;
            float f = (float)(position - i);
            float p0 = pcm[Math.Max(0, i - 1)], p1 = pcm[i], p2 = After(i + 1), p3 = After(i + 2);
            return p1 + 0.5f * f * (p2 - p0 + f * (2 * p0 - 5 * p1 + 4 * p2 - p3 + f * (3 * (p1 - p2) + p3 - p0)));
        }

        float After(int i)
        {
            if (sample.LoopLength > 0) return pcm[i < loopEnd ? i : sample.LoopStart + (i - loopEnd) % sample.LoopLength];
            return i < pcm.Length ? pcm[i] : 0;
        }
    }

    private short[] Mix()
    {
        Parallel.For(0, 2, side =>
        {
            var mix = m_dry[side];
            AddReverb(m_wet[side], mix, side);
            // Let the last notes and their reverb ring into the start of the next pass.
            for (int i = 0; i < Math.Min(Tail, m_length); i++) mix[i] += mix[m_length + i];
        });
        return Master(m_dry);
    }

    /// <summary>Match the songs' loudness. Round off the odd peak instead of turning a whole song down.</summary>
    private short[] Master(float[][] mix)
    {
        double power = 0;
        foreach (var side in mix)
            for (int i = 0; i < m_length; i++) power += side[i] * side[i];
        float gain = power > 0 ? (float)(0.12 / Math.Sqrt(power / (2.0 * m_length))) : 0;
        var samples = new short[2 * m_length];
        for (int i = 0; i < samples.Length; i++)
        {
            float value = mix[i & 1][i / 2] * gain, size = Math.Abs(value);
            if (size > 0.7f) value = MathF.CopySign(0.7f + 0.28f * MathF.Tanh((size - 0.7f) / 0.28f), value);
            samples[i] = (short)(value * 32767);
        }
        return samples;
    }

    /// <summary>A soft hall from decaying noise, standing in for the Sound Canvas's own.</summary>
    private static void AddReverb(float[] send, float[] output, int seed)
    {
        const int size = 1 << 17, delay = Rate / 50, length = Rate * 9 / 5;
        var random = new Random(1996 + seed);
        var hall = new Complex[size];
        for (int i = 0; i < length; i++) hall[i] = 2 * random.NextDouble() - 1;
        Transform(hall);
        for (int i = 0; i < size; i++)
        {
            double hertz = (double)Math.Min(i, size - i) * Rate / size;
            hall[i] *= hertz < 150 ? 0 : 1 / Math.Sqrt(1 + Math.Pow(hertz / 3500, 2));
        }
        Transform(hall, inverse: true);
        var impulse = new Complex[size];
        for (int i = 0; i < length; i++) impulse[delay + i] = hall[i].Real * Math.Exp(-6.9 * i / length);
        double level = 0.4 / Math.Sqrt(impulse.Sum(c => c.Real * c.Real));
        Transform(impulse);

        // Each pass's echoes overlap the next one.
        const int hop = size - delay - length;
        var block = new Complex[size];
        for (int at = 0; at < send.Length; at += hop)
        {
            for (int i = 0; i < size; i++) block[i] = i < hop && at + i < send.Length ? send[at + i] : 0;
            Transform(block);
            for (int i = 0; i < size; i++) block[i] *= impulse[i];
            Transform(block, inverse: true);
            for (int i = 0; i < Math.Min(size, send.Length - at); i++) output[at + i] += (float)(block[i].Real * level);
        }
    }

    /// <summary>A fast Fourier transform in place. The length must be a power of two.</summary>
    private static void Transform(Complex[] data, bool inverse = false)
    {
        int size = data.Length;
        for (int i = 1, j = 0; i < size; i++)
        {
            int bit = size >> 1;
            for (; (j & bit) != 0; bit >>= 1) j ^= bit;
            j ^= bit;
            if (i < j) (data[i], data[j]) = (data[j], data[i]);
        }
        var turns = new Complex[size / 2];
        for (int i = 0; i < turns.Length; i++) turns[i] = Complex.FromPolarCoordinates(1, (inverse ? 2 : -2) * Math.PI * i / size);
        for (int half = 1; half < size; half *= 2)
        for (int start = 0; start < size; start += 2 * half)
        for (int i = start; i < start + half; i++)
        {
            var (a, b) = (data[i], data[i + half] * turns[(i - start) * (size / (2 * half))]);
            (data[i], data[i + half]) = (a + b, a - b);
        }
        if (!inverse) return;
        for (int i = 0; i < size; i++) data[i] /= size;
    }

    private sealed class Channel
    {
        public int Program, Bank;
        public double BendRange = 2;
        public readonly Automation Bend = new(0), Modulation = new(0), Volume = new(100), Pan = new(64),
            Expression = new(127), Sustain = new(0), Reverb = new(40);
        private int m_parameter = -1;

        public void Control(int tick, int controller, int value)
        {
            switch (controller)
            {
                case 0: Bank = value; break;
                case 1: Modulation.Set(tick, value); break;
                case 7: Volume.Set(tick, value); break;
                case 10: Pan.Set(tick, value); break;
                case 11: Expression.Set(tick, value); break;
                case 64: Sustain.Set(tick, value); break;
                case 91: Reverb.Set(tick, value); break;
                // Registered parameter 0 is the bend range. Ignore the device's own parameters.
                case 98 or 99: m_parameter = -1; break;
                case 101: m_parameter = value << 7; break;
                case 100 when m_parameter >= 0: m_parameter = m_parameter & ~127 | value; break;
                case 6 when m_parameter == 0: BendRange = value; break;
            }
        }
    }

    /// <summary>Every value that a controller takes during the song. Each change lasts a tick, to avoid clicks.</summary>
    private sealed class Automation(double initial)
    {
        private readonly List<int> m_ticks = [];
        private readonly List<double> m_values = [];

        public void Set(int tick, double value)
        {
            if (m_ticks.Count > 0 && m_ticks[^1] == tick) m_values[^1] = value;
            else
            {
                m_ticks.Add(tick);
                m_values.Add(value);
            }
        }

        public double At(int tick)
        {
            int i = m_ticks.BinarySearch(tick);
            if (i < 0) i = ~i - 1;
            return i < 0 ? initial : m_values[i];
        }

        public double At(double tick)
        {
            int whole = (int)tick;
            double value = At(whole);
            return value + (At(whole + 1) - value) * (tick - whole);
        }
    }

    /// <summary>A DLS envelope. Times are in seconds. Held is when the key comes up.</summary>
    private readonly struct Envelope(double attack, double decay, double sustain, double release, double held)
    {
        public double Held => held;
        public double Release { get; } = Math.Max(0.006, release);

        private double Decayed(double t) => decay > 0 ? Math.Max(sustain, 1 - (t - attack) / decay) : sustain;

        public double Linear(double t)
        {
            double down = Math.Min(t, held);
            double value = down < attack ? down / attack : Decayed(down);
            return t <= held ? value : Math.Max(0, value - (t - held) / Release);
        }

        /// <summary>Volume rises in a straight line, then falls at a constant number of decibels per second.</summary>
        public double Amplitude(double t)
        {
            double down = Math.Min(t, held);
            double value = down < attack ? down / attack : Decibels(96 * (Decayed(down) - 1));
            return t <= held ? value : value * Decibels(-96 * (t - held) / Release);
        }

        private static double Decibels(double value) => Math.Pow(10, value / 20);
    }
}
