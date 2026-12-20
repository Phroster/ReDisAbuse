using System.Security.Cryptography;
using static Disabuse.FactoryArt;

namespace Disabuse;

/// <summary>
/// A station saves level progress and leaves projectiles and debris behind.
/// Decode into a fresh world before swapping it in.
/// </summary>
internal sealed class Checkpoint
{
    private const int Version = 3;
    public Difficulty Difficulty { get; }
    public int Seed { get; }
    public Random Random { get; }
    public MapDevices Devices { get; }
    public List<Ant> Ants { get; } = [];
    public Weapons Weapons { get; } = new();
    public int Tick { get; }
    public MapObject Station { get; }
    public int Health { get; }
    public int Facing { get; }
    public int Transfers { get; }
    public bool HasSpeed { get; }

    private Checkpoint(BinaryReader reader, FloorFireMode mode)
    {
        int version = reader.ReadInt32();
        if (version is < 1 or > Version) throw new InvalidDataException();
        Difficulty = version >= 3 ? (Difficulty)reader.ReadByte() : Difficulty.Normal;
        if (!Enum.IsDefined(Difficulty)) throw new InvalidDataException();
        Seed = reader.ReadInt32();
        Random = new Random(Seed);
        Tick = reader.ReadInt32();
        int index = reader.ReadInt32() - 1;
        if ((uint)index >= Map.Objects.Length) throw new InvalidDataException();
        Station = Map.Objects[index];
        if (Station.Kind != "RESTART_POSITION") throw new InvalidDataException();
        Health = reader.ReadInt32();
        if (version == 1) Health *= 25;
        if (Health is < 1 or > Factory.MaxHealth) throw new InvalidDataException();
        Facing = reader.ReadInt32();
        Transfers = reader.ReadInt32();
        HasSpeed = reader.ReadBoolean();
        Weapons.Load(reader);
        Devices = new MapDevices(Random, mode, reader.ReadBoolean());
        Devices.Load(reader);
        int count = reader.ReadInt32();
        for (int i = 0; i < count; i++) Ants.Add(Ant.Load(reader, Random, i));
    }

    public static Checkpoint Read(byte[] bytes, FloorFireMode mode)
    {
        int length = bytes.Length - SHA256.HashSizeInBytes;
        if (length <= 0 || !SHA256.HashData(bytes.AsSpan(0, length)).AsSpan().SequenceEqual(bytes.AsSpan(length)))
            throw new InvalidDataException();
        using var reader = new BinaryReader(new MemoryStream(bytes, 0, length));
        var checkpoint = new Checkpoint(reader, mode);
        if (reader.BaseStream.Position != length) throw new InvalidDataException();
        return checkpoint;
    }

    public static byte[] Capture(Factory game, MapObject station)
    {
        using var data = new MemoryStream();
        using var writer = new BinaryWriter(data);
        writer.Write(Version);
        writer.Write((byte)game.Difficulty);
        writer.Write(game.Seed);
        writer.Write(game.Tick);
        writer.Write(station.Id);
        writer.Write(game.Health);
        writer.Write(game.Facing);
        writer.Write(game.Transfers);
        writer.Write(game.HasSpeed);
        game.Weapons.Save(writer);
        writer.Write(game.Devices.Pickups.Any(p => p.Kind == PickupKind.Speed));
        game.Devices.Save(writer);
        writer.Write(game.Ants.Count);
        foreach (var ant in game.Ants) ant.Save(writer);
        writer.Write(SHA256.HashData(data.GetBuffer().AsSpan(0, (int)data.Length)));
        return data.ToArray();
    }

    public static void Write(string path, byte[] bytes)
    {
        string folder = Path.GetDirectoryName(Path.GetFullPath(path));
        Directory.CreateDirectory(folder);
        string temp = Path.Combine(folder, Path.GetRandomFileName());
        try
        {
            File.WriteAllBytes(temp, bytes);
            File.Move(temp, path, overwrite: true);
        }
        finally
        {
            File.Delete(temp);
        }
    }
}
