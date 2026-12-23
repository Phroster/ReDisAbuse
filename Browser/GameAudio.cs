using System.Runtime.InteropServices.JavaScript;
using DTC.Core.Gaming;

namespace Disabuse;

internal sealed partial class GameAudio : IDisposable
{
    [JSImport("effect", "host")]
    private static partial void Effect(string name, double pan, double gain, double pitch);
    [JSImport("loop", "host")]
    internal static partial void Loop(string name, double pan, double gain, double pitch);
    [JSImport("pause", "host")]
    private static partial void Pause(bool paused);
    [JSImport("stopEffects", "host")]
    private static partial void Stop();

    private string m_song;

    public void SetPaused(bool paused) => Pause(paused);
    public void StopEffects() => Stop();

    public static GameAudio TryOpen() => new();
    public void Play(string path, float pan, float volume, float pitch, int voice) =>
        Effect(Path.GetFileName(path), pan, volume * 0.8, pitch);

    public void Update(MusicTrack? track, double elapsed)
    {
        string song = track is { } music ? Path.GetFileName(music.Path) : null;
        if (song == m_song) return;
        if (m_song != null) Loop(m_song, 0.5, 0, 1);
        if (song != null) Loop(song, 0.5, track.Value.Volume, 1);
        m_song = song;
    }

    public void Dispose() => StopEffects();
}
