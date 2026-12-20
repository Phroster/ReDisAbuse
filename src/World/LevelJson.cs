using System.Text.Json.Serialization;

namespace Disabuse;

[JsonSerializable(typeof(LevelMap[]))]
internal partial class LevelJson : JsonSerializerContext;
