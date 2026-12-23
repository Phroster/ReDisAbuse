using System.Buffers.Binary;

namespace Disabuse;

/// <summary>Instruments and their recordings from a Downloadable Sounds (DLS) level 1 file.</summary>
internal sealed class InstrumentBank
{
    /// <summary>How a recording is tuned and looped. Gain is in decibels. A loop length of 0 plays once.</summary>
    public sealed record Sample(int Key, int Cents, double Gain, int LoopStart, int LoopLength);

    public sealed record Wave(int Rate, float[] Samples, Sample Sample);

    public sealed class Region
    {
        public int LowKey, HighKey = 127, LowVelocity, HighVelocity = 127, Options, Group, Wave;
        public Sample Sample;
        public Articulation Articulation;
    }

    /// <summary>The connections that shape a note, such as its envelopes and vibrato.</summary>
    public sealed class Articulation
    {
        private readonly Dictionary<(int Source, int Control, int Target), int> m_scales = [];

        public void Set(int source, int control, int target, int scale) => m_scales[(source, control, target)] = scale;

        public double Value(int target, double fallback = 0, int source = 0, int control = 0) =>
            m_scales.TryGetValue((source, control, target), out int scale) ? scale / 65536.0 : fallback;

        /// <summary>A time in seconds, which a note's velocity or key can stretch. Unset times are 0.</summary>
        public double Seconds(int target, int source = 0, double amount = 0) =>
            !m_scales.TryGetValue((0, 0, target), out int scale) || scale == int.MinValue ? 0 :
            Math.Pow(2, (scale / 65536.0 + (source == 0 ? 0 : amount * Value(target, source: source))) / 1200);
    }

    private const uint Drums = 0x80000000;
    private readonly byte[] m_data;
    private readonly Dictionary<(uint Bank, int Program), List<Region>> m_instruments = [];
    private readonly Dictionary<int, Wave> m_waves = [];
    private readonly int[] m_waveStarts;

    /// <summary>A web page can't open Windows' own file, so the player hands it over and it goes here.</summary>
    public const string BrowserPath = "/instruments.dls";

    /// <summary>The Roland set that Windows uses to play MIDI files. Null on other systems.</summary>
    public static string SystemPath
    {
        get
        {
            string path = OperatingSystem.IsBrowser() ? BrowserPath :
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), "drivers", "gm.dls");
            return (OperatingSystem.IsBrowser() || OperatingSystem.IsWindows()) && File.Exists(path) ? path : null;
        }
    }

    public InstrumentBank(string path)
    {
        m_data = File.ReadAllBytes(path);
        var (_, start, end) = Riff.Chunks(m_data, 0, m_data.Length).First();
        int pool = 0;
        foreach (var (tag, a, b) in Riff.Chunks(m_data, start, end))
        {
            if (tag == "ptbl")
                m_waveStarts = Enumerable.Range(0, Int(a + 4)).Select(i => Int(a + Int(a) + 4 * i)).ToArray();
            else if (tag == "wvpl") pool = a;
            else if (tag == "lins")
                foreach (var (_, c, d) in Riff.Chunks(m_data, a, b)) ReadInstrument(c, d);
        }
        for (int i = 0; i < m_waveStarts.Length; i++) m_waveStarts[i] += pool;
    }

    private int Int(int pos) => BinaryPrimitives.ReadInt32LittleEndian(m_data.AsSpan(pos));
    private int Short(int pos) => BinaryPrimitives.ReadUInt16LittleEndian(m_data.AsSpan(pos));

    private void ReadInstrument(int start, int end)
    {
        (uint, int) id = default;
        var regions = new List<Region>();
        Articulation shared = new();
        foreach (var (tag, a, b) in Riff.Chunks(m_data, start, end))
        {
            if (tag == "insh") id = ((uint)Int(a + 4), Int(a + 8));
            else if (tag == "lrgn") regions = Riff.Chunks(m_data, a, b).Select(r => ReadRegion(r.Start, r.End)).ToList();
            else if (tag == "lart") shared = ReadArticulation(a, b);
        }
        foreach (var region in regions) region.Articulation ??= shared;
        m_instruments[id] = regions;
    }

    private Region ReadRegion(int start, int end)
    {
        var region = new Region();
        foreach (var (tag, a, b) in Riff.Chunks(m_data, start, end))
        {
            if (tag == "rgnh")
                (region.LowKey, region.HighKey, region.LowVelocity, region.HighVelocity, region.Options, region.Group) =
                    (Short(a), Short(a + 2), Short(a + 4), Short(a + 6), Short(a + 8), Short(a + 10));
            else if (tag == "wsmp") region.Sample = ReadSample(a);
            else if (tag == "wlnk") region.Wave = Int(a + 8);
            else if (tag == "lart") region.Articulation = ReadArticulation(a, b);
        }
        return region;
    }

    private Articulation ReadArticulation(int start, int end)
    {
        var articulation = new Articulation();
        foreach (var (tag, a, _) in Riff.Chunks(m_data, start, end))
        {
            if (tag != "art1") continue;
            for (int i = 0, at = a + Int(a); i < Int(a + 4); i++, at += 12)
                articulation.Set(Short(at), Short(at + 2), Short(at + 4), Int(at + 8));
        }
        return articulation;
    }

    private Sample ReadSample(int pos)
    {
        int loop = pos + Int(pos);
        bool loops = Int(pos + 16) > 0;
        return new Sample(Short(pos + 4), (short)Short(pos + 6), Int(pos + 8) / 655360.0,
            loops ? Int(loop + 8) : 0, loops ? Int(loop + 12) : 0);
    }

    public Wave GetWave(int index)
    {
        if (m_waves.TryGetValue(index, out var wave)) return wave;
        int start = m_waveStarts[index], rate = 0, bits = 0;
        float[] samples = [];
        Sample sample = null;
        foreach (var (tag, a, b) in Riff.Chunks(m_data, start + 12, start + 8 + Int(start + 4)))
        {
            if (tag == "fmt ") (rate, bits) = (Int(a + 4), Short(a + 14));
            else if (tag == "wsmp") sample = ReadSample(a);
            else if (tag == "data")
            {
                samples = new float[bits == 16 ? (b - a) / 2 : b - a];
                for (int i = 0; i < samples.Length; i++)
                    samples[i] = bits == 16 ? (short)Short(a + i * 2) / 32768f : (m_data[a + i] - 128) / 128f;
            }
        }
        return m_waves[index] = new Wave(rate, samples, sample);
    }

    public Region Find(int channel, int bank, int program, int key, int velocity)
    {
        uint drums = channel == 9 ? Drums : 0;
        foreach (var id in new[] { (drums | (uint)bank << 8, program), (drums, program), (drums, 0) })
        {
            var region = m_instruments.GetValueOrDefault(id)?.Find(r => key >= r.LowKey && key <= r.HighKey &&
                velocity >= r.LowVelocity && velocity <= r.HighVelocity);
            if (region != null) return region;
        }
        return null;
    }
}
