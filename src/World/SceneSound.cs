using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// The original's scenery with a sound of its own: bubbling lava and the pulsing beam at the exit.
/// Like there, it only runs while it's on screen.
/// </summary>
internal sealed class SceneSound(MapObject source)
{
    // Script ticks run at 15 Hz. The beam brightens and fades over eight of them.
    private const int ScriptTick = 4, Pulse = 8 * ScriptTick, Bubble = 5 * ScriptTick;
    private int m_wait;

    public static SceneSound[] ForLevel() =>
        Map.Objects.Where(o => o.Kind is "LAVA" or "TELE_BEAM").Select(o => new SceneSound(o)).ToArray();

    public void Update(Factory game)
    {
        if (source.X < game.Camera || source.X >= game.Camera + Factory.Width ||
            source.Y < game.CameraY || source.Y >= game.CameraY + Factory.Height) return;
        if (m_wait > 0)
        {
            m_wait--;
            return;
        }
        if (source.Kind == "TELE_BEAM")
        {
            game.PlayOriginal("beam", source.X, source.Y, 100 / 127f);
            m_wait = Pulse - 1;
        }
        else if (game.Tick % ScriptTick == 0 && Random.Shared.Next(100) == 0)
        {
            game.PlayOriginal("lava", source.X, source.Y, 64 / 127f);
            m_wait = Bubble;
        }
    }
}
