using System.Numerics;
using DTC.Core.Gaming;
using static Disabuse.FactoryArt;

namespace Disabuse;

internal sealed class Pickup
{
    private readonly MapObject m_item;
    private readonly Sprite m_sprite;
    private readonly int m_floor;
    private int m_bottom;
    private bool m_visible;
    private PickupTransfer m_transfer;

    public bool Collected { get; private set; }
    public int Id => m_item.Id;
    public PickupKind Kind { get; }
    public int Amount { get; }
    public bool IsHeart => Kind == PickupKind.Health;
    private bool ForSuit => IsHeart || Kind == PickupKind.Speed;
    public bool Available => m_visible && !Collected;
    public int X => m_item.X;
    private int Left => m_item.X - m_sprite.Anchor;
    private int Top => m_bottom - m_sprite.Height;
    // Rest ammo on the tread just behind the boots. Keep the map pickup bounds.
    private int DrawInset => ForSuit ? 0 : Factory.BootInset - 2;
    public int CentreY => m_bottom - m_sprite.Height / 2;
    private int Glow => Kind == PickupKind.Speed ? 0x8cdfff : IsHeart ? 0xff241e : 0xff9827;

    public Pickup(MapObject item, BreakableTerrain terrain)
    {
        m_item = item;
        (m_sprite, Kind, Amount) = item.Kind switch
        {
            "HEALTH" => (Get("heart"), PickupKind.Health, 10),
            "POWER_FAST" => (Get("speed"), PickupKind.Speed, 1),
            "MBULLET_ICON5" => (Get("bullets_small"), PickupKind.Bullets, 5),
            "MBULLET_ICON20" => (Get("bullets_large"), PickupKind.Bullets, 20),
            "GRENADE_ICON2" => (Get("grenade_small"), PickupKind.Grenades, 2),
            "GRENADE_ICON10" => (Get("grenade_large"), PickupKind.Grenades, 10),
            "ROCKET_ICON2" => (Get("rocket_small"), PickupKind.Rockets, 2),
            "FBOMB_ICON1" => (Get("firebomb_small"), PickupKind.Firebombs, 1),
            _ => throw new ArgumentException(item.Kind)
        };

        // Suit pickups hover at their authored height. Ammo falls once released.
        m_bottom = item.Y + 2;
        m_floor = ForSuit ? m_bottom : Map.FloorBelow(item.X, m_bottom);
        m_visible = (ForSuit || item.Links.Length == 0) && !terrain.Contains(X, CentreY);
    }

    internal void Save(BinaryWriter writer)
    {
        writer.Write(Collected);
        writer.Write(m_visible);
        writer.Write(m_bottom);
    }

    internal void Load(BinaryReader reader)
    {
        Collected = reader.ReadBoolean();
        m_visible = reader.ReadBoolean();
        m_bottom = reader.ReadInt32();
    }

    public void Update(Factory game)
    {
        if (Collected)
        {
            if (m_transfer != null && !m_transfer.Update(game)) m_transfer = null;
            return;
        }
        if (!m_visible)
        {
            if (game.Devices.Terrain.Contains(X, CentreY)) return;
            if (m_item.Links.Length != 0)
            {
                var trigger = Map.Linked(m_item);
                if (!game.Devices.Enabled(trigger) && !trigger.Senses(game.X, game.Y) &&
                    !game.Devices.Terrain.Triggered(trigger)) return;
            }
            m_visible = true;
        }
        // Ten original pixels per 15 Hz tick, spread over four simulation steps.
        if (m_bottom >= m_floor) return;
        int next = Math.Min(m_floor, m_bottom + 5);
        while (m_bottom < next && !game.Devices.Terrain.Contains(m_item.X, m_bottom)) m_bottom++;
    }

    public bool TryCollect(Factory game)
    {
        // Match the 58-pixel player sprite, including the boot inset on the tread.
        int feet = (int)game.Y + Factory.BootInset;
        if (!Available || game.X + 10 <= Left || game.X - 10 >= Left + m_sprite.Width ||
            feet <= Top || feet - 58 >= m_bottom) return false;
        if (!game.ClearPath((int)game.X, (int)game.Y - 27, m_item.X, CentreY)) return false;

        Collected = true;
        m_transfer = new PickupTransfer(game, m_sprite, Left, Top + DrawInset, ForSuit);
        // The original picks up the speed power without a sound.
        game.Play(IsHeart ? "health" : ForSuit ? "speed" : "ammo", 0.45f, m_item.X);
        return true;
    }

    // Offset neighbours so groups of pickups don't flash in unison.
    private float Pulse(int tick) => 0.67f + 0.33f * MathF.Cos(MathF.Tau * ((tick + m_item.Id * 23) % 84) / 84);

    public LightSource? Light(int tick)
    {
        if (!m_visible) return null;
        var colour = Kind switch
        {
            PickupKind.Speed => new Vector3(0.24f, 0.54f, 0.72f),
            PickupKind.Health => new Vector3(0.78f, 0.07f, 0.05f),
            _ => new Vector3(0.67f, 0.31f, 0.06f)
        };
        if (Collected) return m_transfer?.Light(colour);
        return new LightSource(m_item.X, CentreY + DrawInset, 64, 58, colour * Pulse(tick));
    }

    public void Draw(PixelSurface frame, int camera, int cameraY, int tick)
    {
        if (!m_visible) return;
        if (Collected)
        {
            m_transfer?.Draw(frame, camera, cameraY, Glow);
            return;
        }
        int x = m_item.X - camera, y = CentreY + DrawInset - cameraY;
        if (x < -40 || x > frame.Width + 40 || y < -36 || y > frame.Height + 36) return;

        m_sprite.Draw(frame, Left - camera, Top + DrawInset - cameraY);
        frame.Glow(x, y, 39, 34, Glow, (byte)(78 * Pulse(tick)));
    }
}
