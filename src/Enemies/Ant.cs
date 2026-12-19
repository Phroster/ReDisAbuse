using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class Ant
{
    private enum Action
    {
        Hidden, Hanging, Falling, Landing, Waiting, Running, Turning,
        Crouching, Diving, Aiming, Firing, Leaping, Crawling, CeilingFire, Bounding, BackingOff
    }

    // The extended claws reach 56 pixels and the tail reaches 64 in a dive.
    public const int DoorReach = 64;
    private const int KnockbackPixels = 3;
    private const int CeilingHeight = 62;
    private const int JumpSpacing = 96;
    // In both walk cycles the front claws move back about 6 doubled pixels
    // per frame and the hind claws about 10 while planted.
    private const int FrameTravel = 8;
    private static readonly Sprite Cocoon = Get("cocoon"), Dive = Get("dive"), Leap = Get("leap");
    // The last two "wait" frames have a muzzle flash painted into the artwork.
    private static readonly Sprite Aim = Get("wait1");
    private static readonly Sprite[] Firing = [Get("wait2"), Get("wait3"), .. Sequence("asht", 2, 4)];
    private static readonly Sprite[] Flinches = [Get("flinchUp"), Get("flinchDown")];
    private static readonly Sprite[] Running = Sequence("awlk", 1, 10), Turning = Sequence("atrn", 1, 5);
    // The folded ant extends progressively through these three poses.
    private static readonly Sprite[] Unfolding = [Get("hang4"), Get("hang1"), Get("hang2")];
    private const int UnfoldTicks = 3;
    private static readonly Sprite[] Falling = Sequence("affc", 1, 2), Landing = Sequence("acff", 1, 4);
    private static readonly Sprite[] CeilingFire = Sequence("cfire", 1, 3);
    private static readonly Sprite[] Crawling = Sequence("awkc", 1, 10);
    private readonly MapObject m_spawn;
    private readonly int m_sourceId;
    private readonly Random m_random;
    private readonly int m_reaction, m_rangeBias;
    private readonly int m_walkChance;
    private int m_retreatDelay;
    private int m_dropAt = -1;
    private int AimTicks => 18 + m_reaction;
    private int AttackRange => 360 + m_rangeBias;
    private bool Jumper => m_spawn.State == 6 && m_spawn.Kind == "ANT_ROOF";
    private Action m_action;
    private int m_age, m_recovery, m_stride;
    private int m_lastHit = -10;
    private int m_hits, m_knockback;
    private const int BurnTicks = 42, BurnInterval = 7;
    private MovingFire m_fire;
    private int m_burnLeft, m_burnDamage, m_burnOffset;
    private float m_rise, m_fraction;
    private bool m_dodge, m_called;

    public int X { get; private set; }
    public int Y { get; private set; }
    public int Health { get; private set; }
    public AntRemains Remains { get; private set; }
    public CocoonMotion Pod { get; private set; }
    private bool Hanging => m_action == Action.Hanging;
    public float VoicePitch { get; }
    public bool Blue => m_spawn.Variant == 1;
    public bool FiringFromCeiling => m_action == Action.CeilingFire;
    public bool Visible => Health > 0 && m_action != Action.Hidden;
    public bool Active => Visible && !Hanging;
    public bool Burning => m_fire != null;
    private float FireIntensity => Math.Min(1, m_burnLeft / 12f);
    public LightSource FireLight => new(X, CentreY, 98, 88, new Vector3(0.68f, 0.24f, 0.04f) * FireIntensity);
    public bool Grounded => m_action is Action.Landing or Action.Waiting or Action.Running or Action.Turning
        or Action.Crouching or Action.Aiming or Action.Firing or Action.BackingOff;
    public bool Recoiling => m_knockback != 0;
    // Keep the claws on the ceiling as the shorter firing frames take over.
    public int Inset => FiringFromCeiling ? CeilingFire[0].Height - CeilingHeight : Grounded ? Factory.BootInset : 0;
    private bool Dropping => m_action is Action.Hanging or Action.Falling;
    public int CentreHeight => Dropping ? 40 : 24;
    public int CentreY => Y - CentreHeight;
    public int Facing { get; private set; } = 1;
    public int HiddenTail { get; private set; }
    public FootPlant Feet => m_action is Action.Running or Action.Crawling or Action.BackingOff
        ? new FootPlant(Facing * (FrameTravel / 2 - m_stride % FrameTravel), 18, m_action == Action.Crawling)
        : default;

    public Ant(MapObject spawn, Random random, int index = 0)
    {
        m_sourceId = spawn.Id;
        if (spawn.Kind == "ANT_CRACK")
            spawn = spawn with { Id = Map.Objects.Length + index + 1, Health = spawn.Variant == 1 ? 50 : 15 };
        m_spawn = spawn;
        // Reuse the spawn seed without advancing either gameplay random stream.
        int seed = random.Next();
        VoicePitch = (Blue ? 0.68f : 0.95f) + 0.10f * (float)ParticleNoise.RandomUnit(seed);
        m_random = new Random(seed);
        m_reaction = m_random.Next(-3, 4);
        m_rangeBias = m_random.Next(-30, 31);
        m_action = spawn.State switch { 15 => Action.Hanging, 16 => Action.Hidden, _ => Action.Waiting };
        if (Hanging) Pod = new CocoonMotion(spawn);
        X = spawn.X;
        if (spawn.Kind == "ANT_CRACK")
        {
            m_action = Action.Diving;
            Facing = spawn.Direction;
            const int reach = 40;
            X += reach * Facing;
            HiddenTail = Dive.Anchor - reach;
        }
        Y = Grounded ? Map.FloorBelow(X, spawn.Y - 24) : spawn.Y;
        Health = spawn.Health;
        m_recovery = m_random.Next(17, 45);
        if (Jumper)
        {
            // Keep a preference for the life of the ant, but vary each retreat.
            m_walkChance = m_random.Next(2) == 0 ? 75 : 25;
            m_retreatDelay = NextRetreatDelay();
        }
    }

    public void PrepareJump(List<Ant> group)
    {
        // Also initialise untouched ants from checkpoints made before jump support.
        if (!Jumper || m_dropAt >= 0 || Health <= 0) return;
        Facing = m_spawn.Direction;
        X = m_spawn.X;
        Y = m_spawn.Y;
        // The map uses point-sized feet. Leave space for the claws and tail
        // when several ants start against the same vertical face.
        while (Math.Abs(X - m_spawn.X) < DoorReach && Map.Solid(X + Facing * DoorReach, Y - 20))
            X -= Facing;
        foreach (var other in group)
        {
            if (other == this) break;
            if (other.Jumper && Math.Abs(Y - other.Y) < 44 && Math.Abs(X - other.X) < JumpSpacing)
                X = other.X - Facing * JumpSpacing;
        }

        // Two screen pixels per source pixel, four simulation steps per source tick.
        m_rise = m_spawn.JumpY * 0.5f;
        Begin(Action.Bounding);
    }

    internal void Save(BinaryWriter writer)
    {
        writer.Write(m_sourceId);
        writer.Write(Health);
        writer.Write(X);
        writer.Write(Y);
        writer.Write(Facing);
        writer.Write((int)m_action);
        writer.Write(m_age);
        writer.Write(m_dropAt);
        writer.Write(m_recovery);
        writer.Write(m_rise);
        writer.Write(m_fraction);
        writer.Write(m_stride);
        writer.Write(HiddenTail);
        writer.Write(m_burnLeft);
        writer.Write(m_burnDamage);
    }

    internal static Ant Load(BinaryReader reader, Random random, int index)
    {
        int source = reader.ReadInt32() - 1;
        if ((uint)source >= Map.Objects.Length) throw new InvalidDataException();
        var ant = new Ant(Map.Objects[source], random, index)
        {
            Health = reader.ReadInt32(),
            X = reader.ReadInt32(),
            Y = reader.ReadInt32(),
            Facing = reader.ReadInt32(),
            m_action = (Action)reader.ReadInt32(),
            m_age = reader.ReadInt32(),
            m_dropAt = reader.ReadInt32(),
            m_recovery = reader.ReadInt32(),
            m_rise = reader.ReadSingle(),
            m_fraction = reader.ReadSingle(),
            m_stride = reader.ReadInt32(),
            HiddenTail = reader.ReadInt32(),
            m_burnLeft = reader.ReadInt32(),
            m_burnDamage = reader.ReadInt32()
        };
        if (!ant.Hanging) ant.Pod = null;
        if (ant.m_burnLeft > 0 && ant.Health > 0) ant.m_fire = new MovingFire(ant.X);
        return ant;
    }

    public void Damage(Factory game, int amount, int impactX, float directionX = 0)
    {
        int tick = game.Tick;
        game.WallBlood.Spray(X, CentreY, tick, directionX, amount >= Health);
        HiddenTail = 0;
        m_lastHit = tick;
        m_hits++;
        if (Grounded)
        {
            m_knockback = (int)MathF.Round(KnockbackPixels * directionX);
            m_dodge = true;
            Begin(Action.Waiting);
        }
        else if (m_action is Action.Crawling or Action.CeilingFire)
            Begin(Action.Falling);
        LoseHealth(game, amount, impactX - X);
    }

    private void LoseHealth(Factory game, int amount, int impactOffset)
    {
        Health = Math.Max(0, Health - amount);
        if (Health > 0) return;
        game.AntCall(this, dying: true);
        Remains = new AntRemains(this, game, Facing < 0, Burning, impactOffset);
        m_fire = null;
    }

    public void Ignite(int tick, int damage, int impactX)
    {
        m_burnOffset = impactX - X;
        int direction = -Math.Sign(m_burnOffset);
        // Spread even a lethal hit over the full burn. Consecutive skips can
        // strengthen a glancing hit without restarting the timer.
        damage = Math.Min(Health, damage);
        if (Burning)
        {
            m_burnDamage = Math.Max(m_burnDamage, damage);
            return;
        }
        m_fire = new MovingFire(tick + X);
        m_fire.Flicker(tick + m_spawn.Id);
        m_burnLeft = damage < Health / 2 ? BurnTicks / 2 : BurnTicks;
        m_burnDamage = damage;
        m_knockback = Grounded ? KnockbackPixels * direction : 0;
        Begin(Grounded ? Action.Waiting : Action.Falling);
    }

    private void Burn(Factory game)
    {
        if (!Grounded) MoveInAir(game);
        m_fire.Flicker(game.Tick + m_spawn.Id);
        if (m_burnLeft % 5 == 0)
            game.Smoke.Add(new SmokePuff(X, CentreY - 10, game.Tick, 56, -Facing * 9, 0.78, 0.34, 0.8));
        if (--m_burnLeft % BurnInterval != 0) return;
        int damage = m_burnDamage / (1 + m_burnLeft / BurnInterval);
        m_burnDamage -= damage;
        LoseHealth(game, damage, m_burnOffset);
        if (m_burnLeft == 0) m_fire = null;
    }

    public void DrawFire(PixelSurface frame, int cameraX, int cameraY)
    {
        m_fire?.Draw(frame, X - cameraX, CentreY + Inset - cameraY, FireIntensity * 0.78f, travelling: false);
    }

    private int NextRetreatDelay() => m_random.Next(12, 40); // 0.20 to 0.65 seconds at 60 Hz.

    private void Begin(Action action)
    {
        HiddenTail = 0;
        m_action = action;
        m_age = 0;
        if (Jumper && action == Action.Waiting) m_retreatDelay = NextRetreatDelay();
    }

    private bool Triggered(Factory game)
    {
        if (m_spawn.Links.Length == 0)
            return Math.Abs(game.X - X) < 260 && game.Y > Y;
        var sensor = Map.Linked(m_spawn);
        return game.Devices.Enabled(sensor) || sensor.Senses(game.X, game.Y) || game.Devices.PickupsCollected(sensor);
    }

    public void Update(Factory game)
    {
        // Keep a mid-jump spawn suspended until its room comes into range.
        if (m_action == Action.Bounding && m_dropAt < 0)
        {
            if (Math.Abs(game.X - m_spawn.X) > 500 || Math.Abs(game.Y - Y) > 218) return;
            m_dropAt = game.Tick;
        }
        // A spawn can already be inside the clearance when it becomes active.
        if (Active) X = game.Devices.ClearOfDoors(X, Y, DoorReach);
        if (Recoiling)
        {
            int direction = Math.Sign(m_knockback);
            m_knockback = Step(game.Devices, direction) ? m_knockback - direction : 0;
        }
        if (Health == 0)
        {
            Remains?.Update(game);
            return;
        }

        if (Grounded && !Blocked(game.Devices, X, Y)) Begin(Action.Falling);
        if (Burning)
        {
            Burn(game);
            return;
        }
        if (!game.PlayerVisible)
        {
            // Finish a jump or fall, then idle instead of attacking an empty spot.
            if (m_action is Action.Falling or Action.Leaping or Action.Diving or Action.Bounding) MoveInAir(game);
            else if (Grounded && m_action != Action.Waiting) Begin(Action.Waiting);
            else if (FiringFromCeiling) Begin(Action.Crawling);
            return;
        }

        int dx = (int)game.X - X, dy = (int)game.Y - Y;
        int range = Math.Abs(dx);
        if (!Active)
        {
            // Latch the trigger so running past a sensor cannot cancel the later drops.
            if (m_dropAt < 0)
            {
                if (!Triggered(game)) return;
                m_dropAt = game.Tick + game.Devices.ReleaseDelay(m_spawn);
            }
            if (game.Tick < m_dropAt) return;
            if (Hanging && m_age < Unfolding.Length * UnfoldTicks)
            {
                m_age++;
                return;
            }
            // A visible pod keeps its orientation through the drop. Turn on landing.
            Pod = null;
            if (!Hanging) Facing = dx < 0 ? -1 : 1;
            Begin(Action.Falling);
            return;
        }

        // Some broods emerge several rooms away. Announce them on approach.
        if (!m_called && range < 440 && Math.Abs(dy) < 240)
        {
            game.AntCall(this);
            m_called = true;
        }
        if (Grounded && m_recovery > 0) m_recovery--;
        if (Grounded && game.Tick - m_lastHit < 9) return;
        m_age++;
        switch (m_action)
        {
            case Action.Falling:
            case Action.Leaping:
            case Action.Diving:
            case Action.Bounding:
                MoveInAir(game);
                break;
            case Action.Landing:
            case Action.Turning:
            case Action.Firing:
                if (m_age >= (m_action == Action.Turning ? 15 : 12)) Begin(Action.Waiting);
                break;
            case Action.Crouching:
                if (m_age >= 16 + m_reaction)
                {
                    Begin(Action.Diving);
                    m_rise = -5.8f;
                    m_recovery = 48;
                    game.PlayOriginal("antslash", X, Y);
                }
                break;
            case Action.Aiming:
            case Action.CeilingFire:
                // The target can move or a shutter can close during the wind-up.
                // Only enter the bright frames if a shot actually left the muzzle.
                if (m_age == (FiringFromCeiling ? 6 : AimTicks) &&
                    (Facing * dx <= 0 || range > AttackRange || Math.Abs(dy) >= 200 || !game.TryFireAntShot(this)))
                {
                    m_recovery = game.ShotDelay(m_random.Next(42, 78));
                    Begin(FiringFromCeiling ? Action.Crawling : Action.Waiting);
                    break;
                }
                if (m_age >= (FiringFromCeiling ? 18 : AimTicks))
                {
                    m_recovery = game.ShotDelay(m_random.Next(42, 78));
                    Begin(FiringFromCeiling ? Action.Crawling : Action.Firing);
                }
                break;
            case Action.Crawling:
                Crawl(game, dx, dy);
                break;
            case Action.BackingOff:
                if (!BackOff(game, dx)) Begin(Action.Waiting);
                break;
            default:
                Pursue(game, dx, dy);
                break;
        }
    }

    private void Pursue(Factory game, int dx, int dy)
    {
        int range = Math.Abs(dx);
        if (range > 720 || Math.Abs(dy) > 218)
        {
            if (m_action == Action.Running) Begin(Action.Waiting);
            return;
        }

        if (dx * Facing < -8)
        {
            Facing = -Facing;
            Begin(Action.Turning);
            return;
        }

        if (m_dodge)
        {
            m_dodge = false;
            if (m_random.Next(2) == 0 && CanReachCeiling(game.Devices))
            {
                m_rise = -12;
                Begin(Action.Leaping);
                return;
            }
        }

        if (m_recovery == 0 && range < AttackRange && Math.Abs(dy) < 200 &&
            X - game.CombatLeft is >= 16 and <= Factory.StandardWidth - 16 &&
            game.ClearPath(X, Y - 30, (int)game.X, (int)game.Y - 30))
        {
            if (range < 200 + m_rangeBias / 2 && Math.Abs(dy) < 54 && (range < 92 || m_random.Next(2) == 0))
                Begin(Action.Crouching);
            else
            {
                Begin(Action.Aiming);
                // Give the next ant in the queue a moment to react when a door opens.
                foreach (var other in game.Ants)
                    if ((other.m_action is Action.Waiting or Action.Running) && other.Facing == Facing &&
                        Math.Abs(other.X - X) < 160 && Math.Abs(other.Y - Y) < 40)
                        other.m_recovery = Math.Max(other.m_recovery, 14);
            }
            return;
        }

        bool pursuing = range >= 48 && Math.Abs(dy) <= 100;
        if (!pursuing || !Run(game))
        {
            if (m_action == Action.Running) Begin(Action.Waiting);
            else if (Jumper && pursuing && m_age >= m_retreatDelay &&
                !game.ClearPath(X, Y - 30, (int)game.X, (int)game.Y - 30) && CanRetreat(game, -Facing))
            {
                if (m_random.Next(100) < m_walkChance)
                    Begin(Action.BackingOff);
                else
                {
                    Facing = -Facing;
                    m_rise = -m_random.Next(30, 44) / 10f;
                    Begin(Action.Bounding);
                }
            }
        }
        else if (m_action != Action.Running) Begin(Action.Running);
    }

    private bool Run(Factory game)
    {
        int gap = int.MaxValue;
        bool queued = false;
        foreach (var other in game.Ants)
        {
            if (other == this || !other.Active || Math.Abs(other.Y - Y) > 40) continue;
            int ahead = (other.X - X) * Facing;
            if (ahead < 0 || ahead >= gap || (ahead == 0 && other.m_spawn.Id >= m_spawn.Id)) continue;
            gap = ahead;
            queued = other.m_action == Action.Waiting && other.Facing == Facing;
        }

        // Back away from a stopped neighbour. Leave a little slack so neither
        // ant keeps changing direction at the edge of the gap.
        int spacing = Jumper ? JumpSpacing : 64;
        bool back = queued && gap < spacing;
        if (!back && gap < (queued ? spacing + 4 : spacing - 12)) return false;
        for (int i = 0; i < 3; i++)
        {
            if (!Step(game.Devices, back ? -Facing : Facing)) return false;
            Stride(game, false, back);
        }
        return true;
    }

    private void Stride(Factory game, bool ceiling, bool backwards = false)
    {
        // Two claw plants per ten-frame cycle. Only count pixels actually travelled.
        if (backwards && m_stride == 0) m_stride = Running.Length * FrameTravel;
        m_stride += backwards ? -1 : 1;
        if (m_stride % (5 * FrameTravel) == 0)
            game.AntFootfall(this, ceiling ? Y - CeilingHeight : Y, ceiling);
    }

    private bool Step(MapDevices devices, int direction)
    {
        // Follow the tread one pixel at a time and stop at the lip of a shaft.
        int x = X + direction, y = Y - 1;
        while (y <= Y + 1 && !Map.Solid(x, y) && !devices.Terrain.Contains(x, y)) y++;
        int front = x + direction * (Jumper ? DoorReach : 20);
        if (y > Y + 1 || devices.ClearOfDoors(x, y, DoorReach) != x ||
            Blocked(devices, x, y - 1) || Blocked(devices, front, y - 12) ||
            Blocked(devices, front, y - 36)) return false;
        X = x;
        Y = y;
        return true;
    }

    private static bool Blocked(MapDevices devices, int x, int y) =>
        Map.Solid(x, y) || devices.StopsShot(x, y);

    private bool CanReachCeiling(MapDevices devices)
    {
        for (int h = 50; h <= 204; h++)
            if (Blocked(devices, X, Y - h)) return h > 76;
        return false;
    }

    private bool BackOff(Factory game, int dx)
    {
        // Keep watching the ledge and stop if the player comes into view.
        if (m_age > 18 + m_reaction || dx * Facing <= 0 ||
            game.ClearPath(X, Y - 30, (int)game.X, (int)game.Y - 30)) return false;
        for (int i = 0; i < 2; i++)
        {
            if (!CanRetreat(game, -Facing) || !Step(game.Devices, -Facing)) return false;
            Stride(game, false, backwards: true);
        }
        return true;
    }

    private bool CanRetreat(Factory game, int direction)
    {
        int front = X + direction * (DoorReach + 1);
        if (Blocked(game.Devices, front, Y - 20) || Blocked(game.Devices, front, Y - 1)) return false;
        foreach (var other in game.Ants)
            if (other != this && other.Active && Math.Abs(other.Y - Y) < 48 &&
                (other.X - X) * direction is >= 0 and < 64) return false;
        return true;
    }

    private void MoveInAir(Factory game)
    {
        if (m_action == Action.Bounding)
        {
            int travel = (Math.Abs(m_spawn.JumpX) + (m_age & 1)) / 2;
            for (int i = 0; i < travel && CanRetreat(game, Facing); i++) X += Facing;
        }
        else if (m_action == Action.Diving)
        {
            for (int i = 0; i < 7; i++)
            {
                int front = X + Facing * (Jumper ? DoorReach : 22);
                if (game.Devices.ClearOfDoors(X + Facing, Y, DoorReach) != X + Facing ||
                    Blocked(game.Devices, front, Y - 20) || Blocked(game.Devices, X + Facing, Y - 1))
                {
                    Begin(Action.Falling);
                    break;
                }
                X += Facing;
                if (HiddenTail > 0) HiddenTail--;
            }
        }

        m_rise = Math.Min(12, m_rise + 0.45f);
        m_fraction += m_rise;
        int distance = (int)m_fraction;
        m_fraction -= distance;
        int direction = Math.Sign(distance);
        for (int i = 0; i < Math.Abs(distance); i++)
        {
            if (direction < 0)
            {
                int height = m_action == Action.Leaping ? CeilingHeight : 44;
                if (Blocked(game.Devices, X, Y - height - 1))
                {
                    if (m_action == Action.Leaping) Begin(Action.Crawling);
                    m_rise = m_fraction = 0;
                    return;
                }
            }
            else if (Blocked(game.Devices, X, Y + 1))
            {
                Y++;
                game.AntLanded(this, m_rise);
                m_rise = m_fraction = 0;
                Begin(Action.Landing);
                return;
            }
            Y += direction;
        }
    }

    private void Crawl(Factory game, int dx, int dy)
    {
        if ((Math.Abs(dx) < 24 && dy > 0) || Math.Abs(dx) > 560)
        {
            Begin(Action.Falling);
            return;
        }
        Facing = dx < 0 ? -1 : 1;
        if (m_recovery == 0 && Math.Abs(dx) < 240 + m_rangeBias / 2 && dy > 0 && dy < 200 &&
            game.ClearPath(X, Y - 30, (int)game.X, (int)game.Y - 30))
        {
            Begin(Action.CeilingFire);
            return;
        }
        for (int i = 0; i < 3; i++)
        {
            int x = X + Facing;
            if (game.Devices.ClearOfDoors(x, Y, DoorReach) != x ||
                !Blocked(game.Devices, x, Y - CeilingHeight - 1) ||
                Blocked(game.Devices, x, Y - CeilingHeight) || Blocked(game.Devices, x, Y - 10))
            {
                Begin(Action.Falling);
                return;
            }
            X = x;
            Stride(game, true);
        }
    }

    public Sprite Pose(int tick)
    {
        var sprite = Frame(tick);
        return Blue ? sprite.Alternate : sprite;
    }

    private Sprite Frame(int tick)
    {
        if (Hanging) return m_age == 0 ? Cocoon : Unfolding[(m_age - 1) / UnfoldTicks];
        if (Burning && Grounded) return Flinches[(m_burnLeft + m_spawn.Id * 7) / 12 % 2];
        if (tick - m_lastHit < 9) return Flinches[(m_spawn.Id + m_hits) % 2];
        return m_action switch
        {
            Action.Waiting => AntIdle.Pose(tick, m_spawn.Id),
            Action.Falling => Falling[m_age < 4 ? 0 : 1],
            Action.Landing => Landing[m_age / 3],
            Action.Running or Action.BackingOff => Running[m_stride / FrameTravel % Running.Length],
            Action.Turning => Turning[m_age / 3],
            Action.Crouching => Landing[0],
            Action.Diving or Action.Bounding => Dive,
            Action.Aiming => Aim,
            Action.Firing => Firing[m_age / 2],
            Action.Leaping => Leap,
            Action.Crawling => Crawling[m_stride / FrameTravel % Crawling.Length],
            Action.CeilingFire => CeilingFire[m_age / 6],
            _ => Firing[^1]
        };
    }

    public void DrawFigure(PixelSurface figure, int tick)
    {
        var sprite = Pose(tick);
        if (Pod != null)
        {
            Pod.Draw(figure, sprite, tick, (float)m_age / (Unfolding.Length * UnfoldTicks));
            return;
        }
        int top = ActorLighting.Feet - sprite.Height;
        sprite.DrawFigure(figure, ActorLighting.Centre, top, Facing < 0, HiddenTail);
        Feet.Apply(figure, sprite.Height);
        if (!Dropping) return;

        // The strand extends above the pod. Mask the silhouette before lighting
        // so only the exposed part casts a shadow or appears in a reflection.
        int left = ActorLighting.Centre - (Facing < 0 ? sprite.Width - sprite.Anchor : sprite.Anchor);
        for (int j = top; j < ActorLighting.Feet; j++)
        for (int i = left; i < left + sprite.Width; i++)
        {
            ref int pixel = ref figure.Pixels[j * figure.Width + i];
            if (pixel != 0 && Map.Solid(X + i - ActorLighting.Centre, Y + j - ActorLighting.Feet))
                pixel = 0;
        }
    }

    public bool Contains(int x, int y, int tick)
    {
        if (Dropping && Map.Solid(x, y)) return false;
        var sprite = Pose(tick);
        int row = y - (Y + Inset - sprite.Height);
        x -= Feet.AtRow(row, sprite.Height);
        int col = sprite.Anchor + (Facing < 0 ? X - x - 1 : x - X);
        return col >= HiddenTail && col < sprite.Width && (uint)row < sprite.Height && sprite.Opaque(col, row);
    }
}
