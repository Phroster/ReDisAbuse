namespace Disabuse;

/// <summary>
/// End position and travel in world pixels during one gameplay tick.
/// </summary>
internal readonly record struct SteamWake(int X, int Y, int Dx, int Dy, bool Projectile);
