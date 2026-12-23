using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// Replay the level's AMBIENT_SOUND emitters with the original effects.
/// </summary>
internal sealed class AmbientSound
{
    // The packed maps keep each emitter's position and trigger. These are the sound,
    // volume, repeat delay and random extra delay from level01.spe, level02.spe and level03.spe.
    private static readonly Dictionary<int, (string Cue, int Volume, int Delay, int Extra)> One = new()
    {
        [20] = ("appear", 127, 100, 0), [21] = ("appear", 127, 100, 0),
        [22] = ("appear", 127, 100, 0), [23] = ("appear", 127, 100, 0),
        [31] = ("tech", 127, 13, 0), [32] = ("tech", 127, 10, 0),
        [33] = ("scream", 127, 100, 0), [35] = ("cave", 127, 8, 0)
    }, Two = new()
    {
        [43] = ("scream", 127, 0, 0), [50] = ("space", 10, 7, 0), [51] = ("space", 100, 8, 0),
        [52] = ("space", 100, 7, 0), [53] = ("deep", 127, 7, 4)
    }, Three = new()
    {
        [22] = ("deep", 127, 10, 0), [30] = ("deep", 127, 0, 0), [31] = ("wail", 127, 0, 0),
        [32] = ("tech", 127, 9, 0), [33] = ("hollow", 127, 20, 10), [34] = ("drone", 127, 100, 100)
    };

    private readonly MapObject m_source, m_trigger;
    private readonly (string Cue, int Volume, int Delay, int Extra) m_sound;
    private readonly int m_lead;
    private bool m_sensed, m_done;
    private int m_wait;

    private AmbientSound(MapObject source, (string, int, int, int) sound)
    {
        m_source = source;
        m_sound = sound;
        m_trigger = source.Links.Length == 0 ? null : Map.Linked(source);
        // Level 1 doesn't run its delay gates, so look through to the input.
        if (Map == Campaign && m_trigger?.Kind == "GATE_DELAY")
        {
            m_lead = m_trigger.Delay * 4;
            m_trigger = Map.Linked(m_trigger);
        }
        m_wait = m_lead;
    }

    public static AmbientSound[] ForLevel()
    {
        var sounds = Map == Campaign ? One : Map == LevelTwo ? Two : Map == LevelThree ? Three : null;
        if (sounds == null) return [];
        return Map.Objects.Where(o => o.Kind == "AMBIENT_SOUND" && sounds.ContainsKey(o.Id))
            .Select(o => new AmbientSound(o, sounds[o.Id])).ToArray();
    }

    public void Update(Factory game)
    {
        if (m_done) return;
        if (!Active(game))
        {
            m_wait = m_lead;
            return;
        }
        if (m_wait-- > 0) return;
        game.PlayOriginal("ambience_" + m_sound.Cue, m_source.X, m_source.Y, m_sound.Volume / 127f);
        // Script ticks run at 15 Hz. A zero delay plays once.
        m_done = m_sound.Delay == 0;
        m_wait = 4 * (m_sound.Delay + Random.Shared.Next(m_sound.Extra + 1) + 1) - 1;
    }

    private bool Active(Factory game)
    {
        if (m_trigger == null) return true;
        if (m_trigger.Kind != "SENSOR")
            return game.Devices.Enabled(m_trigger) || game.Devices.Terrain.Triggered(m_trigger);
        return m_sensed = m_sensed
            ? Math.Abs(game.X - m_trigger.X) <= m_trigger.OffX && Math.Abs(game.Y - m_trigger.Y) <= m_trigger.OffY
            : m_trigger.Senses(game.X, game.Y);
    }
}
