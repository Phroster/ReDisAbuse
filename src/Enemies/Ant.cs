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
    private MapObject m_mover;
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
    private bool m_dodge;
    private int m_unseen;

    public int X { get; private set; }
    public int Y { get; private set; }
    public int Health { get; private set; }
    public AntRemains Remains { get; private set; }
    public CocoonMotion Pod { get; private set; }
    private bool Hanging => m_action == Action.Hanging;
    public bool Blue => m_spawn.Variant == 1;
    public bool FiringFromCeiling => m_action == Action.CeilingFire;
    public int MuzzleX => X + Facing * (FiringFromCeiling ? 20 : 30);
    public int MuzzleY => Y + Inset - (FiringFromCeiling ? 14 : 30);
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
        m_random = new Random(random.Next());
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
        // Keep a preference for the life of the ant, but vary each retreat.
        m_walkChance = m_random.Next(2) == 0 ? 75 : 25;
        m_retreatDelay = NextRetreatDelay();
    }

    // A switch can relocate a hanging ant to another ceiling. Keep the
    // original map ID so a checkpoint can restore it at its new position.
    public void MovePod(MapObject mover)
    {
        if (m_sourceId != mover.Links[1] || !Hanging) return;
        m_mover = mover;
        X = mover.X;
        Y = mover.Y;
        Pod = new CocoonMotion(m_spawn with { X = X, Y = Y });
    }

    public int? PodOpacity(Factory game) => m_mover != null && Hanging
        ? Math.Clamp(game.Devices.SwitchAge(m_mover, game.Tick) * 255 / 60, 0, 255) : null;

    public void PrepareSpawn(List<Ant> group)
    {
        if (Health <= 0) return;
        if (!Jumper)
        {
            if (Grounded) StandClearOfWall();
            return;
        }

        // Also initialise untouched ants from checkpoints made before jump support.
        if (m_dropAt >= 0) return;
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
            {
                // Try the other side of the group if spacing them backwards
                // would bury the second ant's tail in the wall.
                int spaced = other.X - Facing * JumpSpacing;
                if (!RoomToJump(spaced) && RoomToJump(other.X + Facing * JumpSpacing))
                    spaced = other.X + Facing * JumpSpacing;
                while (spaced != X && !RoomToJump(spaced)) spaced += Math.Sign(X - spaced);
                X = spaced;
            }
        }

        // Two screen pixels per source pixel, four simulation steps per source tick.
        m_rise = m_spawn.JumpY * 0.5f;
        Begin(Action.Bounding);

        bool RoomToJump(int x) => Map.Fits(x, Y) &&
            !Map.Solid(x - DoorReach, Y - 20) && !Map.Solid(x + DoorReach, Y - 20);
    }

    private void StandClearOfWall()
    {
        // Some markers put the feet just inside a room. Find enough space to
        // turn either way, keeping the entire move on the same platform.
        int direction = Map.Solid(X - DoorReach, Y - 36) ? 1 : -1;
        int x = X;
        while (Map.Solid(x - direction * DoorReach, Y - 36))
        {
            if (Math.Abs(x - X) == DoorReach) return;
            x += direction;
            if (!Map.Solid(x, Y) || Map.Solid(x, Y - 1) || Map.Solid(x + direction * DoorReach, Y - 36))
                return;
        }
        X = x;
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
        else if (ant.X != ant.m_spawn.X || ant.Y != ant.m_spawn.Y)
            foreach (var obj in Map.Objects)
                if (obj.Kind == "SWITCH_MOVER" && obj.Links.Length > 1) ant.MovePod(obj);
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
        if (action == Action.Waiting) m_retreatDelay = NextRetreatDelay();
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
        if (Jumper && m_action == Action.Bounding && m_dropAt < 0)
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
            // Every now and then, an ant that waits on the ceiling makes itself heard.
            if (game.Tick % 4 == 0 && range < (Hanging ? 820 : 320) && Math.Abs(dy) < 240 && Random.Shared.Next(128) == 0)
                game.PlayOriginal("scare", X, Y);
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

        // As in the original, scream at the first sight of the player, and again after losing them for a while.
        if (game.Tick % 4 == 0 && range < 820 && Math.Abs(dy) < 240)
        {
            bool seen = game.ClearPath(X, CentreY, (int)game.X, (int)game.Y - 30);
            if (seen && m_unseen is 0 or > 20) game.AntCall(this);
            m_unseen = seen ? 1 : m_unseen + 1;
        }
        if (m_recovery > 0 && (Grounded || m_action is Action.Crawling or Action.CeilingFire)) m_recovery--;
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
                    m_rise = range > 200 && CanLongJump(game.Devices) ? -8.6f : -5.8f;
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

        // Roll once per original game tick while engaged. A hit can also
        // provoke a dodge without waiting for the next roll.
        bool engaged = range < AttackRange && Math.Abs(dy) < 200 &&
            X - game.CombatLeft is >= 16 and <= Factory.StandardWidth - 16;
        if (m_dodge || (engaged && (game.Tick + m_spawn.Id) % 4 == 0 && m_random.Next(32) == 0))
        {
            m_dodge = false;
            if (dy >= -24 && TryCeiling(game)) return;
            if (range > 80 && TryRetreat(game)) return;
        }

        if (m_recovery == 0 && engaged && CanAim(game))
        {
            bool pounce = Math.Abs(dy) < 54 && ShouldPounce(game.Devices, range);
            Begin(pounce ? Action.Crouching : Action.Aiming);
            return;
        }

        if (range >= 48 && Math.Abs(dy) <= 100 && Run(game))
        {
            if (m_action != Action.Running) Begin(Action.Running);
        }
        else if (m_action == Action.Running) Begin(Action.Waiting);
        else if (engaged && m_age >= m_retreatDelay && !CanAim(game))
        {
            if (dy >= -24 && TryCeiling(game)) return;
            if (!TryRetreat(game)) Begin(Action.Waiting);
        }
    }

    // Check from the muzzle. The body can see over a ledge while the gun still points into it.
    private bool CanAim(Factory game) =>
        game.ClearPath(X, MuzzleY, MuzzleX, MuzzleY) &&
        game.ClearPath(MuzzleX, MuzzleY, (int)game.X, (int)game.Y - 30);

    private bool ShouldPounce(MapDevices devices, int range)
    {
        if (range < 92) return true;
        if (range <= 200) return m_random.Next(2) == 0;
        return range < 300 && m_random.Next(3) == 0 && CanLongJump(devices);
    }

    private bool CanLongJump(MapDevices devices)
    {
        // At -8.6 vertical speed the dive rises 78 pixels and lands on tick 38.
        int landing = X + Facing * 266;
        return !Blocked(devices, X + Facing * 133, Y - 122) &&
            !Blocked(devices, landing, Y - 24) && Blocked(devices, landing, Y + 24);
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
            queued = other.Facing == Facing
                ? other.m_action is Action.Waiting or Action.BackingOff
                : other.m_action == Action.Bounding;
        }

        // Give a retreating neighbour room to get a firing angle around a ledge.
        // Leave enough slack to avoid alternating between forward and backward steps.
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
        // Check the full reach high enough to clear the slope under the claws.
        int front = x + direction * (Jumper ? DoorReach : 20);
        if (y > Y + 1 || devices.ClearOfDoors(x, y, DoorReach) != x ||
            Blocked(devices, x, y - 1) || Blocked(devices, front, y - 12) ||
            Blocked(devices, front, y - 36) || Map.Solid(x + direction * DoorReach, y - 36)) return false;
        X = x;
        Y = y;
        return true;
    }

    private static bool Blocked(MapDevices devices, int x, int y) =>
        Map.Solid(x, y) || devices.StopsShot(x, y);

    private bool TryCeiling(Factory game)
    {
        for (int h = 50; h <= 204; h++)
        {
            if (!Blocked(game.Devices, X, Y - h)) continue;
            if (h <= 76) return false;
            // Don't keep jumping back onto a ceiling that ends at this wall.
            int ahead = X + Math.Sign(game.X - X) * (DoorReach + 1);
            if (CrawlBlocked(game.Devices, ahead, Y - h + CeilingHeight + 1)) return false;
            // Avoid landing on a neighbour already crawling across this stretch.
            foreach (var other in game.Ants)
            {
                if (!other.Active || Math.Abs(other.X - X) >= DoorReach) continue;
                if (other.m_action == Action.Leaping && Math.Abs(other.Y - Y) < CeilingHeight) return false;
                if (other.m_action is Action.Crawling or Action.CeilingFire &&
                    Math.Abs(other.Y - CeilingHeight - (Y - h)) < 24) return false;
            }
            m_rise = -12;
            Begin(Action.Leaping);
            return true;
        }
        return false;
    }

    private bool TryRetreat(Factory game)
    {
        if (!CanRetreat(game, -Facing)) return false;
        if (m_random.Next(100) < m_walkChance)
            Begin(Action.BackingOff);
        else
        {
            Facing = -Facing;
            m_rise = -m_random.Next(30, 44) / 10f;
            Begin(Action.Bounding);
        }
        return true;
    }

    private bool BackOff(Factory game, int dx)
    {
        // Keep watching the ledge and stop if the player comes into view.
        if (m_age > 48 + m_reaction || dx * Facing <= 0 || (m_age > 8 && CanAim(game))) return false;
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
            // Standing spawns have no jump velocity in the map.
            int travel = Jumper ? (Math.Abs(m_spawn.JumpX) + (m_age & 1)) / 2 : 6;
            for (int i = 0; i < travel && CanRetreat(game, Facing); i++) X += Facing;
        }
        else if (m_action == Action.Diving)
        {
            for (int i = 0; i < 7; i++)
            {
                int front = X + Facing * (Jumper ? DoorReach : 22);
                if (game.Devices.ClearOfDoors(X + Facing, Y, DoorReach) != X + Facing ||
                    Map.Solid(X + Facing * (Dive.Width - Dive.Anchor), Y - 36) ||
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

    private static bool CrawlBlocked(MapDevices devices, int front, int y) =>
        Blocked(devices, front, y - CeilingHeight) || Blocked(devices, front, y - 36) ||
        Blocked(devices, front, y - 10);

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
                Blocked(game.Devices, x, Y - CeilingHeight) || Blocked(game.Devices, x, Y - 10) ||
                CrawlBlocked(game.Devices, x + Facing * DoorReach, Y))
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
        // A falling ant can land with its tail still inside a low arch.
        // Keep the boot inset on the tread, clipping only above the feet.
        if (!Dropping && !Grounded) return;

        // The strand extends above the pod. Mask the silhouette before lighting
        // so only the exposed part casts a shadow or appears in a reflection.
        int left = ActorLighting.Centre - (Facing < 0 ? sprite.Width - sprite.Anchor : sprite.Anchor);
        for (int j = top; j < ActorLighting.Feet - Inset; j++)
        for (int i = left; i < left + sprite.Width; i++)
        {
            ref int pixel = ref figure.Pixels[j * figure.Width + i];
            if (pixel != 0 && Map.Solid(X + i - ActorLighting.Centre, Y + Inset + j - ActorLighting.Feet))
                pixel = 0;
        }
    }

    public bool Contains(int x, int y, int tick)
    {
        if ((Dropping || Grounded && y < Y) && Map.Solid(x, y)) return false;
        var sprite = Pose(tick);
        int row = y - (Y + Inset - sprite.Height);
        x -= Feet.AtRow(row, sprite.Height);
        int col = sprite.Anchor + (Facing < 0 ? X - x - 1 : x - X);
        return col >= HiddenTail && col < sprite.Width && (uint)row < sprite.Height && sprite.Opaque(col, row);
    }
}
