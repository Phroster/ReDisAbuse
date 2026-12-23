using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Input;
using Avalonia.Platform.Storage;
using DTC.Core.Gaming;

namespace Disabuse;

internal sealed class Program : Application
{
    [STAThread]
    public static void Main(string[] args)
    {
        if (args.Contains("--check"))
        {
            PlayCheck.Run(args.FirstOrDefault(arg => !arg.StartsWith("--")), args.Contains("--autoplay"),
                Cheats.From(args), StartLevel(args));
            return;
        }
        AppBuilder.Configure<Program>().UsePlatformDetect().StartWithClassicDesktopLifetime(args);
    }

    private static LevelMap StartLevel(string[] args) =>
        args.Contains("--level3") ? FactoryArt.LevelThree : args.Contains("--level2") ? FactoryArt.LevelTwo : null;

    public override void OnFrameworkInitializationCompleted()
    {
        if (ApplicationLifetime is IClassicDesktopStyleApplicationLifetime desktop)
        {
            var mode = desktop.Args?.FirstOrDefault(arg => arg.StartsWith("--fire=")) switch
            {
                "--fire=sprites" => FloorFireMode.Sprites,
                "--fire=hybrid" => FloorFireMode.Hybrid,
                _ => FloorFireMode.Simulation
            };
            string savePath = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "Disabuse", "level01.sav");
            var level = StartLevel(desktop.Args ?? []);
            bool autoPlay = level == null || desktop.Args?.Contains("--autoplay") == true;
            var game = new Factory(desktop.Args?.Contains("--mute") != true, fireMode: mode, autoPlay: autoPlay,
                cheats: Cheats.From(desktop.Args ?? []), savePath: savePath, startLevel: level);
            if (!OriginalSounds.Available) game.Lock();
            else if (level == null) game.ShowTitle();
            using var icon = typeof(Program).Assembly.GetManifestResourceStream("Disabuse.Assets.Disabuse.ico");
            var window = new PixelGameWindow(game, Factory.Width, Factory.Height, 2,
                crtAtDoubleScale: true, thinScanlineCount: Factory.ScanlineCount)
            {
                Title = "Disabuse",
                Icon = new WindowIcon(icon)
            };
            desktop.MainWindow = window;
            window.PointerPressed += Aim;
            window.PointerMoved += Aim;
            window.PointerReleased += Aim;
            window.PointerWheelChanged += (_, e) => game.ScrollWeapons(e.Delta.Y);
            window.PointerCaptureLost += (_, _) => game.ReleasePointer();
            var hidden = new Avalonia.Input.Cursor(Avalonia.Input.StandardCursorType.None);
            if (window.Content is Control display) display.Cursor = hidden;
            window.Closed += (_, _) => hidden.Dispose();
            game.DiscRequested += ChooseDisc;
            DragDrop.SetAllowDrop(window, true);
            window.AddHandler(DragDrop.DropEvent, (_, e) => Import(e.Data.GetFiles()));

            async void ChooseDisc() => Import(await window.StorageProvider.OpenFilePickerAsync(new FilePickerOpenOptions
            {
                Title = "Choose your Abuse disc image, or DISK3.DAT on the CD",
                FileTypeFilter =
                [
                    new FilePickerFileType("Abuse disc") { Patterns = ["*.iso", "*.bin", "*.img", "*.dat"] },
                    FilePickerFileTypes.All
                ]
            }));

            void Import(IEnumerable<IStorageItem> items)
            {
                if (items?.FirstOrDefault()?.TryGetLocalPath() is { } path) game.ImportDisc(path);
            }

            void Aim(object sender, Avalonia.Input.PointerEventArgs e)
            {
                var point = e.GetCurrentPoint(window);
                var size = window.ClientSize;
                double scale = Math.Min(size.Width / Factory.Width, size.Height / Factory.Height);
                if (scale <= 0) return;
                int x = (int)((point.Position.X - size.Width / 2) / scale + Factory.Width / 2);
                int y = (int)((point.Position.Y - size.Height / 2) / scale + Factory.Height / 2);
                game.Pointer(x, y, point.Properties.IsLeftButtonPressed, point.Properties.IsRightButtonPressed,
                    e is Avalonia.Input.PointerPressedEventArgs);
            }
        }
        base.OnFrameworkInitializationCompleted();
    }
}
