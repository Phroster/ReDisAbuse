namespace Disabuse;

internal sealed class LoopPlayer(string path) : IDisposable
{
    private readonly string m_name = Path.GetFileName(path);
    public void Play(float volume, float pitch, float pan) => GameAudio.Loop(m_name, pan, volume, pitch);
    public void Stop() => GameAudio.Loop(m_name, 0.5, 0, 1);
    public void SetPaused(bool paused) { } // Web Audio suspends the whole context.
    public void Dispose() => Stop();
}
