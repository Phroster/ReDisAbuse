using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// The recessed socket and the torn edge of a destroyed turret stay on the wall.
/// The same mount produces the same damage when restored from a checkpoint.
/// </summary>
internal sealed class TurretWreck
{
    private const int CoolTicks = 300;
    private readonly int m_start, m_seed, m_x, m_y;
    private readonly bool m_smokes;
    public Sprite Socket { get; }

    public TurretWreck(Turret gun, int start, out Sprite casing)
    {
        m_start = start;
        m_seed = gun.X * 397 + gun.Y;
        m_x = gun.TargetX;
        m_y = gun.TargetY;
        // A side-mounted gun may sit just below a small overhang. Let
        // smoke rise from the exposed face, never through a ceiling.
        m_smokes = !Map.Solid(m_x, m_y - 40) &&
            (Math.Abs(m_x - gun.X) > Math.Abs(m_y - gun.Y) || !Map.Solid(gun.X, gun.Y - 34));

        var source = gun.Image;
        var shell = start >= 0 ? source.CopyPixels() : null;
        var socket = new int[source.Width * source.Height];
        double phase = ParticleNoise.RandomUnit(m_seed) * Math.Tau;
        for (int y = 0; y < source.Height; y += 2)
        for (int x = 0; x < source.Width; x += 2)
        {
            int i = y * source.Width + x;
            int metal = source.Pixel(x, y);
            if (metal == 0) continue;
            double u = (x + 1.0) * 2 / source.Width - 1;
            double v = (y + 1.0) * 2 / source.Height - 1;
            double r = Math.Sqrt(u * u + v * v);
            double angle = Math.Atan2(v, u) + phase;
            double grain = ParticleNoise.RandomUnit(m_seed + i);
            // Tear away sections of the rim and leave uneven lengths of
            // sheared metal extending inwards from the surviving bolts.
            double edge = 0.71 + 0.21 * Math.Sin(angle * 3) + 0.14 * Math.Cos(angle * 7) + 0.16 * grain;
            int pixel;
            if (r > edge)
            {
                pixel = r - edge < 0.075 ? PixelSurface.Blend(metal, 0xc9aca1, 70)
                    : PixelSurface.Blend(metal, 0x1b1516, 84);
                if (shell != null)
                    shell[i] = shell[i + 1] = shell[i + source.Width] = shell[i + source.Width + 1] = 0;
            }
            else if (r < 0.85 + grain * 0.07)
            {
                // Soot inside the recess, with a little bare copper at the hub.
                double winding = 0.38 + 0.08 * Math.Sin(angle * 3) + 0.04 * grain;
                bool copper = Math.Abs(r - winding) < 0.055 && Math.Sin(angle * 2 + r * 5) > 0.1;
                pixel = copper ? PixelSurface.Blend(0x743620, 0xe69856, (int)(grain * 205))
                    : PixelSurface.Blend(0x0a090d, metal, r < 0.26 ? 22 : (int)(grain * 72));
            }
            else continue;
            socket[i] = socket[i + 1] = socket[i + source.Width] = socket[i + source.Width + 1] = pixel;
        }
        Socket = new Sprite(source.Width, source.Height, socket, source.Anchor);
        casing = shell == null ? null : new Sprite(source.Width, source.Height, shell, source.Anchor);
    }

    public void Update(Factory game)
    {
        int age = game.Tick - m_start;
        if (m_start < 0 || age >= CoolTicks || m_x - game.Camera < -80 || m_x - game.Camera > Factory.Width + 80 ||
            m_y - game.CameraY < -50 || m_y - game.CameraY > Factory.Height + 160) return;
        double heat = 1 - age / (double)CoolTicks;
        // Short out a few times at irregular intervals as the power dies.
        int cycle = age / 66;
        if (cycle < 4 && age % 66 == 20 + (int)(ParticleNoise.RandomUnit(m_seed + cycle) * 37))
            game.Sparks.Add(new SparkBurst(m_x, m_y, game.Tick, electrical: true));
        if (!m_smokes || ParticleNoise.RandomUnit(m_seed + game.Tick) >= heat * 0.48) return;
        var puff = SmokePuff.Emit(m_x, m_y - 2, game.Tick, heat * 3);
        game.Smoke.Add(puff with { Opacity = puff.Opacity * heat * 1.35, Soot = 0.16 + puff.Soot * 0.55 });
    }
}
