using Raylib_cs;

namespace Disabuse;

/// <summary>
/// Stream a looping effect and expose its mix to the offline recorder,
/// which runs without an audio device.
/// </summary>
internal sealed class SoundLoop : IDisposable
{
    private Music m_stream;
    private bool m_loaded, m_playing;
    private readonly float m_idlePitch;
    public float Volume { get; private set; }
    public float Pan { get; private set; }
    public float Pitch { get; private set; }

    public SoundLoop(string path, float idlePitch = 1)
    {
        Pitch = m_idlePitch = idlePitch;
        if (path == null) return;
        m_stream = Raylib.LoadMusicStream(path);
        m_loaded = Raylib.IsMusicValid(m_stream);
        m_stream.Looping = true;
    }

    public void Update(double elapsed, float target, float pan = 0.5f, float response = 14, float pitch = 1)
    {
        if (target == 0 && Volume == 0) return;
        Pan = pan;
        float blend = (float)(1 - Math.Exp(-elapsed * response));
        Volume += (target - Volume) * blend;
        Pitch += (pitch - Pitch) * blend;
        if (Volume < 0.0001f && target == 0)
        {
            Stop();
            return;
        }
        if (!m_loaded) return;
        Raylib.SetMusicVolume(m_stream, Volume);
        Raylib.SetMusicPitch(m_stream, Pitch);
        Raylib.SetMusicPan(m_stream, 1 - Pan);
        if (!m_playing)
        {
            Raylib.PlayMusicStream(m_stream);
            m_playing = true;
        }
        Raylib.UpdateMusicStream(m_stream);
    }

    public void SetPaused(bool paused)
    {
        if (!m_playing) return;
        if (paused) Raylib.PauseMusicStream(m_stream);
        else Raylib.ResumeMusicStream(m_stream);
    }

    public void Stop()
    {
        Volume = 0;
        Pitch = m_idlePitch;
        if (m_playing) Raylib.StopMusicStream(m_stream);
        m_playing = false;
    }

    public void Dispose()
    {
        if (!m_loaded) return;
        Raylib.UnloadMusicStream(m_stream);
        m_loaded = m_playing = false;
    }
}
