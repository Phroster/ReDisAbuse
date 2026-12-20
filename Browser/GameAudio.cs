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

    private bool m_started;

    public void SetPaused(bool paused) => Pause(paused);
    public void StopEffects() => Stop();

    public static GameAudio TryOpen() => new();
    public void Play(string path, float pan, float volume, float pitch, int voice) =>
        Effect(Path.GetFileName(path), pan, volume * 0.8, pitch);

    public void Update(MusicTrack track, double elapsed)
    {
        if (m_started) return;
        Loop(Path.GetFileName(track.Path), 0.5, track.Volume, 1);
        m_started = true;
    }

    public void Dispose() => StopEffects();
}
