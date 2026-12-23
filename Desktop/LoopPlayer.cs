using Raylib_cs;

namespace Disabuse;

internal sealed class LoopPlayer : IDisposable
{
    private Music m_stream;
    private bool m_loaded, m_playing;

    public LoopPlayer(string path)
    {
        m_stream = Raylib.LoadMusicStream(path);
        m_loaded = Raylib.IsMusicValid(m_stream);
        m_stream.Looping = true;
    }

    public void Play(float volume, float pitch, float pan)
    {
        if (!m_loaded) return;
        Raylib.SetMusicVolume(m_stream, volume);
        Raylib.SetMusicPitch(m_stream, pitch);
        Raylib.SetMusicPan(m_stream, 1 - pan);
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
