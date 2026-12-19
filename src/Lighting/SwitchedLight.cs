using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// Dimmers watch destructible panels, sensors and delay gates. Interpolate the
/// original radius steps at 60 Hz, keeping the lamp's direction and aspect.
/// </summary>
internal sealed class SwitchedLight(MapLight lamp)
{
    private readonly MapObject m_sensor = Map.Objects[lamp.SensorId - 1];
    private int m_elapsed;
    public bool Triggered => m_elapsed > 0;
    public LightSource? Current { get; private set; } = Build(lamp);
    internal int Elapsed
    {
        get => m_elapsed;
        set
        {
            m_elapsed = value;
            Current = Build(lamp with { Radius = lamp.Radius + lamp.RadiusStep * value / 4 });
        }
    }

    public void Update(Factory game)
    {
        if (m_elapsed >= lamp.Steps * 4 ||
            (!game.Devices.Enabled(m_sensor) && !game.Devices.Terrain.Triggered(m_sensor))) return;
        if (m_elapsed == 0 && lamp.RadiusStep > 0)
            game.Play("relay", 0.32f, lamp.X, original: "fadeon");
        Elapsed++;
    }

    private static LightSource? Build(MapLight light)
    {
        if (light.Radius <= light.Inner) return null;
        return LightSource.Fill(Map, light);
    }
}
