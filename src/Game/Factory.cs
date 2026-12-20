using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// Positions are in world pixels. The player's origin is between its feet.
/// </summary>
internal sealed partial class Factory
{
    public const int StandardWidth = 640, Height = 480;
    // The window, CRT and lighting buffers share one size for the life of the process.
    public static readonly int Width = Environment.GetCommandLineArgs().Contains("--4:3") ? StandardWidth : 854;
    public const int ScanlineCount = Height / 2;
    public const double RunSpeed = 3.65;
    // Collision follows the rear lip. The boots sit a little farther onto the tread.
    public const int BootInset = 6;
    internal LevelMap Level { get; private set; } = Campaign;
    public bool UsingGamepad { get; private set; }
    public bool Training => Level == TrainingCourse.Map;
    public bool Climbing { get; private set; }
    private readonly FloorFireMode m_fireMode;
    private readonly Cheats m_cheats;
    private bool m_invincible;
    private string m_code = "";
    private int m_lastCodeTick;
    private readonly HashSet<Key> m_codeKeys = [];
    private readonly int? m_fixedSeed;
    private readonly string m_savePath;
    private byte[] m_trainingSave;
    private int m_nextSquelch, m_squelch;
    private Random m_goreRandom, m_soundRandom;
    private int m_nextAntCall, m_nextAntDeath, m_blueCallUntil;
    private readonly Predicate<LandingDust> m_dustExpired;
    private readonly Predicate<SmokePuff> m_smokeExpired;
    private readonly Predicate<SparkBurst> m_sparksExpired;
    private readonly Predicate<ArmourShard> m_updateArmour;
    private readonly Predicate<WallDebris> m_updateDebris;
    private readonly Predicate<RockFragment> m_updateFragment;
    private int m_messageTick;
    public string StationMessage { get; private set; }
    public int MessageAge => Tick - m_messageTick;
    public bool CanRestore { get; private set; }
    public Resurrection Revival { get; private set; }
    internal int Seed { get; private set; }
    private AutoPlayer m_auto;
    private double m_endTime;
    private LevelReport m_report;
    private TitleScreen m_title;
    private QuitPrompt m_quit;
    private Difficulty m_preferred;
    private int m_halfDamage;
    private int m_nextLavaHit;
    public Difficulty Difficulty { get; private set; }
    public bool OnTitle => m_title != null;
    public bool ConfirmingQuit => m_quit != null;
    private const double ReportMeltSeconds = 70.0 / 60;
    private const double DeathMeltSeconds = ReportMeltSeconds / 1.5;
    private ColumnMelt m_melt;
    private bool m_holdDuringMelt;
    private double m_scroll;
    private int m_lastScroll, m_nextWheelChange;
    public bool AutoPlaying => m_auto != null;
    private bool m_useRequested;
    private readonly FixedStepClock m_clock = new();
    private readonly HashSet<Key> m_keys = [], m_pad = [];
    private FactoryView m_view;
    private readonly GameAudio m_audio;
    public SoundLoop FieldHum { get; }
    public SoundLoop FanWhirr { get; }
    public SoundLoop CleanerEngine { get; }
    public SoundLoop Breathing { get; }
    public SoundLoop SpeedMotor { get; }
    private readonly MusicTrack m_hum = new(Sound("factory"), 0.42f) { LoopWholeTrack = true };
    private double m_speed, m_rise;
    private int m_jump, m_grace, m_footfall, m_antLanding, m_antStep;
    // At four ticks per shot, eight voices let the half-second tails finish before reuse.
    private const int TurretVoices = 8;
    private int m_nextTurretSound, m_turretVoice;
    // In the doubled 4wlk art the planted boot moves back 42 pixels over
    // three frame changes. Every fifth frame has both feet off the ground.
    private const int FrameTravel = 14, FramesPerStep = 5, StepTravel = FrameTravel * FramesPerStep;
    private int m_runDistance;
    private int m_lastLanding, m_nextSpark, m_nextFault, m_fault;
    private bool m_fireRequested, m_mouseDown, m_rightMouseDown;
    private Key m_lastMoveKey, m_runKey;
    private int m_lastMoveTick;
    private int m_speedTicks;
    private readonly (int X, int Y)[] m_trail = new (int, int)[4];
    public bool HasSpeed { get; private set; }
    // DTC.Core sends the east face button as Tab on the gamepad input channel.
    public bool SpeedActive => HasSpeed && !Ended && !InTransit &&
        (m_runKey != Key.None || m_rightMouseDown || m_keys.Contains(Key.E) || m_pad.Contains(Key.Tab));
    public ReadOnlySpan<(int X, int Y)> SpeedTrail => m_trail.AsSpan(0, Math.Min(m_speedTicks, m_trail.Length));
    public Weapons Weapons { get; private set; }
    public List<SpecialShot> Explosives { get; } = [];
    public List<FloorFire> Fires { get; } = [];
    public List<PlasmaBolt> Shots { get; } = [];
    public List<EnemyShot> EnemyShots { get; } = [];
    public (int X, int Y)? PointerTarget { get; private set; }
    public Vector2 StickAim { get; private set; }
    public (int X, int Y, int Tick) Flash { get; private set; }
    public MapDevices Devices { get; private set; }
    public List<Ant> Ants { get; private set; }
    public double CameraY { get; private set; }
    public int Transfers { get; private set; }
    public Teleport Transfer { get; private set; }
    public bool InTransit => Transfer is { InTransit: true };
    public float LandingSpeed { get; private set; }
    public int LandingAge => Tick - m_lastLanding;
    public bool Falling => m_rise > 0;
    public int Tick { get; private set; }
    public double X { get; private set; }
    public double Y { get; private set; }
    public int Facing { get; private set; } = 1;
    // Keep the original combat area independent of how much scenery is visible.
    public double CombatLeft { get; private set; }
    public double Camera => Math.Clamp(CombatLeft - (Width - StandardWidth) / 2, 0, Level.Width - Width);
    public int RunFrame => m_runDistance / FrameTravel;
    public bool RunningLeft => m_speed < 0;
    public int BootOffset => !Walking || RunFrame % FramesPerStep == FramesPerStep - 1
        ? 0 : (RunningLeft ? -1 : 1) * (FrameTravel / 2 - m_runDistance % FrameTravel);
    public bool Grounded { get; private set; } = true;
    public bool Walking => Grounded && Math.Abs(m_speed) > 0.3;
    public const int MaxHealth = 100;
    public const int HitTicks = 30;
    public int Health { get; private set; }
    private bool LowHealth => Health is > 0 and <= MaxHealth / 4;
    public int Ammo => Weapons[PickupKind.Bullets];
    public int Grenades => Weapons[PickupKind.Grenades];
    public int Rockets => Weapons[PickupKind.Rockets];
    public int Firebombs => Weapons[PickupKind.Firebombs];
    public int Hit { get; private set; }
    public bool Paused { get; private set; }
    public bool Won => m_report != null;
    public bool Melting => m_melt != null;
    public PlayerDeath Death { get; private set; }
    public bool Ended => Won || Death != null;
    public bool PlayerVisible => !Ended && Transfer is not { IsExit: true, Age: >= Teleport.Crossing };
    public List<LandingDust> Dust { get; } = [];
    public BootTracks Tracks { get; private set; }
    public List<SmokePuff> Smoke { get; } = [];
    public List<ArmourShard> Armour { get; } = [];
    public List<WallDebris> Debris { get; } = [];
    public List<SparkBurst> Sparks { get; } = [];
    public WallBlood WallBlood { get; private set; }

    public Random AntRandom { get; private set; }
    public List<GutStrand> Strands { get; } = [];

    public Factory(bool sound, int? seed = null, FloorFireMode fireMode = FloorFireMode.Simulation,
        bool autoPlay = false, Cheats cheats = default, string savePath = null, LevelMap startLevel = null)
    {
        m_cheats = cheats;
        m_fireMode = fireMode;
        m_fixedSeed = seed;
        m_savePath = savePath;
        m_preferred = DifficultySettings.Read(savePath);
        Difficulty = m_preferred;
        // Reuse the predicates across ticks, including after a checkpoint restore.
        m_dustExpired = p => Tick - p.Tick >= LandingDust.Lifetime;
        m_smokeExpired = p => Tick - p.Tick >= p.Lifetime;
        m_sparksExpired = burst => burst.Expired(Tick);
        m_updateArmour = shard => !shard.Update(this);
        m_updateDebris = burst => !burst.Update(Devices);
        m_updateFragment = piece => !piece.Update(this);
        m_audio = sound ? GameAudio.TryOpen() : null;
        FieldHum = new SoundLoop(m_audio == null ? null : Sound("field"));
        FanWhirr = new SoundLoop(m_audio == null ? null : Sound("fan"));
        CleanerEngine = new SoundLoop(m_audio == null ? null : Sound("cleaner"), idlePitch: 0.74f);
        Breathing = new SoundLoop(m_audio == null ? null : Sound("breath"));
        SpeedMotor = new SoundLoop(m_audio == null ? null : Sound("speed"), idlePitch: 0.53f);
        Restart(autoPlay, level: startLevel);
    }

    private List<Ant> LoadAnts()
    {
        return Map.Objects.Where(o => o.Kind is "ANT_ROOF" or "HIDDEN_ANT")
            .Select(o => new Ant(o, AntRandom))
            .ToList();
    }

    private static string Sound(string name) => Path.Combine(AppContext.BaseDirectory, "Sounds", name + ".wav");
    internal event Action<string, float, float, float> SoundPlayed;

    internal void Play(string name, float volume = 1, double? sourceX = null, Ant ant = null, int voice = 0)
    {
        float variation = name switch
        {
            "discharge" or "turretshot" => 0.03f,
            "impact" or "burst" or "blast" or "fracture" => 0.055f,
            _ when name.StartsWith("squelch", StringComparison.Ordinal) => 0.08f,
            _ when ant != null => 0.03f,
            _ => 0
        };
        float pitch = ant?.VoicePitch ?? 1;
        if (variation > 0) pitch *= 1 + variation * (2 * m_soundRandom.NextSingle() - 1);
        float pan = (float)Math.Clamp(((sourceX ?? X) - Camera) / Width, 0, 1);
        // Keep some of a warning call in both ears, even just off screen.
        if (name is "antcall" or "antdeath") pan = 0.16f + 0.68f * pan;
        // Give a blue warning priority over other kills in the same volley.
        if (Tick < m_blueCallUntil && ant?.Blue != true)
        {
            if (name == "antdeath") volume *= 0.35f;
            if (name is "burst" or "impact") volume *= 0.58f;
        }
        m_audio?.Play(Sound(name), pan, volume, pitch, voice);
        SoundPlayed?.Invoke(name, pan, volume, pitch);
    }

    public bool RollAntBurst() => Training || m_goreRandom.Next(4) < (Difficulty == Difficulty.Hard ? 3 : 2);

    public void AntCall(Ant ant, bool dying = false)
    {
        // Keep a brood from drowning out the weapons. Let a blue ant cut through.
        if (!ant.Blue && Tick < (dying ? m_nextAntDeath : m_nextAntCall)) return;
        double distance = Math.Max(Math.Abs(ant.X - X), Math.Abs(ant.CentreY - Y) * 1.5);
        if (distance >= 580) return;
        if (dying) m_nextAntDeath = Tick + 10;
        else if (ant.Blue) m_blueCallUntil = m_nextAntCall = Tick + 36;
        else m_nextAntCall = Tick + 17;
        // Alerts start around 440 pixels away. Save most of the rolloff for
        // distant deaths so the first call carries over a landing or explosion.
        float gain = (ant.Blue ? 0.98f : 0.88f) * (float)(1 - 0.2 * Math.Min(distance / 440, 1));
        if (distance > 440) gain *= (float)((580 - distance) / 140);
        if (dying) gain *= 0.78f;
        Play(dying ? "antdeath" : "antcall", gain, ant.X, ant);
    }

    public void PlayBurst(Ant ant)
    {
        int x = ant.X;
        if (Tick < m_nextSquelch || x < Camera - 80 || x > Camera + Width + 80) return;
        m_nextSquelch = Tick + 7;
        Play("fracture", 0.34f, x);
        Play("squelch" + m_squelch++ % 3, 0.55f, x, ant);
    }

    public void SetKey(Key key, bool down) => KeyChange(m_keys, key, down);
    public void SetGamepadKey(Key key, bool down) => KeyChange(m_pad, key, down);

    public void SetGamepadAim(Vector2 direction)
    {
        if (OnTitle || AutoPlaying || Paused || Ended || direction == Vector2.Zero) return;
        // Hold the last bearing at rest. Filter fine adjustments more than deliberate turns.
        float change = Vector2.Distance(StickAim, direction);
        if (change < 0.01f) return;
        StickAim = change >= 0.75f ? direction :
            Vector2.Normalize(Vector2.Lerp(StickAim, direction, 0.18f + change));
        PointerTarget = null;
        UsingGamepad = true;
    }

    public void ShowTitle() => m_title = new TitleScreen(m_preferred);

    private void OpenMenu()
    {
        Restart(autoPlay: true);
        ShowTitle();
        m_title.Menu.Activate();
    }

    private void StartGame()
    {
        Difficulty = m_preferred = m_title.Menu.Selected;
        DifficultySettings.Write(m_savePath, Difficulty);
        Persist("difficulty.txt");
        Restart(level: m_title.Menu.Training ? TrainingCourse.Map : Campaign);
    }

    private void KeyChange(HashSet<Key> source, Key key, bool down)
    {
        using var scope = new MapScope(this);
        if (!down)
        {
            source.Remove(key);
            if (source == m_keys)
            {
                m_codeKeys.Remove(key);
                if (key == m_runKey) m_runKey = Key.None;
            }
            return;
        }
        // The controller sends both fire controls as LeftCtrl.
        if (source == m_keys && key is Key.LeftCtrl or Key.RightCtrl) return;
        if (!source.Add(key)) return;
        UsingGamepad = source == m_pad;
        if (m_quit != null)
        {
            if (m_quit.KeyDown(key) is bool quit) AnswerQuit(quit);
            source.Add(key);
            return;
        }
        if (m_title?.Menu.ShowingAbout == true)
        {
            m_title.Menu.KeyDown(key);
            return;
        }
        if (key == Key.Escape)
        {
            if (OnTitle) m_title = null;
            else if (AutoPlaying) OpenMenu();
            else
            {
                m_quit = new QuitPrompt(Paused);
                SetPaused(true);
            }
            source.Add(key);
            return;
        }
        if (Training && key == Key.F9) return;
        if (key == Key.F9 || key == Key.Enter && Death != null && !AutoPlaying && CanRestore)
        {
            if (Revival is not { Rebuilding: true }) Restore();
            if (OnTitle)
            {
                m_title.Menu.Activate();
                m_title.Menu.Message = StationMessage;
            }
            source.Add(key);
            return;
        }
        if (OnTitle || AutoPlaying)
        {
            if (!OnTitle) OpenMenu();
            else if (m_title.Menu.KeyDown(key)) StartGame();
            source.Add(key);
            return;
        }
        if (Won && key == Key.Enter)
        {
            m_report.Skip();
            return;
        }
        if (key == Key.R || (Death != null && key == Key.Enter))
        {
            Restart(level: Level);
            source.Add(key);
            return;
        }
        if (Ended) return;
        if (key == Key.P)
        {
            SetPaused(!Paused);
            return;
        }
        if (Paused || Revival is { Rebuilding: true }) return;
        if (source == m_keys && TryCheat(key)) return;
        if (source == m_keys && HasSpeed && !InTransit && key is Key.Left or Key.Right or Key.A or Key.D)
        {
            // Golden Axe's quarter-second window, measured in 60 Hz simulation ticks.
            m_runKey = key == m_lastMoveKey && Tick - m_lastMoveTick < 15 ? key : Key.None;
            m_lastMoveKey = key;
            m_lastMoveTick = Tick;
        }
        if (!InTransit && (key is Key.OemComma or Key.OemPeriod || source == m_pad && key is Key.LeftShift or Key.RightShift))
            Weapons.Cycle(this, key is Key.OemComma or Key.LeftShift ? -1 : 1);
        if ((key is Key.Up or Key.W) && Grounded && Devices.LiftUnder(X, Y) is { AtBottom: true })
            m_useRequested = true;
        else if (!Climbing && (key is Key.Up or Key.W || (source == m_pad && key is Key.Space or Key.Enter))) m_jump = 7;
        if (key is Key.Down or Key.S) m_useRequested = true;
        if (source == m_pad && key == Key.LeftCtrl)
        {
            PointerTarget = null;
            m_fireRequested = true;
        }
    }

    private void SetPaused(bool paused)
    {
        if (Paused == paused) return;
        m_code = "";
        m_lastMoveKey = m_runKey = Key.None;
        Paused = paused;
        m_audio?.SetPaused(paused);
        FieldHum.SetPaused(paused);
        FanWhirr.SetPaused(paused);
        CleanerEngine.SetPaused(paused);
        Breathing.SetPaused(paused);
        SpeedMotor.SetPaused(paused);
    }

    private void AnswerQuit(bool quit)
    {
        bool wasPaused = m_quit.WasPaused;
        m_quit = null;
        if (quit) OpenMenu();
        else
        {
            var aim = PointerTarget;
            var stick = StickAim;
            ClearInput();
            PointerTarget = aim;
            StickAim = stick;
            SetPaused(wasPaused);
        }
    }

    private bool TryCheat(Key key)
    {
        // Allow two seconds between letters. A wrong key still gets its usual action.
        if (Tick - m_lastCodeTick >= 120) m_code = "";
        if (m_code.Length == 0 && key != Key.I) return false;
        m_code = (m_code, key) switch
        {
            (_, Key.I) => "I",
            ("I", Key.D) => "ID",
            ("ID", Key.K) => "IDK",
            ("IDK", Key.F) => "IDKF",
            ("IDKF", Key.A) => "IDKFA",
            ("ID", Key.D) => "IDD",
            ("IDD", Key.Q) => "IDDQ",
            ("IDDQ", Key.D) => "IDDQD",
            _ => ""
        };
        if (m_code.Length == 0) return false;

        // Keep matched keys down for repeat detection, but out of movement until key-up.
        m_codeKeys.Add(key);
        m_lastCodeTick = Tick;
        if (m_code == "IDKFA") Weapons.Refill();
        else if (m_code == "IDDQD") m_invincible = true;
        else return true;
        m_code = "";
        Play("cheat", 0.7f);
        return true;
    }

    public void Pointer(int x, int y, bool down, bool rightDown, bool pressed)
    {
        using var scope = new MapScope(this);
        if (pressed) UsingGamepad = false;
        if (m_quit != null)
        {
            if (m_quit.Pointer(x, y, down && pressed) is bool quit) AnswerQuit(quit);
            return;
        }
        if (OnTitle || AutoPlaying)
        {
            if (!OnTitle)
            {
                if (!pressed) return;
                OpenMenu();
                pressed = false;
            }
            if (m_title.Pointer(x, y, down && pressed)) StartGame();
            return;
        }
        if (down && pressed && !m_mouseDown && !Paused && !Ended && Revival is not { Rebuilding: true })
            m_fireRequested = true;
        m_mouseDown = down && (pressed || m_mouseDown);
        m_rightMouseDown = rightDown && (pressed || m_rightMouseDown);
        StickAim = Vector2.Zero;
        PointerTarget = (Math.Clamp(x, 8, Width - 9), Math.Clamp(y, 8, Height - 9));
    }

    public void ReleasePointer() => m_mouseDown = m_rightMouseDown = false;

    public void ScrollWeapons(double delta)
    {
        if (delta == 0 || AutoPlaying || Paused || Ended || InTransit || Revival is { Rebuilding: true }) return;
        // A trackpad can send many fractions of a notch in one gesture.
        if (Tick < m_nextWheelChange) return;
        if (Tick - m_lastScroll > 12 || m_scroll * delta < 0) m_scroll = 0;
        m_lastScroll = Tick;
        m_scroll += delta;
        if (Math.Abs(m_scroll) < 0.99) return;
        Weapons.Cycle(this, m_scroll > 0 ? -1 : 1);
        m_scroll = 0;
        m_nextWheelChange = Tick + 5;
    }

    public void ClearInput()
    {
        m_keys.Clear();
        m_pad.Clear();
        m_lastMoveKey = m_runKey = Key.None;
        m_codeKeys.Clear();
        m_code = "";
        m_scroll = 0;
        m_nextWheelChange = 0;
        m_jump = 0;
        m_useRequested = m_fireRequested = false;
        ReleasePointer();
        PointerTarget = null;
        StickAim = Vector2.Zero;
    }

    private void Restart(bool autoPlay = false, Checkpoint save = null, ColumnMelt melt = null,
        LevelMap level = null, Weapons carried = null)
    {
        using var scope = new MapScope(this);
        level ??= Campaign;
        if (m_view == null || Level != level)
        {
            Level = level;
            m_view = new FactoryView();
        }
        m_title = null;
        m_quit = null;
        m_audio?.StopEffects();
        FieldHum.Stop();
        FanWhirr.Stop();
        CleanerEngine.Stop();
        Breathing.Stop();
        SpeedMotor.Stop();
        m_audio?.SetPaused(false);
        if (autoPlay) Difficulty = Difficulty.Normal;
        else if (save != null) Difficulty = save.Difficulty;
        m_halfDamage = 0;
        m_nextLavaHit = 0;
        m_auto = autoPlay ? new AutoPlayer(level) : null;
        m_invincible = m_cheats.Invincible;
        m_endTime = 0;
        Paused = false;
        m_report = null;
        m_melt = melt;
        m_holdDuringMelt = melt != null && Death != null;
        Tick = save?.Tick ?? 0;
        Hit = m_footfall = m_antLanding = m_antStep = 0;
        m_nextTurretSound = m_turretVoice = 0;
        m_nextSquelch = m_squelch = 0;
        m_nextSpark = m_nextFault = m_fault = 0;
        Seed = save?.Seed ?? m_fixedSeed ?? Random.Shared.Next();
        AntRandom = save?.Random ?? new Random(Seed);
        // Cosmetic rolls must not change enemy behaviour.
        m_goreRandom = new Random(Seed ^ Tick ^ 0x47a1);
        m_soundRandom = new Random(Seed ^ Tick ^ 0x50ad);
        m_nextAntCall = m_nextAntDeath = m_blueCallUntil = 0;
        StationMessage = null;
        // Starting a fresh run keeps the file for F9 without automatically
        // jumping into a previous run on the first death.
        CanRestore = save != null;
        if (save == null) m_trainingSave = null;
        Revival = null;
        HasSpeed = save?.HasSpeed ?? false;
        Devices = save?.Devices ?? new MapDevices(AntRandom, m_fireMode, m_cheats.Speed);
        Transfers = save?.Transfers ?? 0;
        Transfer = null;
        Death = null;
        Health = MaxHealth;
        Tracks = new BootTracks();
        WallBlood = new WallBlood();
        Weapons = save?.Weapons ?? carried ?? new Weapons();
        m_view.Hud.Update(this, reset: true);
        if (save == null && m_cheats.FullAmmo) Weapons.Refill();
        Facing = save?.Facing ?? 1;
        Place(save?.Station ?? Level.Find("START"));
        Ants = save?.Ants ?? LoadAnts();
        foreach (var ant in Ants) ant.PrepareSpawn(Ants);
        Smoke.Clear();
        Strands.Clear();
        Armour.Clear();
        Debris.Clear();
        Sparks.Clear();
        Shots.Clear();
        EnemyShots.Clear();
        Flash = (0, 0, -10);
        Explosives.Clear();
        Fires.Clear();
        m_clock.Reset();
        ClearInput();
        if (save != null)
        {
            // The console's anchor is on the wall above the walkable floor.
            while (Y < save.Station.Y + 64 && Fits((int)X, (int)Y + 1)) Y++;
            Grounded = !Fits((int)X, (int)Y + 1);
            Revival = new Resurrection(this, save.Station);
            if (melt == null) Play("rebuild", 0.74f);
        }
        if (melt != null) Play("clatter1", 0.45f, Camera + Width / 2);
    }

    private void Message(string text)
    {
        StationMessage = text;
        m_messageTick = Tick;
    }

    private string SavePath(LevelMap map) => map.Number > 1 && m_savePath != null
        ? Path.Combine(Path.GetDirectoryName(m_savePath) ?? "", $"level{map.Number:00}.sav")
        : m_savePath;

    partial void Persist(string file);

    private void Save(MapObject station)
    {
        try
        {
            var bytes = Checkpoint.Capture(this, station);
            if (Training) m_trainingSave = bytes;
            else
            {
                string path = SavePath(Level);
                Checkpoint.Write(path, bytes);
                Persist(Path.GetFileName(path));
            }
            CanRestore = true;
            Message("SAVED");
            Play("saved", 0.7f, station.X);
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException)
        {
            Message("SAVE FAILED");
        }
    }

    private void Restore()
    {
        var map = AutoPlaying ? Campaign : Level;
        if (AutoPlaying && m_savePath != null &&
            File.GetLastWriteTimeUtc(SavePath(LevelTwo)) > File.GetLastWriteTimeUtc(m_savePath))
            map = LevelTwo;
        if (AutoPlaying && m_savePath != null &&
            File.GetLastWriteTimeUtc(SavePath(LevelThree)) > File.GetLastWriteTimeUtc(SavePath(map)))
            map = LevelThree;
        if (ReadCheckpoint(map) is { } save) Restart(save: save, level: map);
    }

    private Checkpoint ReadCheckpoint(LevelMap map)
    {
        bool training = map == TrainingCourse.Map;
        if (training ? m_trainingSave == null : !File.Exists(SavePath(map)))
        {
            CanRestore = false;
            Message("NO SAVE");
            return null;
        }
        try
        {
            // Checkpoint device and actor IDs are local to their own map.
            using var scope = new MapScope(map);
            return Checkpoint.Read(training ? m_trainingSave : File.ReadAllBytes(SavePath(map)), m_fireMode);
        }
        catch (Exception e) when (e is IOException or InvalidDataException or UnauthorizedAccessException)
        {
            CanRestore = false;
            Message("LOAD FAILED");
            return null;
        }
    }

    public void Update(double elapsed)
    {
        using var scope = new MapScope(this);
        if (Paused) return;
        m_audio?.Update(m_hum, elapsed);
        if (Death != null && (m_endTime += elapsed) >= 3.5)
        {
            var melt = new ColumnMelt(Width, Height, m_view.Draw(this), DeathMeltSeconds);
            var save = !AutoPlaying && CanRestore ? ReadCheckpoint(Level) : null;
            Restart(AutoPlaying, save, melt, Level);
            return;
        }
        m_clock.Advance(elapsed);
        while (m_clock.TryStep())
        {
            if (m_title != null)
            {
                if (m_title.Advance(this)) m_title = null;
                continue;
            }
            if (Won)
            {
                if (!m_report.Advance(this)) continue;
                var transition = new ColumnMelt(Width, Height, m_report.Draw(), ReportMeltSeconds);
                if (Level != LevelThree)
                    Restart(AutoPlaying, melt: transition, level: Level == Campaign ? LevelTwo : LevelThree, carried: Weapons);
                else
                    Restart(autoPlay: true, melt: transition);
                break;
            }
            if (m_melt != null)
            {
                // Let the demo run under the level report. After death, keep
                // the new room still until the player can see the entire scan.
                bool finished = m_melt.Advance(1.0 / 60);
                if (!finished && m_holdDuringMelt) continue;
                if (finished)
                {
                    m_melt = null;
                    if (Revival != null) Play("rebuild", 0.74f);
                }
            }
            if (Death == null || !Death.SkipStep()) Step();
        }
        UpdateFieldHum(elapsed);
        UpdateFanWhirr(elapsed);
        UpdateCleanerEngine(elapsed);
        Breathing.Update(elapsed, LowHealth && PlayerVisible ? 0.29f : 0, response: Ended ? 45 : 6);
        float load = SpeedActive && Walking ? (float)(Math.Abs(m_speed) / RunSpeed) : 0;
        float pan = (float)Math.Clamp((X - Camera) / Width, 0, 1);
        SpeedMotor.Update(elapsed, 0.2f * load, pan, response: load > 0 ? 11 : 8, pitch: 0.53f + 0.47f * load);
    }

    private void UpdateFanWhirr(double elapsed)
    {
        // The fans are far enough apart to share one stream. Keep the last
        // pitch and position while it fades out behind a wall or on transfer.
        var mix = (Volume: 0f, FanWhirr.Pan, FanWhirr.Pitch);
        if (m_title == null && !Won && !InTransit)
        {
            foreach (var fan in Foundry.Fans)
            {
                var sound = fan.SoundAt(this);
                if (sound.Volume > mix.Volume) mix = sound;
            }
        }
        FanWhirr.Update(elapsed, mix.Volume, mix.Pan, response: 9, pitch: mix.Pitch);
    }

    private void UpdateCleanerEngine(double elapsed)
    {
        var mix = (Volume: 0f, CleanerEngine.Pan, Pitch: 0.74f);
        if (m_title == null && !Ended && !InTransit)
        {
            foreach (var robot in Devices.Robots)
            {
                var sound = robot.EngineAt(this);
                if (sound.Volume > mix.Volume) mix = sound;
            }
        }
        CleanerEngine.Update(elapsed, mix.Volume, mix.Pan, response: 8, pitch: mix.Pitch);
    }

    private void UpdateFieldHum(double elapsed)
    {
        const int reach = 380;
        double nearest = reach * reach;
        float pan = FieldHum.Pan;
        foreach (var field in Devices.Fields)
        {
            if (!field.Active) continue;
            double dx = field.X - X, dy = (field.CentreY - (Y - 30)) * 2;
            double distanceSquared = dx * dx + dy * dy;
            if (distanceSquared >= nearest) continue;
            nearest = distanceSquared;
            pan = (float)Math.Clamp((field.X - Camera) / Width, 0, 1);
        }
        float gain = 1 - (float)nearest / (reach * reach);
        FieldHum.Update(elapsed, 0.28f * gain * gain, pan);
    }

    private bool Held(Key key) => m_pad.Contains(key) || (m_keys.Contains(key) && !m_codeKeys.Contains(key));

    private void Step()
    {
        if (Revival != null)
        {
            Revival.Advance();
            if (Revival.Rebuilding) return;
            if (Revival.Finished) Revival = null;
        }
        if (Transfer != null)
        {
            Transfer.Advance(this);
            if (Transfer.Finished)
            {
                var completed = Transfer;
                Transfer = null;
                if (completed.IsExit)
                {
                    if (Training)
                    {
                        OpenMenu();
                        m_title.Menu.Message = "TRAINING COMPLETE";
                        return;
                    }
                    m_report = new LevelReport(this, Tick - completed.Age + 1);
                    m_report.Capture(m_view.Draw(this));
                    return;
                }
            }
        }
        if (AutoPlaying && !Ended && !InTransit)
        {
            m_auto.Update(this);
            if (m_auto.Jump) m_jump = 7;
            m_useRequested = m_auto.Use;
            m_fireRequested = m_auto.Fire;
            PointerTarget = m_auto.Aim;
        }
        Tick++;
        Tracks.Update(Tick);
        if (Hit > 0) Hit--;
        Dust.RemoveAll(m_dustExpired);
        Smoke.RemoveAll(m_smokeExpired);
        bool use = m_useRequested && Death == null && !InTransit;
        var station = use && !AutoPlaying && Grounded && (Training || m_savePath != null) ? Devices.StationAt(X, Y) : null;
        m_useRequested = false;
        if (Devices.Update(Tick, X, Y, use, Ants)) Play("relay", 0.73f);
        Devices.Terrain.Update(this);
        foreach (var light in Devices.Dimmers) light.Update(this);
        foreach (var field in Devices.Fields) field.Update(this);
        Devices.Fragments.RemoveAll(m_updateFragment);
        foreach (var rock in Devices.Rocks) rock.Update(this);
        if (Death != null)
        {
            foreach (var lift in Devices.Lifts) lift.Move(this, false);
            Death.Update(this);
        }
        else if (InTransit)
        {
            // Keep the room running, but don't queue actions while the player is in pieces.
            m_jump = 0;
        }
        else if (use && UsePortal()) return;
        else UpdatePlayer(use);
        UpdateWorld();
        m_view.Hud.Update(this);
        if (station != null && !Ended) Save(station);
    }

    private void UpdatePlayer(bool use)
    {
        int move = m_auto?.Move ?? ((Held(Key.Right) || Held(Key.D) ? 1 : 0) - (Held(Key.Left) || Held(Key.A) ? 1 : 0));
        if (move != 0) Facing = move;
        m_speed += Math.Clamp(move * RunSpeed - m_speed, -0.64, 0.64);
        if (SpeedActive)
        {
            // Two positions per original 15 Hz frame, sampled from our 60 Hz movement.
            for (int i = m_trail.Length - 1; i > 0; i--) m_trail[i] = m_trail[i - 1];
            m_trail[0] = ((int)X, (int)Y);
            m_speedTicks = Math.Min(m_speedTicks + 1, m_trail.Length);
        }
        else m_speedTicks = 0;
        int oldX = (int)X, oldY = (int)Y;
        MovePlayer(use, move);
        if (Strands.Count > 0)
        {
            var wake = new SteamWake((int)X, (int)Y - 26, (int)X - oldX, (int)Y - oldY, false);
            foreach (var strand in Strands) strand.Stir(wake);
        }
        foreach (var field in Devices.Fields)
        {
            if (field.Push(X, Y) is not { } target || !Fits(target, (int)Y)) continue;
            X = target;
            m_speed = 0;
        }

        double targetX = Math.Clamp(X - StandardWidth / 2, 0, Map.Width - StandardWidth);
        double targetY = Math.Clamp(Y - Height * 0.57, 0, Map.Height - Height);
        CombatLeft += (targetX - CombatLeft) * 0.095;
        CameraY += (targetY - CameraY) * 0.14;
    }

    private void Stir(SteamWake wake)
    {
        if (wake.Dx == 0 && wake.Dy == 0) return;
        m_view.StirSteam(wake);
        foreach (var strand in Strands) strand.Stir(wake);
    }

    private void UpdateWorld()
    {
        double travel = SpeedActive ? m_speed * 2 : m_speed;
        Sparks.RemoveAll(m_sparksExpired);
        foreach (var burst in Sparks) burst.Update(Devices);
        for (int i = EnemyShots.Count - 1; i >= 0; i--)
        {
            var shot = EnemyShots[i];
            int x = shot.X, y = shot.Y;
            if (!shot.Move(this)) EnemyShots.RemoveAt(i);
            Stir(new SteamWake(shot.X, shot.Y, shot.X - x, shot.Y - y, Projectile: true));
        }
        foreach (var ant in Ants)
        {
            int x = ant.X, y = ant.Y;
            ant.Pod?.Update(this, travel);
            ant.Update(this);
            if (ant.Active)
                Stir(new SteamWake(ant.X, ant.CentreY, ant.X - x, ant.Y - y, Projectile: false));
        }
        foreach (var robot in Devices.Robots) robot.Update(this);
        if (!Ended) UpdateTurrets();
        Armour.RemoveAll(m_updateArmour);
        Debris.RemoveAll(m_updateDebris);
        foreach (var pickup in Devices.Pickups) pickup.Update(this);
        UpdateShots();
        if (!Ended)
            foreach (var crack in Devices.Cracks) crack.Update(this);
        GutStrand.UpdateAll(Strands, Devices, (int)Camera, (int)CameraY);
        m_view.UpdateSteam(this, (float)travel);
        if (Death != null || InTransit) return;
        foreach (var robot in Devices.Robots)
        {
            if (robot.RollerHits(X, Y))
            {
                HurtPlayer(5);
                if (Death != null) return;
            }
            if (!robot.Active || Math.Abs(Y - robot.Y) > 52 || Math.Abs(X - robot.BodyX) > robot.Reach) continue;
            int away = X < robot.BodyX ? -1 : 1;
            if (Fits((int)X + away * 5, (int)Y)) X += away * 5;
        }
        UpdateLavaDamage();
        if (Death != null) return;
        foreach (var ant in Ants)
        {
            if (!ant.Active || ant.Burning || Hit > 0 || Math.Abs(X - ant.X) >= 40) continue;
            int y = ant.CentreY;
            double dx = X - ant.X, dy = Y - 24 - y;
            if (dx * dx + dy * dy < 40 * 40 && ClearPath(ant.X, y, (int)X, (int)Y - 24))
                HurtPlayer();
        }
        if (Death != null) return;
        foreach (var pickup in Devices.Pickups)
        {
            if (pickup.IsHeart && Health == MaxHealth) continue;
            if (!pickup.TryCollect(this)) continue;
            if (pickup.IsHeart)
            {
                Health = Math.Min(MaxHealth, Health + pickup.Amount);
                if (Health == MaxHealth) m_halfDamage = 0;
            }
            else if (pickup.Kind == PickupKind.Speed) HasSpeed = true;
            else Weapons.Collect(pickup.Kind, pickup.Amount, !AutoPlaying);
        }
        if (Health < MaxHealth && (Walking || !Grounded || Tick % 3 == 0))
            Smoke.Add(SmokePuff.Emit(X - Facing * 10, Y - 38, Tick, (MaxHealth - Health) / 25.0));
        if (LowHealth && Hit == 0 && Tick >= m_nextSpark)
        {
            int x = (int)X - Facing * 10, y = (int)Y - 39;
            Sparks.Add(new SparkBurst(x, y, Tick, electrical: true));
            if (Tick >= m_nextFault)
            {
                Play("fault" + m_fault++ % 3, 0.33f, x);
                m_nextFault = Tick + 120 + (int)(ParticleNoise.RandomUnit(Tick + 1) * 90);
            }
            m_nextSpark = Tick + 32 + (int)(ParticleNoise.RandomUnit(Tick) * 68);
        }
    }

    private void UpdateLavaDamage()
    {
        // Adjacent tiles form one pool. Only leaving the lava resets the timer.
        foreach (var lava in Devices.Lava)
        {
            if (Math.Abs(X - lava.X) >= 32 || Y < lava.Y - 24 || Y > lava.Y + 50) continue;
            if (Tick >= m_nextLavaHit && Hit == 0 && Revival == null)
            {
                HurtPlayer(6);
                m_nextLavaHit = Tick + 80;
            }
            return;
        }
        m_nextLavaHit = 0;
    }

    private void UpdateTurrets()
    {
        // Mix overlapping reports so a whole bank doesn't drown out the player.
        int count = 0, totalX = 0;
        foreach (var gun in Devices.Turrets)
        {
            if (gun.Update(this) is not { } shot) continue;
            EnemyShots.Add(shot);
        }
        // Hear nearby muzzles immediately. For more distant guns, wait until
        // their round reaches the edge of the view, even after a camera move.
        foreach (var shot in EnemyShots)
        {
            if (!shot.ReportDue(this)) continue;
            totalX += shot.X;
            count++;
        }
        if (count == 0 || Tick < m_nextTurretSound) return;
        // Give isolated blasts full weight, easing back as reports overlap.
        float volume = m_nextTurretSound == 0 ? 0.79f : Math.Min(0.79f, 0.46f + (Tick - m_nextTurretSound) * 0.0275f);
        Play("turretshot", volume, totalX / count, voice: m_turretVoice);
        m_turretVoice = (m_turretVoice + 1) % TurretVoices;
        m_nextTurretSound = Tick + 4;
    }

    public int ShotDelay(int ticks) => Difficulty == Difficulty.Hard ? Math.Max(1, ticks * 3 / 4) : ticks;

    public void HurtPlayer(int damage = 25, DeathKind kind = DeathKind.Normal)
    {
        if (m_invincible || Hit > 0 || Ended || InTransit || Revival != null) return;
        // Carry half a hit point so two 5 HP shots cost exactly 5, 10 or 15 HP.
        int halves = damage * (Difficulty switch { Difficulty.Easy => 1, Difficulty.Hard => 3, _ => 2 }) + m_halfDamage;
        m_halfDamage = halves % 2;
        Health = Math.Max(0, Health - halves / 2);
        if (Health == 0)
        {
            m_speed = 0;
            ClearInput();
            Death = new PlayerDeath(this, kind);
            return;
        }
        Hit = HitTicks;
        Sparks.Add(new SparkBurst((int)X, (int)Y - 32, Tick));
        Play("impact");
    }

    public void ShakeCocoons(int x, int y, float strength)
    {
        foreach (var ant in Ants) ant.Pod?.Blast(this, x, y, strength);
    }

    public bool ClearPath(int x, int y, int targetX, int targetY)
    {
        int dx = targetX - x, dy = targetY - y;
        int steps = Math.Max(Math.Abs(dx), Math.Abs(dy));
        for (int i = 1; i <= steps; i++)
        {
            int px = x + dx * i / steps, py = y + dy * i / steps;
            if (Map.Solid(px, py) || Devices.StopsShot(px, py)) return false;
        }
        return true;
    }

    public bool TryFireAntShot(Ant ant)
    {
        int x = ant.MuzzleX, y = ant.MuzzleY;
        int targetX = (int)(X + m_speed * 8), targetY = (int)(Y - 30 + m_rise * 2);
        if ((targetX - x) * ant.Facing <= 0 || !ClearPath(ant.X, y, x, y) ||
            !ClearPath(x, y, targetX, targetY)) return false;
        EnemyShots.Add(new EnemyShot(x, y, targetX, targetY));
        // Separate voices so a player shot on the same tick can't cut this one off.
        Play("antshot", 0.64f, x, ant);
        return true;
    }

    private void UpdateShots()
    {
        bool fire = m_fireRequested || m_pad.Contains(Key.LeftCtrl) || m_mouseDown;
        m_fireRequested = false;
        foreach (var field in Fires) field.Update();
        Fires.RemoveAll(field => !field.Active);
        int existing = Shots.Count;
        Weapons.Update(this, fire && !Climbing);
        for (int i = Explosives.Count - 1; i >= 0; i--)
        {
            var shot = Explosives[i];
            int x = shot.X, y = shot.Y;
            if (!shot.Move(this)) Explosives.RemoveAt(i);
            else Stir(new SteamWake(shot.X, shot.Y, shot.X - x, shot.Y - y, Projectile: true));
        }

        for (int i = Shots.Count - 1; i >= 0; i--)
        {
            var bolt = Shots[i];
            int x = bolt.X, y = bolt.Y;
            bool moving = bolt.Move(this, out var enemy);
            if (i >= existing)
                Flash = (bolt.X, bolt.Y, Tick);
            else
                Stir(new SteamWake(bolt.X, bolt.Y, bolt.X - x, bolt.Y - y, Projectile: true));
            if (moving) continue;
            Shots.RemoveAt(i);
            if (bolt.Expired) continue;
            if (enemy == null)
                ProjectileEffects.Impact(this, bolt.X, bolt.Y, bolt.ImpactNormal);
            else
            {
                enemy.Damage(this, PlasmaBolt.Damage, bolt.X, bolt.DirectionX);
                Sparks.Add(new SparkBurst(bolt.X, bolt.Y, Tick, bolt.ImpactNormal, organic: true));
            }
            Play("impact", enemy == null ? 0.29f : 0.75f, ant: enemy);
        }
    }

    private void Place(MapObject point)
    {
        Climbing = false;
        X = point.X;
        Y = point.Y - (point.Kind == "TELE2" ? Teleport.PadHeight : 0);
        // The third start marker leaves the helmet inside the low ceiling.
        // Slide down into the room before trying to step out of the floor.
        if (!Map.Fits((int)X, (int)Y) && !Map.Solid((int)X, (int)Y))
            Y = Map.FloorBelow((int)X, (int)Y);
        while (Y > 0 && !Map.Fits((int)X, (int)Y)) Y--;
        CombatLeft = Math.Clamp(X - StandardWidth / 2, 0, Map.Width - StandardWidth);
        CameraY = Math.Clamp(Y - Height * 0.57, 0, Map.Height - Height);
        Grounded = false;
        m_lastLanding = -12;
        LandingSpeed = 0;
        Dust.Clear();
        m_speed = m_rise = 0;
        m_runDistance = 0;
        m_speedTicks = 0;
        m_view.UpdateSteam(this, 0, reset: true);
        m_jump = m_grace = 0;
    }

    private bool UsePortal()
    {
        bool Near(MapObject obj) => Math.Abs(X - obj.X) < 45 && Math.Abs(Y - obj.Y) < 58;
        var portal = Near(Devices.Exit) ? Devices.Exit : Devices.Portals.FirstOrDefault(Near);
        if (portal == null) return false;
        Transfer = new Teleport(this, portal);
        m_speed = m_rise = 0;
        Play("charge", 0.65f, portal.X);
        return true;
    }

    internal void Arrive(MapObject destination)
    {
        Explosives.Clear();
        Fires.Clear();
        Shots.Clear();
        EnemyShots.Clear();
        Place(destination);
        // The pad and door anchors can sit a few pixels above the tread.
        while (Y < destination.Y + 10 && Fits((int)X, (int)Y + 1)) Y++;
        Grounded = !Fits((int)X, (int)Y + 1);
        Transfers++;
    }

    private bool Fits(int x, int feet) => Map.Fits(x, feet) && !Devices.Blocks(x, feet);

    private void KickUpDust(int x, int y, float speed)
    {
        if (speed <= 3) return;
        foreach (var patch in WetFloor.Patches)
            if (patch.Contains(x, y)) return;
        Dust.Add(new LandingDust(x, y + BootInset, Tick, (speed - 3) / 11));
    }

    public void AntFootfall(Ant ant, int y, bool ceiling)
    {
        int x = ant.X;
        double dx = X - x, dy = Y - 28 - y;
        double distance = Math.Sqrt(dx * dx + dy * dy);
        if (distance >= 400 || Math.Abs(y - CameraY - Height / 2) > Height / 2) return;
        float gain = (ceiling ? 0.28f : 0.24f) * (float)(1 - distance * distance / (400 * 400));
        Play((ceiling ? "crawl" : "scuttle") + (m_antStep++ % 4), gain, x, ant);
    }

    public void AntLanded(Ant ant, float speed)
    {
        int x = ant.X, y = ant.Y;
        if (speed <= 3 || x < Camera - 48 || x > Camera + Width + 48 ||
            y < CameraY || y > CameraY + Height + 48) return;
        KickUpDust(x, y, speed);
        Play("antland" + (m_antLanding++ % 5), 0.04f * speed, x, ant);
    }

    internal void MoveWithRock(FallingRock rock, int delta)
    {
        if (delta == 0 || Ended || InTransit || Math.Abs(X - rock.X) >= 44) return;
        if (Grounded && (int)Y == rock.Top - delta && Fits((int)X, rock.Top))
            Y = rock.Top;
        else if (rock.Blocks((int)X, (int)Y))
        {
            HurtPlayer();
            int side = X < rock.X ? -44 : 44;
            if (Fits(rock.X + side, (int)Y)) X = rock.X + side;
            else if (Fits(rock.X - side, (int)Y)) X = rock.X - side;
        }
    }

    private bool Climb(int move)
    {
        int vertical = m_auto?.Vertical ?? ((Held(Key.Down) || Held(Key.S) ? 1 : 0) - (Held(Key.Up) || Held(Key.W) ? 1 : 0));
        if (Climbing || vertical != 0 && move == 0)
        {
            foreach (var (ladder, end) in Devices.Ladders)
            {
                if (X < ladder.X - 6 || X > end.X + 6 || Y < ladder.Y - 20 || Y > end.Y + 22) continue;
                int centre = (ladder.X + end.X) / 2;
                int top = ladder.Y;
                // A ladder can pass through a solid tread. Leave it only when
                // both feet and the entire standing pose have cleared that tread.
                while (top > ladder.Y - 70 && !Map.Fits(centre, top)) top--;
                while (top < ladder.Y + 16 && Fits(centre, top + 1)) top++;
                if (top == ladder.Y + 16) top = ladder.Y;
                if (vertical < 0 && Y <= top || vertical > 0 && Y >= end.Y ||
                    vertical == 0 && (Y < top || Y > end.Y)) continue;
                if (move != 0 && Fits((int)X, (int)Y)) break;
                int next = Math.Clamp((int)Y + vertical * 3, top, end.Y);
                // Climb through the hatch from underneath, but stand on its lid
                // until the switch above the ladder releases it.
                if (vertical > 0 && Devices.Blocks(centre, next)) break;
                X = centre;
                Y = next;
                Grounded = false;
                m_speed = m_rise = 0;
                m_jump = m_grace = 0;
                Climbing = next > top && next < end.Y;
                return true;
            }
        }
        Climbing = false;
        return false;
    }

    private void MovePlayer(bool use, int move)
    {
        double previousY = Y;
        foreach (var lift in Devices.Lifts)
        {
            bool riding = Grounded && lift.Under(X, Y);
            if (riding && use)
            {
                X = lift.X;
                m_speed = 0;
            }
            lift.Move(this, riding && use);
            if (riding && lift.DeltaY != 0 && Fits((int)X, (int)Y + lift.DeltaY))
            {
                Y += lift.DeltaY;
                // Hold a direction to walk off at the next stop, or jump off early.
                if (m_jump == 0) m_speed = 0;
            }
        }

        if (Climb(move)) return;
        if (Devices.SpringAt(X, Y) is { } spring)
        {
            m_rise = Math.Min(0, m_rise) + spring.JumpY * 0.5;
            m_jump = m_grace = 0;
            Grounded = false;
            Play("grate2", 0.65f, X);
        }
        // A jet pushes the suit in addition to the player's own movement.
        foreach (var pusher in Devices.Pushers)
        {
            if (!Devices.Blowing(pusher)) continue;
            var jet = Get("push1");
            if (X < pusher.X - jet.Anchor - 8 || X > pusher.X - jet.Anchor + jet.Width + 8 ||
                Y < pusher.Y - jet.Height || Y > pusher.Y + 54) continue;
            // Feather the flow where only the top of the helmet catches it.
            // Full thrust here can repeatedly shove the boots back onto a ledge.
            double overlap = Math.Min(1, (pusher.Y + 54 - Y) / 16);
            double pushed = X + pusher.Direction * pusher.State * 0.5 * overlap;
            if (Fits((int)pushed, (int)Y)) X = pushed;
        }

        // Sprint in two short horizontal steps so ramps and walls still catch
        // the boots. Gravity, jump buffering and landing run once per tick.
        double previousX = X;
        MoveHorizontal();
        if (SpeedActive) MoveHorizontal();
        MoveVertical(previousX, previousY);
    }

    private void MoveHorizontal()
    {
        int nextX = (int)(X + m_speed);
        int feet = (int)Y;
        // Leave room for the extended arm against a wall without widening
        // the player's footprint when landing or walking off a ledge.
        if (Devices.Terrain.Contains(nextX + Math.Sign(m_speed) * 34, feet - 32))
        {
            m_speed = 0;
            nextX = (int)X;
        }
        // Follow a ramp up or down without treating a drop into a shaft as a step.
        int step = 0;
        while (step < (Grounded ? 6 : 0) && !Fits(nextX, feet - step)) step++;
        if (Fits(nextX, feet - step))
        {
            X += m_speed;
            Y -= step;
            // The first upward step is smaller than the ramp tolerance. Keep the
            // rider on the deck instead of snapping back to the floor below it.
            if (Grounded && Devices.LiftUnder(X, Y) == null)
            {
                int drop = 0;
                while (drop <= 6 && Fits(nextX, feet - step + drop + 1)) drop++;
                if (drop <= 6) Y += drop;
            }
        }
        else m_speed = 0;
    }

    private void MoveVertical(double previousX, double previousY)
    {
        if (Grounded) m_grace = 6;
        if (m_jump > 0 && m_grace > 0)
        {
            m_jump = m_grace = 0;
            m_rise = SpeedActive ? -10.3 * 4 / 3 : -10.3;
        }
        if (m_grace > 0) m_grace--;
        if (m_jump > 0) m_jump--;
        m_rise = Math.Min(14, m_rise + 0.44);

        // Sweep the feet through every crossed row so fast falls cannot skip a slope.
        float fallSpeed = (float)m_rise;
        double target = Y + m_rise;
        bool landed = false, onLift = false;
        int direction = Math.Sign(m_rise);
        for (int row = (int)Y; direction * (target - row) > 0; row += direction)
        {
            if (Fits((int)X, row + direction)) continue;
            landed = direction > 0;
            target = row;
            m_rise = 0;
            break;
        }
        // Compare both positions at each end of the tick. A rising deck can
        // pass the boots even before the player starts falling.
        foreach (var lift in Devices.Lifts)
        {
            int delta = lift.DeltaY;
            // The last short lift is 120 pixels above its pit. At the apex
            // of a normal jump the boot inset just overlaps its front lip.
            bool atLip = Level.Number >= 2 && m_rise is >= 0 and < 1 && previousY <= lift.Y + BootInset;
            if (!lift.Over(X) || (previousY > lift.Y - delta && !atLip) ||
                target < lift.Y || !Fits((int)X, lift.Y)) continue;
            target = lift.Y;
            fallSpeed = Math.Clamp(fallSpeed - delta, 0, 14);
            landed = onLift = true;
            m_rise = 0;
            break;
        }
        // Jump through a raised pad and land on its glowing disc. Recessed
        // pads already have a walkable floor covering their base.
        foreach (var pad in Devices.Portals)
        {
            if (pad.Kind != "TELE2" || Math.Abs(X - pad.X) > Get("pad").Width / 2) continue;
            int surface = pad.Y - Teleport.PadHeight;
            if (previousY > surface || target < surface || Map.Solid(pad.X, pad.Y)) continue;
            target = surface;
            landed = true;
            m_rise = 0;
        }
        foreach (var stepTile in Devices.Steps)
        {
            int surface = stepTile.Y + 2 - Get("step").Height;
            if (!Devices.Enabled(Map.Linked(stepTile)) || Math.Abs(X - stepTile.X) > 30 ||
                previousY > surface || target < surface) continue;
            target = surface;
            landed = true;
            m_rise = 0;
        }
        Y = target;
        if (landed)
        {
            bool footfall = false;
            if (!Grounded)
            {
                m_lastLanding = Tick;
                LandingSpeed = fallSpeed;
                KickUpDust((int)X, (int)Y, fallSpeed);
                m_runDistance = FrameTravel / 2;
            }
            else if (!Walking)
                m_runDistance = FrameTravel; // Start the next run with a foot under the hips.
            else
            {
                int previous = m_runDistance;
                int travel = Math.Abs((int)X - (int)previousX);
                m_runDistance = (previous + travel) % (StepTravel * 2);
                footfall = m_runDistance / StepTravel != previous / StepTravel;
            }
            if (footfall || (!Grounded && fallSpeed > 1))
            {
                // Bottom row of the planted boot in the two 4wlk poses and 4fst.
                if (!onLift)
                {
                    bool moving = Math.Abs(m_speed) > 0.3;
                    int facing = moving ? Math.Sign(m_speed) : Facing;
                    int toe = RunFrame == 0 && moving ? 12 : 6;
                    if (SpeedActive && moving) toe = 10;
                    int boot = (int)X + facing * toe + (footfall ? BootOffset : 0);
                    Tracks.Step(this, boot, (int)Y, facing);
                }
                float volume = Grounded ? 0.29f : 0.36f + 0.045f * fallSpeed;
                Play((onLift ? "grate" : "concrete") + (m_footfall++ % 3), volume);
            }
        }
        Grounded = landed;
    }

    public void CopyFrame(Span<int> destination)
    {
        using var scope = new MapScope(this);
        if (m_title != null) m_title.Draw(destination);
        else if (Won) m_report.Draw().CopyTo(destination);
        else
        {
            m_view.Draw(this).CopyTo(destination);
            m_melt?.Draw(destination);
        }
        m_quit?.Draw(destination);
    }
    public void Dispose()
    {
        FieldHum.Dispose();
        FanWhirr.Dispose();
        CleanerEngine.Dispose();
        Breathing.Dispose();
        SpeedMotor.Dispose();
        m_audio?.Dispose();
    }
}
