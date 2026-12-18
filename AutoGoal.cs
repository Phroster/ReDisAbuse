namespace Disabuse;

/// <summary>
/// The approach to a side room includes the far end to search once the wall opens.
/// A drop changes direction in mid-air to catch a ledge in the shaft.
/// </summary>
internal readonly record struct AutoGoal(int X, int Depth, bool Use = false, int ExploreTo = 0,
    bool Drop = false, bool LookAround = false)
{
    public bool InRoom(int x) => x >= Math.Min(X, ExploreTo) && x <= Math.Max(X, ExploreTo);
}
