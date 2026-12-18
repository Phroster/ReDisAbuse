namespace Disabuse;

internal readonly record struct Cheats(bool FullAmmo, bool Invincible, bool Speed = false)
{
    public static Cheats From(string[] args) => new(
        args.Contains("--idkfa", StringComparer.OrdinalIgnoreCase),
        args.Contains("--iddqd", StringComparer.OrdinalIgnoreCase),
        args.Contains("--speed", StringComparer.OrdinalIgnoreCase));
}
