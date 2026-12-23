using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// One tumbling piece. Resolve travel a pixel at a time against the same
/// slopes, doors and lift decks that stop sparks.
/// </summary>
internal sealed class DeathPart
{
    private readonly Sprite[] m_normal, m_effect;
    private readonly Sprite m_settled;
    private readonly int m_phase, m_radius, m_splitAge, m_spin;
    private Vector2 m_position, m_velocity;
    private int m_rotation, m_bounces, m_firstBounce;
    public bool IsCasing { get; init; }
    public bool Fragment => m_splitAge > 0;
    public int X => (int)m_position.X;
    public int Y => (int)m_position.Y;
    public bool Resting { get; private set; }

    public DeathPart(char part, char effect, int phase, Vector2 position, Vector2 velocity)
    {
        m_normal = Sequence($"4d{part}n", 1, 4);
        if (effect != 'n') m_effect = Sequence($"4d{part}{effect}", 1, 4);
        if (part == 'b') m_settled = Get("settled");
        m_phase = phase;
        m_radius = m_normal[0].Height / 2;
        m_position = position;
        m_velocity = velocity;
    }

    public DeathPart(SpriteFragment fragment, Vector2 position, Vector2 velocity, int age, int spin)
        : this(fragment.Frames, position, velocity, spin, age)
    {
        m_effect = fragment.Effect;
    }

    public DeathPart(Sprite[] frames, Vector2 position, Vector2 velocity, int spin, int splitAge = 1)
    {
        m_normal = frames;
        m_radius = frames[0].Height / 2;
        m_position = position;
        m_velocity = velocity;
        m_splitAge = splitAge;
        m_spin = spin;
    }

    private static DeathPart Scatter(SpriteFragment fragment, DeathPart parent, float speed, int age, int index)
    {
        var position = parent.m_position + new Vector2(fragment.OffsetX, fragment.OffsetY);
        int seed = parent.X * 397 + age * 31 + 3 * index;
        float Noise(int offset) => (float)ParticleNoise.RandomUnit(seed + offset);
        int side = fragment.OffsetX == 0 ? (index % 2 == 0 ? -1 : 1) : Math.Sign(fragment.OffsetX);
        // Retain the parent's tangential motion and redirect some of the impact outwards.
        float spread = side * speed * (0.15f + 0.27f * Noise(0));
        var velocity = parent.m_velocity + new Vector2(spread, speed * (0.09f - 0.25f * Noise(1)));
        int spin = side * (3 + (int)(4 * Noise(2)));
        return new DeathPart(fragment, position, velocity, age, spin);
    }

    public void Split(List<DeathPart> parts, int index, float speed, int age)
    {
        // The intact housing plates already spin as fragments. Their
        // splinters are ordinary fragments and cannot split again.
        if (m_bounces != 1) return;
        if (!IsCasing && (Fragment || m_normal[0].Width < 16)) return;
        var pieces = SpriteFragment.Split(m_normal[m_rotation], m_effect?[m_rotation], metal: IsCasing);
        if (pieces.Count < 2) return;

        // Keep the piece nearest the impact at the parent's index for smoke and pooling.
        pieces.Sort((a, b) => Math.Abs(a.OffsetX).CompareTo(Math.Abs(b.OffsetX)));
        parts[index] = Scatter(pieces[0], this, speed, age, 0);
        for (int i = 1; i < pieces.Count; i++)
            parts.Add(Scatter(pieces[i], this, speed, age, i));
    }

    // Return the impact speed once per bounce for the contact sound.
    public float Move(MapDevices devices, int age)
    {
        bool Blocked(int x, int y) => Map.Solid(x, y) || devices.StopsShot(x, y);
        if (Resting && Blocked(X, Y))
        {
            // Follow an ascending deck instead of letting it pass through the piece.
            foreach (var lift in devices.Lifts)
                if (lift.Over(X) && Y > lift.Y && Y <= lift.Y + 4 && !Map.Solid(X, Y))
                    m_position.Y = lift.Y;
            return 0;
        }
        Resting = false;
        if (Fragment)
        {
            // Friction at first contact slows the tumble as well as the slide.
            int spinTime = age - m_splitAge;
            if (m_firstBounce > 0) spinTime -= (age - m_firstBounce) / 2;
            m_rotation = (spinTime / m_spin) & 3;
        }
        else m_rotation = (m_phase + age / (3 + m_phase % 3)) % 4;
        m_velocity.Y = Math.Min(12, m_velocity.Y + 0.36f);
        int steps = (int)MathF.Ceiling(Math.Max(Math.Abs(m_velocity.X), Math.Abs(m_velocity.Y)));
        for (int step = 0; step < steps; step++)
        {
            float nx = m_position.X + m_velocity.X / steps;
            if (Blocked((int)nx + Math.Sign(m_velocity.X) * m_radius / 2, Y - m_radius))
                m_velocity.X *= -0.45f;
            else
                m_position.X = nx;

            float ny = m_position.Y + m_velocity.Y / steps;
            if (m_velocity.Y < 0)
            {
                if (Blocked(X, (int)ny - 2 * m_radius)) m_velocity.Y *= -0.25f;
                else m_position.Y = ny;
                continue;
            }
            if (!Blocked(X, (int)ny - 1))
            {
                m_position.Y = ny;
                continue;
            }

            float speed = m_velocity.Y;
            m_position.Y = (int)ny - 1;
            if (++m_bounces >= 2 || speed < 2)
            {
                // Settle on the flatter of the last two rotations.
                int next = (m_rotation + 1) % 4;
                if (m_normal[next].Height < m_normal[m_rotation].Height) m_rotation = next;
                Resting = true;
                m_velocity = Vector2.Zero;
            }
            else
            {
                m_firstBounce = age;
                m_velocity *= new Vector2(0.53f, -0.29f);
            }
            return speed;
        }
        return 0;
    }

    public void AddFigure(LevelLighting lighting, DeathKind kind, int age, int opacity = 255)
    {
        void Draw(Sprite sprite, int alpha)
        {
            alpha = alpha * opacity / 255;
            if (alpha <= 0) return;
            int bottom = Resting ? Y : Y - m_radius + sprite.Height / 2;
            // A long sliver can turn end-on during a low bounce.
            if (Fragment) bottom = Math.Min(bottom, Y + Factory.BootInset);
            var figure = lighting.AddFigure(X, bottom, sprite.Height / 2, Resting,
                Resting ? Factory.BootInset : 0, alpha, Fragment ? sprite.Width / 2 + 3 : 48);
            sprite.Draw(figure, ActorLighting.Centre - sprite.Width / 2, ActorLighting.Feet - sprite.Height);
        }

        if (kind == DeathKind.Disintegration)
        {
            Draw(m_effect[Math.Min(3, age / 8)], Math.Clamp((39 - age) * 15, 0, 255));
            return;
        }
        int end = kind == DeathKind.Fire ? 68 : 36;
        int effect = m_effect == null ? 0 : Math.Clamp((end - age) * 17, 0, 255);
        Draw(Resting && m_settled != null ? m_settled : m_normal[m_rotation], 255 - effect);
        if (effect > 0) Draw(m_effect[m_rotation], effect);
    }
}
