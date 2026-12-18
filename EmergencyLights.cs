using System.Numerics;

namespace Disabuse;

/// <summary>
/// Level 1 has a short deck over the turret shaft and a long one over the
/// timed hatch. The warning follows the relay clock even when off screen.
/// </summary>
internal sealed class EmergencyLights
{
    private const int Shaft = 1680, Hatch = 2880;
    private readonly LightSource[] m_walls, m_ceiling;
    private int m_shaftAge, m_hatchAge;
    public bool Active => Fade(m_shaftAge) > 0 || Fade(m_hatchAge) > 0;

    public EmergencyLights(LevelMap map)
    {
        LightSource Lamp(int x, int y, int radius) =>
            new(map, new MapLight(x, y, 0, 0, 2, radius, 0), new Vector3(2.55f, 0.085f, 0.04f), LightSource.Beacon);

        // Recessed in the shaft jambs, clear of the two opposing turrets.
        m_walls = [Lamp(1864, 1806, 444), Lamp(2336, 2060, 444)];
        // The floor strips here are buried until the deck gives way.
        m_ceiling = [Lamp(2610, 2704, 350), Lamp(3060, 2704, 350), Lamp(3570, 2704, 350)];
    }

    public void Update(Factory game, Action<LightSource> add)
    {
        m_shaftAge = game.Devices.Terrain.WarningAge(Shaft, game.Tick);
        m_hatchAge = game.Devices.Terrain.WarningAge(Hatch, game.Tick);
        float shaft = Fade(m_shaftAge);
        if (shaft > 0)
        {
            float swing = MathF.Sin(m_shaftAge * MathF.Tau / 100);
            add(m_walls[0].Sweep(0.44f + swing * 0.94f, shaft));
            add(m_walls[1].Sweep(MathF.PI + 0.19f + swing * 0.98f, shaft));
        }
        float hatch = Fade(m_hatchAge);
        if (hatch > 0)
            for (int i = 0; i < m_ceiling.Length; i++)
            {
                float swing = MathF.Sin(m_hatchAge * MathF.Tau / 106 + i * 1.2f);
                add(m_ceiling[i].Sweep(MathF.PI / 2 + swing * 1.04f, hatch));
            }
    }

    public LightSource Strip(LightSource light)
    {
        int age;
        // Skirting at the top and foot of the shaft, and under the long deck.
        if (light.Y == 1677 && light.X is >= 1740 and < 2340) age = m_shaftAge;
        else if (light.Y == 2217 && light.X is >= 1440 and < 1800) age = m_shaftAge;
        else if (light.Y == 2907 && light.X is >= 2460 and < 4140) age = m_hatchAge;
        else return light;
        float fade = Fade(age);
        if (fade == 0) return light;
        // A broad crest travels along the row, leaving the other lenses dim red.
        float wave = 0.5f + 0.5f * MathF.Cos((age + light.X / 8f) * MathF.Tau / 86);
        return light.Warn(fade, 0.22f + 0.78f * wave * wave);
    }

    private static float Fade(int age) => Math.Clamp(Math.Min(age / 15f, (360 - age) / 75f), 0, 1);
}
