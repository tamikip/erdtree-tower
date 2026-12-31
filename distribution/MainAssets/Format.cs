using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.RegularExpressions;
using SoulsFormats;

record Repair(int Offset, byte[] Bytes);
record Source(string Archive, long Offset, int Size, string Hash, Repair[] Repairs);
record Block(int Source, int Offset, int Length);
record Asset(string[] Paths, string Codec, int Length, string Hash, string Original, Block[] Blocks);
record Frame(int Size, string Hash);

class Catalog
{
    public int Version { get; set; } = 1;
    public List<Source> Sources { get; set; } = [];
    public List<Frame> Frames { get; set; } = [];
    public List<Asset> Files { get; set; } = [];
}

static class Format
{
    public const int Limit = 16 << 20;
    public const string Main = "expansions/erte-convergence/";
    public static readonly string[] Archives = ["DLC", "Data0", "Data1", "Data2", "Data3"];
    public static readonly Regex Allowed = new(
        @"\A(?:expansions/erte-convergence/)?scene-assets/(?:(?:chr/[\w -]+\.(?:tex|chr|ani|beh)bnd|parts/[\w -]+\.partsbnd|sfx/[\w -]+\.ffxbnd|shader/[\w -]+\.shaderbdlebnd|(?:locales/en-US/)?menu/(?:hi|low)/01_common\.tpf)\.dcx|menu/(?:hi|low)/00_solo\.tpfbdt)\z",
        RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
    public static bool Eligible(string path) => Allowed.IsMatch(path) &&
        !path.EndsWith("/c0000.behbnd.dcx", StringComparison.OrdinalIgnoreCase);
    public static string Hash(byte[] bytes) => Convert.ToHexString(SHA256.HashData(bytes));
    public static string FileHash(string path)
    {
        using var file = File.OpenRead(path);
        return Convert.ToHexString(SHA256.HashData(file));
    }
    public static void LoadCodec(string root, string game)
    {
        using var manifest = JsonDocument.Parse(File.ReadAllBytes(Path.Combine(root,"asset-patches/manifest.json")));
        string path = Path.Combine(game, "oo2core_6_win64.dll");
        if (!FileHash(path).Equals(manifest.RootElement.GetProperty("OodleHash").GetString(), StringComparison.OrdinalIgnoreCase))
            throw new InvalidDataException("游戏压缩组件版本不匹配，请核对游戏版本和文件完整性。");
        Oodle.Oodle6Ptr = System.Runtime.InteropServices.NativeLibrary.Load(path);
    }
    [DllImport("libzstd.dll")]
    public static extern nuint ZSTD_compress(byte[] dest, nuint capacity, byte[] source, nuint size, int level);
    [DllImport("libzstd.dll")]
    public static extern nuint ZSTD_decompress(byte[] dest, nuint capacity, byte[] source, nuint size);
}
