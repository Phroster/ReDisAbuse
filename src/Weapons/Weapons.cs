namespace Disabuse;

/// <summary>
/// The plasma gun is always available, even when its ammo runs out.
/// </summary>
internal sealed class Weapons
{
    public const int Capacity = 999;
    private static readonly PickupKind[] Order =
        [PickupKind.Bullets, PickupKind.Grenades, PickupKind.Rockets, PickupKind.Firebombs];
    private static readonly PickupKind[] ByDamage = Order.OrderByDescending(Damage).ToArray();
    public static ReadOnlySpan<PickupKind> Slots => Order;
    private readonly Dictionary<PickupKind, int> m_ammo = new() { [PickupKind.Bullets] = 0 };
    private int m_delay;

    public PickupKind Selected { get; private set; } = PickupKind.Bullets;
    public int this[PickupKind kind] => m_ammo.GetValueOrDefault(kind);
    public bool Ready => m_delay <= 1;

    public static int Damage(PickupKind kind) => kind switch
    {
        PickupKind.Bullets => PlasmaBolt.Damage,
        PickupKind.Grenades => 36,
        PickupKind.Rockets => 50,
        PickupKind.Firebombs => 40,
        _ => throw new ArgumentOutOfRangeException(nameof(kind))
    };

    internal void Save(BinaryWriter writer)
    {
        foreach (var kind in Order) writer.Write(m_ammo.GetValueOrDefault(kind, -1));
        writer.Write((int)Selected);
    }

    internal void Load(BinaryReader reader)
    {
        foreach (var kind in Order)
        {
            int count = reader.ReadInt32();
            if (count >= 0) m_ammo[kind] = count;
        }
        Select((PickupKind)reader.ReadInt32());
    }

    public void Refill()
    {
        foreach (var kind in Order) m_ammo[kind] = Capacity;
    }

    public void Collect(PickupKind kind, int amount, bool equip)
    {
        bool first = !m_ammo.TryGetValue(kind, out int remaining);
        m_ammo[kind] = Math.Min(Capacity, remaining + amount);
        if (first && equip) Select(kind);
    }

    public bool Select(PickupKind kind)
    {
        if (kind == Selected || kind != PickupKind.Bullets && this[kind] == 0) return false;
        Selected = kind;
        return true;
    }

    public void Cycle(Factory game, int direction)
    {
        int index = Array.IndexOf(Order, Selected);
        for (int i = 1; i < Order.Length; i++)
        {
            var kind = Order[(index + direction * i + Order.Length) % Order.Length];
            if (!Select(kind)) continue;
            game.Play("clatter0", 0.35f);
            return;
        }
    }

    public void Update(Factory game, bool fire)
    {
        if (m_delay > 0) m_delay--;
        if (game.Ended || game.InTransit || m_delay > 0 || !fire) return;

        if (Selected == PickupKind.Bullets)
        {
            game.Shots.Add(new PlasmaBolt(game));
            game.Play("discharge", 0.71f);
            // Three 15 Hz ticks with ammo and five without.
            m_delay = this[Selected] > 0 ? 12 : 20;
        }
        else
        {
            game.Explosives.Add(new SpecialShot(game, Selected));
            string sound = Selected switch
            {
                PickupKind.Grenades => "grenade",
                PickupKind.Rockets => "launch",
                PickupKind.Firebombs => "firebomb",
                _ => throw new InvalidOperationException($"Unexpected launcher {Selected}.")
            };
            game.Play(sound, 0.5625f, original: sound == "grenade" ? "throw" : null);
            m_delay = 32;
        }
        if (this[Selected] == 0 || --m_ammo[Selected] > 0) return;
        foreach (var kind in ByDamage)
            if (this[kind] > 0 && Select(kind)) return;
        Select(PickupKind.Bullets);
    }
}
