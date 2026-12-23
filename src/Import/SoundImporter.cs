namespace Disabuse;

/// <summary>
/// Convert the original effects and music from the player's own copy of Abuse. The source can be
/// a disc image, or any file in the folder of a mounted disc or an installed copy.
/// </summary>
internal static class SoundImporter
{
    // Each cue follows the play_sound calls in the original Lisp scripts. The game steps through
    // a cue's files in turn. Repeats let a sound overlap itself.
    private static readonly Dictionary<string, string> Cues = new()
    {
        // Weapons
        ["discharge"] = "zap2 zap2 zap2 zap2",
        ["antshot"] = "zap2 zap2 zap2 zap2",
        ["launch"] = "rocket02 rocket02",
        ["throw"] = "throw01 throw01",
        ["firebomb"] = "firebmb1 firebmb1",
        ["burst"] = "grenad01 grenad01 grenad01",
        // Ants
        ["antcall"] = "alien01 alien01 alien01",
        ["antland"] = "aland01 aland01 aland01",
        ["antslash"] = "aslash01 aslash01",
        ["anthit"] = "ahit01 ahit01 ahit01",
        ["scare"] = "amb10 amb10",
        ["antdeath"] = "adie05 poof05",
        ["bluedeath"] = "adie02 adie03 poof05",
        // Robots
        ["stomp"] = "blkfoot4 blkfoot4",
        ["cleaner"] = "cleaner cleaner cleaner",
        // Player
        ["pain"] = "plpain01 plpain02 plpain04 plpain10",
        ["death"] = "pldeth02 pldeth04 pldeth05 pldeth07",
        ["heartbeat"] = "speed02",
        ["sprint"] = "speed02",
        ["ammo"] = "ammo01 ammo01",
        ["health"] = "health01",
        ["saved"] = "save05",
        ["rebuild"] = "amb16",
        // Level
        ["blast"] = "blkfoot4 blkfoot4 blkfoot4 blkfoot4",
        ["crumble"] = "crmble01 crmble01",
        ["rock"] = "poof06 poof06 poof06 poof06",
        ["boulder"] = "ball01 ball01",
        ["switch"] = "switch01",
        ["door"] = "swish01 swish01",
        ["portalopen"] = "doorup01",
        ["portalclose"] = "doorup02",
        ["charge"] = "telept01",
        ["fadeon"] = "fadeon01",
        ["spring"] = "spring03",
        ["lift"] = "eleacc01",
        ["liftstop"] = "eledec01",
        ["field"] = "force01",
        ["lava"] = "lava01 lava01 lava01",
        // It pulses faster than the recording lasts, so four overlap
        ["beam"] = "amb16 amb16 amb16 amb16",
        ["button"] = "button02 button02",
        // The level report is new, so these are the original's bomb timer and menu button
        ["tally"] = "timerfst timerfst",
        ["tallylock"] = "button02 button02",
        // Ambient emitters, named after their index in AMB_SOUNDS
        ["ambience_tech"] = "ambtech2 ambtech2",
        ["ambience_space"] = "ambcave1 ambcave1",
        ["ambience_cave"] = "ambcave4 ambcave4",
        ["ambience_scream"] = "scream03",
        ["ambience_wail"] = "scream02",
        ["ambience_hollow"] = "ambcave2",
        ["ambience_drone"] = "amb13",
        ["ambience_deep"] = "amb11 amb11 amb11",
        ["ambience_appear"] = "amb16"
    };

    /// <summary>Every effect in a complete import.</summary>
    public static IEnumerable<string> CueNames => Cues.Keys;

    // The program takes the song from the level's number, and ignores the list in sfx.lsp. The training
    // level is number 00. Levels 02 and 03 aren't on its list, so they keep the song that's playing.
    private static readonly (string Cue, string Song)[] Songs =
        [("song_title", "intro"), ("song_training", "abuse00"), ("song_one", "abuse01")];

    /// <summary>Write the converted files to an empty folder. Returns whether that includes the music.</summary>
    public static async Task<bool> Import(string source, string output, IProgress<string> progress)
    {
        await Report("READING THE DISC");
        var files = FindFiles(source);
        var sounds = Cues.Values.SelectMany(names => names.Split(' ')).Distinct().ToDictionary(name => name, name =>
            files.TryGetValue($"sfx/{name}.wav", out var load) ? Widen(load()) : throw new InvalidDataException($"No {name}.wav in {source}"));

        if (Directory.Exists(output)) Directory.Delete(output, true);
        Directory.CreateDirectory(output);
        foreach (var (cue, names) in Cues)
        {
            int i = 0;
            foreach (string name in names.Split(' '))
                Riff.WriteWave(Path.Combine(output, $"{cue}-{i++}.wav"), sounds[name].Rate, 1, sounds[name].Samples);
        }

        if (InstrumentBank.SystemPath is not { } path || !Songs.All(s => files.ContainsKey($"music/{s.Song}.hmi"))) return false;
        var bank = new InstrumentBank(path);
        for (int i = 0; i < Songs.Length; i++)
        {
            await Report($"RECORDING SONG {i + 1}/{Songs.Length}");
            SongRenderer.Render(files[$"music/{Songs[i].Song}.hmi"](), bank, Path.Combine(output, Songs[i].Cue + "-0.wav"));
        }
        return true;

        async Task Report(string text)
        {
            progress.Report(text);
            // A browser has one thread for everything. Give it a moment to draw the message.
            if (OperatingSystem.IsBrowser()) await Task.Delay(100);
        }
    }

    /// <summary>Find every file by its path on the original disc or in its archives.</summary>
    private static Dictionary<string, Func<byte[]>> FindFiles(string source)
    {
        var files = File.Exists(source) ? DiscImage.Open(source) : null;
        if (files == null)
        {
            string folder = Directory.Exists(source) ? source : Path.GetDirectoryName(Path.GetFullPath(source));
            files = new Dictionary<string, Func<byte[]>>(StringComparer.OrdinalIgnoreCase);
            var folders = Directory.GetDirectories(folder).Where(path => Path.GetFileName(path).ToLowerInvariant() is "sfx" or "music");
            foreach (string path in folders.Prepend(folder).SelectMany(Directory.GetFiles))
                files[Path.GetRelativePath(folder, path).Replace('\\', '/')] = () => File.ReadAllBytes(path);
        }
        // The effects are on the third of the original floppies, and the music on the second.
        foreach (string disk in new[] { "disk2.dat", "disk3.dat" })
            if (files.TryGetValue(disk, out var load))
                foreach (var (name, unpack) in LhaArchive.Open(load())) files[name] = unpack;
        return files;
    }

    /// <summary>
    /// Hold each 8-bit sample for four 44.1 kHz ones, as the sound card did.
    /// Left at 11 kHz, the audio library smooths away the crunch above 5 kHz.
    /// </summary>
    private static (int Rate, short[] Samples) Widen(byte[] wave)
    {
        int rate = 0;
        var (_, start, end) = Riff.Chunks(wave, 0, wave.Length).First();
        foreach (var (tag, a, b) in Riff.Chunks(wave, start, end))
        {
            if (tag == "fmt ")
            {
                if (wave[a + 2] != 1 || wave[a + 14] != 8) throw new InvalidDataException("Expected 8-bit mono audio");
                rate = BitConverter.ToInt32(wave, a + 4);
            }
            else if (tag == "data")
                return (rate * 4, Enumerable.Range(0, 4 * (b - a)).Select(i => (short)(wave[a + i / 4] - 128 << 8)).ToArray());
        }
        throw new InvalidDataException("No audio in this WAV file");
    }
}
