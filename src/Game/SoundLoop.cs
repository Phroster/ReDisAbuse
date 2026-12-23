namespace Disabuse;

/// <summary>
/// Stream a looping effect and expose its mix to the offline recorder,
/// which runs without an audio device.
/// </summary>
internal sealed class SoundLoop : IDisposable
{
    private readonly LoopPlayer m_player;
    public float Volume { get; private set; }
    public float Pan { get; private set; }

    public SoundLoop(string path)
    {
        if (path != null) m_player = new LoopPlayer(path);
    }

    public void Update(double elapsed, float target, float pan = 0.5f, float response = 14)
    {
        if (target == 0 && Volume == 0) return;
        Pan = pan;
        float blend = (float)(1 - Math.Exp(-elapsed * response));
        Volume += (target - Volume) * blend;
        if (Volume < 0.0001f && target == 0)
        {
            Stop();
            return;
        }
        m_player?.Play(Volume, 1, Pan);
    }

    public void SetPaused(bool paused) => m_player?.SetPaused(paused);

    public void Stop()
    {
        Volume = 0;
        m_player?.Stop();
    }

    public void Dispose() => m_player?.Dispose();
}
