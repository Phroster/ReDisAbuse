using DTC.Core.Gaming;
using System.Numerics;
using System.Runtime.InteropServices;

namespace Disabuse;

/// <summary>
/// Exercise the loaded map using the same controls as the player.
/// </summary>
internal static class PlayCheck
{
    public static void Run(string path, bool autoPlay, Cheats cheats, LevelMap startLevel)
    {
        CheckMirroredCrop();
        CheckDifficulty();
        CheckTraining();
        CheckStrandLifetime();
        CheckArmour();
        CheckAntVoices();
        CheckWeaponSounds();
        // Use the same ambush order for repeatable traversals and captures.
        using var game = new Factory(false, seed: 0, autoPlay: autoPlay, cheats: cheats,
            startLevel: autoPlay ? startLevel ?? FactoryArt.Campaign : FactoryArt.Campaign);
        int initialAmmo = cheats.FullAmmo ? Weapons.Capacity : 0;
        bool stream = path != null && Environment.GetCommandLineArgs().Contains("--stream");
        using var output = path == null ? null : stream ? Console.OpenStandardOutput() : File.Create(path);
        string size = $"{Factory.Width * 2} {Factory.Height * 2}";
        if (stream)
        {
            // The encoder reads one size line followed by raw BGRA frames.
            Console.WriteLine(size);
            Console.SetOut(Console.Error);
        }
        else if (output != null) File.WriteAllText(path + ".size", size);
        var frame = new int[Factory.Width * Factory.Height];
        using var cues = path == null ? null : File.CreateText(path + ".cues");
        bool sawStrands = false;
        int lastSquelch = -60;
        int shots = 0, firebombs = 0, fields = 0, recordingTick = 0;
        game.SoundPlayed += (name, pan, volume, pitch) =>
        {
            if (name.StartsWith("squelch", StringComparison.Ordinal))
            {
                if (recordingTick - lastSquelch < 7)
                    throw new InvalidOperationException("Unexpected squelch audio.");
                lastSquelch = recordingTick;
            }
            if (name is "discharge" or "grenade" or "launch" or "firebomb") shots++;
            if (name == "firebomb") firebombs++;
            cues?.WriteLine(FormattableString.Invariant($"{recordingTick} {name} {pan} {volume} {pitch}"));
        };
        var crt = new CrtMask(Factory.Width, Factory.Height, Factory.Width * 2, Factory.Height * 2,
            crtAtDoubleScale: true, thinScanlineCount: Factory.ScanlineCount);
        var filtered = new int[frame.Length * 4];

        void Tap(Key key)
        {
            game.SetKey(key, true);
            game.SetKey(key, false);
        }

        void Advance()
        {
            recordingTick++;
            game.Update(1.0 / 60);
            if (!sawStrands && game.Strands.Count > 0)
            {
                sawStrands = true;
                if (output == null) game.CopyFrame(frame);
            }
            if (game.FieldHum.Volume > 0)
                cues?.WriteLine(FormattableString.Invariant($"{recordingTick} field {game.FieldHum.Pan} {game.FieldHum.Volume}"));
            if (game.FanWhirr.Volume > 0)
                cues?.WriteLine(FormattableString.Invariant($"{recordingTick} fan {game.FanWhirr.Pan} {game.FanWhirr.Volume} {game.FanWhirr.Pitch}"));
            if (game.CleanerEngine.Volume > 0)
                cues?.WriteLine(FormattableString.Invariant($"{recordingTick} cleaner {game.CleanerEngine.Pan} {game.CleanerEngine.Volume} {game.CleanerEngine.Pitch}"));
            if (game.Breathing.Volume > 0)
                cues?.WriteLine(FormattableString.Invariant($"{recordingTick} breath {game.Breathing.Pan} {game.Breathing.Volume}"));
            if (game.SpeedMotor.Volume > 0)
                cues?.WriteLine(FormattableString.Invariant($"{recordingTick} speed {game.SpeedMotor.Pan} {game.SpeedMotor.Volume} {game.SpeedMotor.Pitch}"));
            if (fields < game.Devices.Fields.Length)
                fields = Math.Max(fields, game.Devices.Fields.Count(f => f.Active));
            // A ladder can pass through a solid tread.
            if ((!game.Climbing && !game.Level.Fits((int)game.X, (int)game.Y)) ||
                game.X < game.Camera || game.X - game.Camera >= Factory.Width ||
                game.Y - game.CameraY is < 48 or >= Factory.Height)
                throw new InvalidOperationException($"Player outside the playable area on tick {game.Tick}.");
            if (output != null && (stream || recordingTick % 2 == 0))
            {
                game.CopyFrame(frame);
                crt.Draw(frame, filtered);
                output.Write(MemoryMarshal.AsBytes(filtered.AsSpan()));
            }
        }

        void PlayToExit()
        {
            for (int i = 0; i < 240 * 60 && !game.Ended; i++) Advance();
        }

        void FinishReport()
        {
            for (int i = 0; i < 15 * 60 && (game.Won || game.Melting); i++) Advance();
        }

        if (game.Level == FactoryArt.Campaign)
        {
            if (autoPlay)
            {
                // Let the same controller as the live demo handle combat and movement.
                PlayToExit();
            }
            else
                CheckRoute(game, Tap, Advance, initialAmmo);

            if (!game.Won || game.Transfers != (autoPlay ? 5 : 3))
                throw new InvalidOperationException($"Did not reach the exit. Tick {game.Tick} at {game.X:F0},{game.Y:F0}.");
            if (fields != 3 || game.Devices.Rocks.Count(r => r.Released) != 5)
                throw new InvalidOperationException("Expected three force fields and five falling boulders on the route.");
            if (autoPlay && (game.Devices.Dimmers.Count(l => l.Triggered) != 3 ||
                             game.Devices.Dimmers.Count(l => l.Current != null) != 2))
                throw new InvalidOperationException("Expected the starting lamp off and both hidden lights on.");
            if (autoPlay)
            {
                if (game.Devices.Pickups.Any(p => !p.Collected && p.Kind is PickupKind.Grenades or PickupKind.Rockets or PickupKind.Firebombs))
                    throw new InvalidOperationException("Autoplay missed a special weapon pack on the secret room route.");
                if (!sawStrands || lastSquelch < 0)
                    throw new InvalidOperationException("Missing strands or squelch audio.");
                if (firebombs == 0) throw new InvalidOperationException("Autoplay never used a firebomb.");
                Console.WriteLine($"Autoplay cleared Level 1 in {game.Tick} ticks with {game.Health} health, " +
                                  $"{game.Grenades} grenades, {game.Rockets} rockets and {game.Firebombs} firebombs left. Fired {shots} shots.");
            }
            if (cheats.Speed && !game.HasSpeed)
                throw new InvalidOperationException("Missed the speed pickup on the first ramp.");
            if (cheats.Invincible && game.Health != Factory.MaxHealth)
                throw new InvalidOperationException("Lost health with IDDQD enabled.");
            var loadout = game.Weapons;
            if (!autoPlay && path == null)
            {
                game.SetGamepadKey(Key.Enter, true);
                game.SetGamepadKey(Key.Enter, false);
                Advance();
                if (!game.Melting || game.Level != FactoryArt.LevelTwo)
                    throw new InvalidOperationException("Gamepad confirm didn't advance the score report.");
            }
            FinishReport();
            if (game.AutoPlaying != autoPlay || game.Level != FactoryArt.LevelTwo || game.Melting)
                throw new InvalidOperationException("Level 1 did not lead into Level 2.");
            if (game.Weapons != loadout || game.Devices.Pickups.Count(p => p.Kind == PickupKind.Speed) != 1)
                throw new InvalidOperationException("Level 2 lost the loadout or duplicated the speed pickup.");
        }

        if (autoPlay && game.Level == FactoryArt.LevelTwo)
        {
            PlayToExit();
            if (!game.Won || game.Transfers != 4)
                throw new InvalidOperationException($"Level 2 ended at {game.X:F0},{game.Y:F0} with {game.Health} HP on tick {game.Tick}.");
            Console.WriteLine($"Autoplay cleared Level 2 in {game.Tick} ticks with {game.Health} health and {game.Transfers} transfers.");
            var loadout = game.Weapons;
            FinishReport();
            if (game.Level != FactoryArt.LevelThree || game.Weapons != loadout || game.Melting || !game.AutoPlaying)
                throw new InvalidOperationException("Level 2 did not carry the weapons into Level 3.");
        }
        if (autoPlay)
        {
            PlayToExit();
            if (!game.Won || game.Transfers != 3 || game.Devices.Secrets() != (2, 2))
                throw new InvalidOperationException($"Level 3 ended at {game.X:F0},{game.Y:F0} with {game.Health} HP and secrets {game.Devices.Secrets()} on tick {game.Tick}.");
            Console.WriteLine($"Autoplay cleared Level 3 in {game.Tick} ticks with {game.Health} health and {game.Transfers} transfers.");
            FinishReport();
        }
        else
        {
            // Climb through the first tread and check that both directions work.
            double landing = game.Y;
            game.SetKey(Key.Up, true);
            for (int i = 0; i < 96; i++) game.Update(1.0 / 60);
            game.SetKey(Key.Up, false);
            if (!game.Grounded || game.Y > landing - 200)
                throw new InvalidOperationException("Blocked at the top of the opening ladder.");
            game.CopyFrame(frame);
            game.SetKey(Key.Down, true);
            for (int i = 0; i < 96; i++) game.Update(1.0 / 60);
            game.SetKey(Key.Down, false);
            if (!game.Grounded || Math.Abs(game.Y - landing) > 5)
                throw new InvalidOperationException("Could not climb back to the first save station.");
            Tap(Key.Escape);
            Tap(Key.Y);
            if (!game.OnTitle) throw new InvalidOperationException("Quit did not return to the title.");
        }
        if (stream) File.WriteAllText(path + ".frames", recordingTick.ToString());
        if (game.Ended || game.Melting || !game.AutoPlaying || game.Level != FactoryArt.Campaign)
            throw new InvalidOperationException("The level report did not return to the demo.");
        if (autoPlay) Tap(Key.R);
        if (!game.OnTitle) throw new InvalidOperationException("Demo did not return to the menu.");
        Tap(Key.Enter);
        if (game.AutoPlaying || game.Ended || game.HasSpeed || game.Transfers != 0 || game.Health != Factory.MaxHealth || game.Ammo != initialAmmo ||
            game.Grenades != initialAmmo || game.Rockets != initialAmmo || game.Firebombs != initialAmmo ||
            game.Strands.Count != 0 || game.Smoke.Count != 0 || game.EnemyShots.Count != 0 || game.Devices.Turrets.Any(gun => gun.Active) ||
            game.Devices.Fields.Any(f => f.Active) || game.Devices.Rocks.Any(r => r.Released) ||
            game.Devices.Dimmers.Any(l => l.Triggered))
            throw new InvalidOperationException("Failed to reset the map.");
    }

    private static void CheckWeaponSounds()
    {
        using var game = new Factory(false, seed: 0);
        game.Weapons.Refill();
        game.SetGamepadKey(Key.LeftShift, true);
        game.SetGamepadKey(Key.LeftShift, false);
        if (game.Weapons.Selected != PickupKind.Firebombs) throw new InvalidOperationException("Left bumper didn't cycle back.");
        game.SetGamepadKey(Key.RightShift, true);
        game.SetGamepadKey(Key.RightShift, false);
        if (game.Weapons.Selected != PickupKind.Bullets) throw new InvalidOperationException("Right bumper didn't cycle forward.");
        var sounds = new List<string>();
        game.SoundPlayed += (name, _, _, _) => sounds.Add(name);
        foreach (var kind in Weapons.Slots)
        {
            game.Weapons.Select(kind);
            game.Weapons.Update(game, true);
            while (!game.Weapons.Ready) game.Weapons.Update(game, false);
        }
        if (!sounds.SequenceEqual(["discharge", "grenade", "launch", "firebomb"]))
            throw new InvalidOperationException("Expected a distinct firing sound for each player weapon.");
    }

    private static void CheckAntVoices()
    {
        using var game = new Factory(false, seed: 0);
        var spawn = new MapObject(1, "HIDDEN_ANT", (int)game.X, (int)game.Y, 0, [], Health: 10);
        var random = new Random(42);
        var normal = new Ant(spawn, random);
        var blue = new Ant(spawn with { Variant = 1 }, random);
        var pitches = new List<float>();
        game.SoundPlayed += (_, _, _, pitch) => pitches.Add(pitch);
        game.AntCall(normal);
        game.AntCall(blue);
        if (pitches.Count != 2 || pitches[0] < 0.92f || pitches[1] > 0.81f)
            throw new InvalidOperationException("Expected a distinct, deeper blue ant call.");
        pitches.Clear();
        for (int i = 0; i < 8; i++) game.Play("scuttle0", ant: blue);
        if (pitches.Min() == pitches.Max() || pitches.Any(p => Math.Abs(p / blue.VoicePitch - 1) > 0.031f))
            throw new InvalidOperationException("Ant pitch should vary slightly around its own voice.");
        game.Play("saved");
        if (pitches[^1] != 1) throw new InvalidOperationException("Save confirmation pitch changed.");
    }

    private static void CheckArmour()
    {
        using var game = new Factory(false, seed: 0, startLevel: FactoryArt.LevelTwo);
        using var scope = new FactoryArt.MapScope(game);
        Check(game.Devices.Robots.First(r => !r.IsCleaner && r.Active));
        Check(game.Devices.Robots.First(r => r.IsCleaner && r.Active));

        void Check(FactoryRobot robot)
        {
            int health = robot.Health;
            void Hit(int damage) => robot.Damage(game, damage, robot.X, robot.CentreY, System.Numerics.Vector2.UnitX);

            Hit(1);
            if (game.Armour.Count != 1) throw new InvalidOperationException("Expected one armour chip.");
            Hit((health + 1) / 2 - 1);
            if (game.Armour.Count != 4) throw new InvalidOperationException("Expected two chips and two plates.");
            Hit(health);
            int count = game.Armour.Count;
            Hit(health);
            if (count <= 5 || game.Armour.Count != count) throw new InvalidOperationException("Expected one final burst.");
            for (int i = 0; i < 5 * 60; i++) game.Armour.RemoveAll(shard => !shard.Update(game));
            if (game.Armour.Count != 0) throw new InvalidOperationException("Armour failed to expire.");
        }
    }

    private static void CheckStrandLifetime()
    {
        using var game = new Factory(false, seed: 0);
        var strands = game.Strands;
        void Burst() => GutStrand.Burst(strands, game, (int)game.X, (int)game.Y - 30);
        void Advance(int ticks, int camera)
        {
            for (int i = 0; i < ticks; i++) GutStrand.UpdateAll(strands, game.Devices, camera, 0);
        }

        Burst();
        Advance(25 * 60, 0);
        if (strands.Count != 1) throw new InvalidOperationException("A supported strand expired early.");
        for (int i = 1; i < 24; i++) Burst();
        Advance(3 * 60, 3000);
        if (strands.Count != 24) throw new InvalidOperationException("Expected 24 persistent strand sets.");
        var second = strands[1];
        var third = strands[2];
        Burst();
        Advance(60, 0);
        Burst();
        Advance(59, 3000);
        if (strands.Count != 26) throw new InvalidOperationException("A strand disappeared before its fade finished.");
        Advance(1, 3000);
        if (strands.Count != 25 || strands[0] != second) throw new InvalidOperationException("Oldest strand should fade first.");
        Advance(60, 0);
        if (strands.Count != 24 || strands[0] != third) throw new InvalidOperationException("Overlapping strand fades failed.");
    }

    private static void CheckTraining()
    {
        using var game = new Factory(false, seed: 0, autoPlay: true);
        var pixels = new int[Factory.Width * Factory.Height];
        void Tap(Key key)
        {
            game.SetKey(key, true);
            game.SetKey(key, false);
        }
        void Wait(int ticks)
        {
            for (int i = 0; i < ticks; i++) game.Update(1.0 / 60);
        }
        void RunTo(int x)
        {
            game.SetKey(Key.Right, true);
            for (int i = 0; i < 360 && game.X < x - 8; i++) Wait(1);
            game.SetKey(Key.Right, false);
            Wait(8);
            if (Math.Abs(game.X - x) > 10)
                throw new InvalidOperationException($"Training blocked at {game.X},{game.Y} on the way to {x}.");
            game.CopyFrame(pixels);
        }

        game.ShowTitle();
        Wait(255);
        game.Pointer(100, Factory.Width == Factory.StandardWidth ? 414 : 438, true, false, true);
        if (!game.Training) throw new InvalidOperationException("Training click failed.");
        game.HurtPlayer(200);
        Wait(230);
        if (!game.Training || game.Health != Factory.MaxHealth || game.Death != null)
            throw new InvalidOperationException("Training death did not restart the course.");
        int tick = game.Tick;
        Tap(Key.Escape);
        Wait(30);
        Tap(Key.Enter);
        if (game.Paused || !game.Training || game.Tick != tick)
            throw new InvalidOperationException("Quit prompt should freeze play and default to Resume.");
        Tap(Key.Escape);
        Tap(Key.Right);
        Tap(Key.Enter);
        if (!game.OnTitle || game.Training) throw new InvalidOperationException("Training escape failed.");
        game.SetGamepadKey(Key.Down, true);
        game.SetGamepadKey(Key.Down, false);
        Tap(Key.Right);
        game.CopyFrame(pixels);
        Tap(Key.Enter);
        Tap(Key.F9);
        Tap(Key.R);
        if (!game.Training || game.AutoPlaying || game.CanRestore || game.Difficulty != Difficulty.Hard)
            throw new InvalidOperationException("Training restart changed mode.");
        Wait(5);
        game.CopyFrame(pixels);
        game.Pointer(240, 180, false, false, false);
        foreach (var key in new[] { Key.LeftCtrl, Key.RightCtrl })
        {
            game.SetKey(key, true);
            Wait(2);
            game.SetKey(key, false);
            if (game.Shots.Count != 0 || game.PointerTarget != (240, 180))
                throw new InvalidOperationException("Keyboard Ctrl changed aim or fired.");
        }
        foreach (var button in new[] { Key.Space, Key.Enter })
        {
            Tap(button);
            Wait(3);
            if (!game.Grounded) throw new InvalidOperationException($"Keyboard {button} triggered a jump.");
            game.SetGamepadKey(button, true);
            game.SetGamepadKey(button, false);
            Wait(3);
            if (game.Grounded) throw new InvalidOperationException("Gamepad jump failed.");
            Wait(50);
        }
        game.SetGamepadKey(Key.Right, true);
        game.SetGamepadKey(Key.LeftCtrl, true);
        game.SetGamepadAim(new Vector2(-0.8f, -0.6f));
        Wait(2);
        var pose = new PlayerPose(game);
        var sight = new Vector2(pose.Crosshair.X + (int)game.Camera, pose.Crosshair.Y + (int)game.CameraY) - pose.Tip;
        if (game.Facing != 1 || game.Shots.Count != 1 || game.Shots[0].DirectionX >= 0 ||
            Vector2.Dot(Vector2.Normalize(sight), pose.AimDirection(game)) < 0.999f)
            throw new InvalidOperationException("Running right while aiming and firing up-left failed.");
        game.SetGamepadKey(Key.LeftCtrl, false);
        game.SetGamepadKey(Key.Right, false);
        var bearing = game.StickAim;
        game.SetGamepadAim(Vector2.Normalize(bearing + new Vector2(0, 0.005f)));
        game.SetGamepadAim(Vector2.Zero);
        if (game.StickAim != bearing) throw new InvalidOperationException("Stick noise or release changed aim.");
        RunTo(375);
        Tap(Key.W);
        RunTo(875);
        Tap(Key.Down);
        Wait(24);
        RunTo(1230);
        game.SetKey(Key.Up, true);
        Wait(50);
        game.SetKey(Key.Up, false);
        if (!game.Grounded || game.Y != 214) throw new InvalidOperationException("Training ladder blocked.");
        RunTo(1530);
        foreach (var key in new[] { Key.Down, Key.Up, Key.Down })
        {
            Tap(key);
            Wait(35);
            if (game.Devices.LiftUnder(game.X, game.Y) is not { } lift || lift.AtBottom != (key == Key.Down))
                throw new InvalidOperationException("Training lift lost its rider.");
        }
        RunTo(1710);
        Tap(Key.Down);
        Wait(5);
        if (!game.CanRestore || game.StationMessage != "SAVED")
            throw new InvalidOperationException("Training scanner did not save.");
        RunTo(1900);
        game.HurtPlayer(200);
        Wait(330);
        if (!game.Training || !game.CanRestore || game.X != 1710 || game.Health != Factory.MaxHealth || game.Ammo != 0)
            throw new InvalidOperationException("Training checkpoint did not restore the player and pickups.");
        RunTo(2040);
        int ammo = game.Ammo;
        game.Pointer(Factory.Width / 2 + 200, 304, true, false, true);
        Wait(95);
        game.ReleasePointer();
        if (game.Ammo >= ammo) throw new InvalidOperationException("Mouse fire failed.");
        if (game.Strands.Count != 1 || !game.Ants.Any(a => a.Remains != null))
            throw new InvalidOperationException("The first training ant should leave hanging guts.");
        game.CopyFrame(pixels);
        RunTo(2710);
        Tap(Key.Down);
        Wait(100);
        if (game.Transfers != 1) throw new InvalidOperationException("Training portal failed.");
        RunTo(3400);
        if (game.Rockets == 0) throw new InvalidOperationException("Training rockets missing.");
        game.SetGamepadKey(Key.LeftCtrl, true);
        Wait(100);
        game.SetGamepadKey(Key.LeftCtrl, false);
        if (game.Rockets != 0) throw new InvalidOperationException("Sustained controller fire failed.");
        if (game.Strands.Count < 2 || game.Strands.Count != game.Ants.Count(a => a.Remains != null))
            throw new InvalidOperationException("Expected hanging guts from every training kill.");
        RunTo(4130);
        if (!game.HasSpeed || game.SpeedActive) throw new InvalidOperationException("Training speed pickup failed.");

        (int Ticks, double Height) Jump()
        {
            double before = game.Y, peak = before;
            Tap(Key.W);
            int ticks = 0;
            do
            {
                Wait(1);
                peak = Math.Min(peak, game.Y);
            } while (++ticks < 90 && !game.Grounded);
            if (!game.Grounded) throw new InvalidOperationException("Training jump failed to land.");
            return (ticks, before - peak);
        }

        var normal = Jump();
        double start = game.X;
        Tap(Key.Right);
        Wait(6);
        game.SetKey(Key.Right, true);
        Wait(45);
        if (!game.SpeedActive || game.X - start < 280)
            throw new InvalidOperationException("Double tap failed to start the training sprint.");
        var sprint = Jump();
        // The higher sprint jump clips the training ceiling a couple of ticks early.
        if (normal.Ticks < 40 || sprint.Ticks < normal.Ticks - 4 || sprint.Height <= normal.Height)
            throw new InvalidOperationException($"Unexpected training jumps. Normal {normal}, sprint {sprint}.");
        game.SetKey(Key.Right, false);
        if (game.SpeedActive) throw new InvalidOperationException("Releasing Right didn't stop the sprint.");
        RunTo(game.Devices.Exit.X);
        Tap(Key.Down);
        Wait(100);
        game.CopyFrame(pixels);
        if (!game.OnTitle || game.Training) throw new InvalidOperationException("Training exit failed.");
        Tap(Key.Enter);
        if (game.Training || game.AutoPlaying || game.Difficulty != Difficulty.Hard || game.Rockets != 0 || game.HasSpeed ||
            game.Transfers != 0 || game.Health != Factory.MaxHealth || game.Level != FactoryArt.Campaign)
            throw new InvalidOperationException("Training state carried into campaign.");
    }

    private static void CheckDifficulty()
    {
        using var game = new Factory(false, seed: 0, autoPlay: true);
        void Tap(Key key)
        {
            game.SetKey(key, true);
            game.SetKey(key, false);
        }

        void Wait(int ticks)
        {
            for (int i = 0; i < ticks; i++) game.Update(1.0 / 60);
        }

        game.ShowTitle();
        var pixels = new int[Factory.Width * Factory.Height];
        game.CopyFrame(pixels);
        if (pixels.Any(p => (p & 0xffffff) != 0)) throw new InvalidOperationException("Title should start black.");
        Wait(225); // Title fade plus three seconds with the title alone.
        game.CopyFrame(pixels);
        int start = Array.FindIndex(pixels, 360 * Factory.Width, p => (p & 0xffffff) == 0xff9c47);
        if (start >= 0 || pixels.All(p => (p & 0xffffff) == 0))
            throw new InvalidOperationException("Expected the title alone before the menu.");
        Wait(30);
        game.CopyFrame(pixels);
        if (Array.FindIndex(pixels, 360 * Factory.Width, p => (p & 0xffffff) == 0xff9c47) < 0)
            throw new InvalidOperationException("Missing Start Game after fade.");
        Wait(344);
        if (!game.OnTitle) throw new InvalidOperationException("Early demo.");
        Wait(1);
        if (game.OnTitle || !game.AutoPlaying || game.Difficulty != Difficulty.Normal)
            throw new InvalidOperationException("Idle title did not start a Normal demo.");

        Tap(Key.Escape);
        Tap(Key.Up);
        Tap(Key.Enter);
        game.CopyFrame(pixels);
        Tap(Key.Escape);
        if (!game.OnTitle) throw new InvalidOperationException("Closing About should return to the title.");
        Tap(Key.Down);

        foreach (var (setting, damage) in new[] { (Difficulty.Normal, 10), (Difficulty.Easy, 5), (Difficulty.Hard, 15) })
        {
            if (!game.OnTitle)
            {
                Tap(Key.Escape);
                Tap(Key.Y);
            }
            if (setting != Difficulty.Normal) Tap(Key.Left);
            Wait(601);
            if (!game.OnTitle) throw new InvalidOperationException("Demo interrupted difficulty selection.");
            Tap(Key.Enter);
            if (game.OnTitle || game.AutoPlaying || game.Difficulty != setting || game.Health != Factory.MaxHealth)
                throw new InvalidOperationException($"Failed to start on {setting}.");
            int bursts = Enumerable.Range(0, 10000).Count(_ => game.RollAntBurst());
            int expected = setting == Difficulty.Hard ? 7500 : 5000;
            if (Math.Abs(bursts - expected) > 300)
                throw new InvalidOperationException($"Unexpected ant burst rate on {setting} ({bursts}/10000).");
            game.HurtPlayer(5);
            Wait(Factory.HitTicks);
            game.HurtPlayer(5);
            if (game.Health != Factory.MaxHealth - damage)
                throw new InvalidOperationException($"Wrong damage on {setting}.");
            Tap(Key.R);
            if (game.Difficulty != setting) throw new InvalidOperationException("Restart changed difficulty.");
        }
    }

    // Detached ant limbs leave a cropped, sometimes off-centre body.
    private static void CheckMirroredCrop()
    {
        var sprite = new Sprite(5, 2, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        var target = new PixelSurface(2, 2);
        sprite.Draw(target, 0, 0, flip: true, sourceX: 1, length: 2);
        if (!target.Pixels.SequenceEqual(new[] { 3, 2, 8, 7 }))
            throw new InvalidOperationException("Mirrored sprite crop sampled the wrong pixels.");
    }

    private static void CheckRoute(Factory game, Action<Key> tap, Action advance, int initialAmmo)
    {
        void Walk(int target, int depth, bool use = false)
        {
            int start = game.Tick;
            // Crossing the intact lower deck to the second lift takes over 900 ticks.
            const int timeout = 20 * 60;
            while (!game.Ended && game.Tick - start < timeout)
            {
                double dx = target - game.X;
                game.SetKey(Key.Right, dx > 9);
                game.SetKey(Key.Left, dx < -9);
                if (Math.Abs(dx) < 10 && game.Y >= depth && game.Grounded)
                {
                    game.SetKey(Key.Right, false);
                    game.SetKey(Key.Left, false);
                    if (use) tap(Key.Down);
                    advance();
                    while (game.InTransit && game.Tick - start < timeout) advance();
                    if (game.InTransit) throw new InvalidOperationException("Transfer did not finish.");
                    Console.WriteLine($"Tick {game.Tick} at {game.X:F0},{game.Y:F0}, transfers {game.Transfers}");
                    return;
                }
                if (game.Grounded && game.EnemyShots.Any(s => Math.Abs(s.X - game.X) < 78 && Math.Abs(s.Y - game.Y + 30) < 25))
                    tap(Key.Up);
                advance();
            }
            throw new InvalidOperationException($"Stuck at {game.X:F0},{game.Y:F0} aiming for {target},{depth} grounded {game.Grounded}");
        }

        for (int i = 0; i < 75; i++) advance();
        Walk(90, 746);
        Walk(1050, 746, true);
        if (game.Ammo != Math.Min(Weapons.Capacity, initialAmmo + 40))
            throw new InvalidOperationException("Expected two ammo packs before the first switch.");
        Walk(2010, 836);
        Walk(690, 1310, true);
        Walk(690, 1676);
        var pack = FactoryArt.Map.Find("MBULLET_ICON5");
        // Pass the large pack just beyond the lift before checking the small one.
        Walk(900, 1676);
        int ammo = game.Ammo;
        Walk(pack.X, pack.Y);
        if (game.Ammo != Math.Min(Weapons.Capacity, ammo + 5) || !game.Devices.Terrain.Contains(pack.X, (int)game.Y))
            throw new InvalidOperationException("Expected the small pack on the intact floor.");
        Walk(2130, 2000);
        if (game.Devices.Terrain.Contains(pack.X, pack.Y + 2))
            throw new InvalidOperationException("The floor did not collapse.");
        // Walk out of the shaft sensor and operate the independent ceiling battery.
        var guns = game.Devices.Turrets.Where(gun => gun.Trigger.Kind == "SWITCH").ToArray();
        if (guns.Length != 5 || guns.Any(gun => gun.Active) || game.Devices.Turrets.Count(gun => gun.Active) != 2)
            throw new InvalidOperationException("Only the two shaft turrets should be active after the drop.");
        var button = guns[0].Trigger;
        Walk(button.X, button.Y, true);
        for (int i = 0; i < 20; i++) advance();
        var rounds = game.EnemyShots.Where(s => s.Velocity.Y > 0 && s.Y > guns[0].Y).ToArray();
        if (guns.Any(gun => !gun.Active) || rounds.Length == 0 || rounds.Max(s => s.Y) - rounds.Min(s => s.Y) < 8)
            throw new InvalidOperationException("Expected staggered fire from the five ceiling turrets.");
        // The first kill under the switched battery used to pin both ends inside the floor.
        int previous = game.Strands.Count;
        for (int i = 0; i < 120 && game.Strands.Count == previous; i++) advance();
        if (game.Strands.Count <= previous) throw new InvalidOperationException("Expected a turret kill to spawn strands.");
        for (int i = 0; i < 30; i++) advance();
        var layer = new PixelSurface(400, 220);
        game.Strands[previous].Draw(layer, 1660, 1980, game.Devices);
        if (!layer.Pixels.Any(pixel => pixel != 0))
            throw new InvalidOperationException("Turret strands are hidden at floor level.");
        tap(Key.Down);
        for (int i = 0; i < 20; i++) advance();
        if (guns.Any(gun => gun.Active)) throw new InvalidOperationException("The turrets failed to close.");
        Walk(990, 2900);
        Walk(4350, 2880, true);
        var release = FactoryArt.Map.Find("SWITCH_ONCE");
        Walk(release.X, release.Y, true);
        var deck = game.Devices.Terrain;
        if (!deck.Contains(release.X, 1444) || !deck.Contains(3390, 2884))
            throw new InvalidOperationException("The trapdoors or deck opened before the switch animation.");
        tap(Key.Down);
        for (int i = 0; i < 20; i++) advance();
        if (!game.Devices.Enabled(release) || deck.Contains(release.X, 1444) || !deck.Contains(3390, 2884))
            throw new InvalidOperationException("The one-shot switch should only open the upper doors immediately.");
        Walk(3390, 2914);
        if (deck.Contains(3390, 2884) || !deck.Contains(3390, 2914))
            throw new InvalidOperationException("The lower hatch should hold after the deck breaks.");
        Walk(3390, 3290);
        Walk(4680, 3290, true);
        if (game.Devices.Turrets.Count(gun => gun.Active) != 9)
            throw new InvalidOperationException("Expected nine turrets in the room with the hearts.");
        // Land on a live gun and shoot a single opening above the exit pad.
        var floorGun = game.Devices.Turrets.Single(gun => gun.X == 2910 && gun.Y == 2052);
        Walk(floorGun.X, floorGun.Y - 30);
        if (!floorGun.Blocks((int)game.X, (int)game.Y + 1))
            throw new InvalidOperationException("Fell through the live turret bank.");
        int changes = 0;
        while (game.Weapons.Selected != PickupKind.Bullets && changes < Weapons.Slots.Length)
        {
            tap(Key.OemComma);
            changes++;
        }
        for (int i = 0; i < 120 && floorGun.Health > 0; i++)
        {
            game.Pointer(floorGun.X - (int)game.Camera, floorGun.Y - (int)game.CameraY, true, false, i == 0);
            advance();
        }
        game.ReleasePointer();
        for (int i = 0; i < changes; i++) tap(Key.OemPeriod);
        if (floorGun.Health > 0) throw new InvalidOperationException("Couldn't shoot out the turret underfoot.");
        Walk(floorGun.X, 2090, true);
        Walk(4320, 1140, true);
        game.SetGamepadKey(Key.LeftCtrl, true);
        Walk(game.Devices.Exit.X, game.Devices.Exit.Y - 12, true);
        game.SetGamepadKey(Key.LeftCtrl, false);
    }
}
