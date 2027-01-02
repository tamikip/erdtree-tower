using System.Security.Cryptography;
using System.Text.Json;
using SoulsFormats;
using static Format;

string root = args[0], game = args[1], output = args[2];
LoadCodec(root, game);
Directory.CreateDirectory(output);
var catalog = new Catalog();
// Resume the previous frame boundaries as soon as an unchanged asset is reached.
var starts = new Dictionary<string, HashSet<int>>();
if (args.Length == 4)
{
    var previous = JsonSerializer.Deserialize<Catalog>(File.ReadAllBytes(args[3]));
    if (previous?.Version != 1) throw new InvalidDataException("Unsupported previous asset index");
    var seen = new HashSet<int>();
    foreach (var asset in previous.Files)
    {
        int pos = 0;
        foreach (var block in asset.Blocks)
        {
            if (block.Source >= 0 && block.Offset == 0 && seen.Add(block.Source))
            {
                if (!starts.TryGetValue(asset.Original,out var offsets)) starts[asset.Original] = offsets = [];
                offsets.Add(pos);
            }
            pos = checked(pos + block.Length);
        }
    }
}
var known = new Dictionary<string, Block>();
var sources = new List<Source>();
var used = new Dictionary<int, int>();
var random = new Random(731);
var table = Enumerable.Range(0, 256).Select(_ => (ulong)random.NextInt64()).ToArray();
var paths = new[] { "", Main }.SelectMany(prefix =>
    Directory.EnumerateFiles(Path.Combine(root, prefix + "scene-assets"), "*", SearchOption.AllDirectories))
    .Select(p => Path.GetRelativePath(root,p).Replace('\\','/')).Where(Eligible)
    .OrderBy(p => p.Split('.')[^2], StringComparer.Ordinal).ThenBy(p => p, StringComparer.Ordinal).ToArray();
var pending = paths.Where(p => p.EndsWith(".dcx")).Select(p =>
    p.Split("scene-assets/")[1].Replace("locales/en-US/","").ToLowerInvariant()).ToHashSet();
foreach (var archive in Archives)
{
    using var header = UXM.CryptographyUtility.DecryptRsa(Path.Combine(game, archive + ".bhd"), UXM.ArchiveKeys.EldenRingKeys[archive]);
    var entries = BHD5.Read(header, BHD5.Game.EldenRing).Buckets.SelectMany(b => b).ToDictionary(f => f.FileNameHash);
    using var data = File.OpenRead(Path.Combine(game, archive + ".bdt"));
    foreach (string name in pending.Order(StringComparer.Ordinal).ToArray())
    {
        ulong id = 0;
        foreach (char c in "/" + name) id = unchecked(id * 0x85 + c);
        if (!entries.TryGetValue(id, out var entry)) continue;
        pending.Remove(name);
        var original = entry.ReadFile(data);
        var raw = new byte[entry.PaddedFileSize];
        data.Position = entry.FileOffset;
        data.ReadExactly(raw);
        var repairs = new List<Repair>();
        for (int i = 0; i < raw.Length;)
        {
            if (raw[i] == original[i]) { i++; continue; }
            int start = i;
            while (i < raw.Length && raw[i] != original[i]) i++;
            repairs.Add(new(start, original[start..i]));
        }
        sources.Add(new(archive,entry.FileOffset,raw.Length,Hash(raw),repairs.ToArray()));
        foreach (var (offset,size,key) in Chunks(DCX.Decompress(original)))
            known.TryAdd(key,new(-sources.Count,offset,size));
    }
    Console.WriteLine($"{archive}: {sources.Count} sources, {known.Count} unique blocks");
}

var frame = new byte[Limit];
int filled = 0;
var jobs = new Queue<Task>();
string last = "";
foreach (var group in paths.GroupBy(p => FileHash(Path.Combine(root,p))))
{
    string path = group.First(), full = Path.Combine(root,path);
    string kind = path.Split('.')[^2];
    if (kind != last) { Flush(); Console.WriteLine($"{kind}: {path}, {catalog.Frames.Count} frames"); last = kind; }
    var blocks = new List<Block>();
    starts.TryGetValue(group.Key,out var boundaries);
    if (path.EndsWith(".tpfbdt"))
    {
        string quality = path.Split('/')[^2];
        using var patch = new BinaryReader(File.OpenRead(Path.Combine(root,$"asset-patches/ember-{quality}-dt.patch")));
        if (patch.ReadString() != "TowerDetail1") throw new InvalidDataException(path);
        string archive = Path.GetFileNameWithoutExtension(patch.ReadString());
        if (!Archives.Contains(archive)) throw new InvalidDataException(archive);
        long offset = patch.ReadInt64();
        int shared = patch.ReadInt32();
        using var data = File.OpenRead(Path.Combine(game, archive + ".bdt"));
        using var target = File.OpenRead(full);
        data.Position = offset;
        catalog.Sources.Add(new(archive,offset,shared,"",[]));
        byte[] source = new byte[4096], part = new byte[4096];
        for (int pos = 0; pos < target.Length;)
        {
            int size = (int)Math.Min(part.Length,target.Length - pos);
            target.ReadExactly(part,0,size);
            if (pos + size <= shared) data.ReadExactly(source,0,size);
            if (pos + size <= shared && part.AsSpan(0,size).SequenceEqual(source.AsSpan(0,size)))
                Append(blocks,new(-catalog.Sources.Count,pos,size));
            else
            {
                if (boundaries?.Contains(pos) == true) Flush();
                Append(blocks,Literal(part,0,size));
            }
            pos += size;
        }
        catalog.Files.Add(new(group.ToArray(),"raw",checked((int)target.Length),group.Key,group.Key,blocks.ToArray()));
        continue;
    }
    byte[] packed = File.ReadAllBytes(full);
    string codec = Convert.ToHexString(packed,4,4) + Convert.ToHexString(packed,40,4);
    var bytes = DCX.Decompress(packed);
    foreach (var (offset,size,key) in Chunks(bytes))
    {
        if (!known.TryGetValue(key,out var block))
        {
            if (boundaries?.Contains(offset) == true) Flush();
            known[key] = block = Literal(bytes,offset,size);
        }
        if (block.Source < 0)
        {
            if (!used.TryGetValue(block.Source,out int index))
            {
                catalog.Sources.Add(sources[-block.Source-1]);
                used[block.Source] = index = -catalog.Sources.Count;
            }
            block = block with { Source = index };
        }
        Append(blocks,block);
    }
    catalog.Files.Add(new(group.ToArray(),codec,bytes.Length,Hash(bytes),group.Key,blocks.ToArray()));
}
Flush();
Task.WaitAll(jobs.ToArray());
File.WriteAllBytes(Path.Combine(output,"index.json"),JsonSerializer.SerializeToUtf8Bytes(catalog));
Console.WriteLine($"{paths.Length} paths, {catalog.Files.Count} assets, {used.Count} game sources, {catalog.Frames.Count} frames");

IEnumerable<(int,int,string)> Chunks(byte[] bytes)
{
    int start = 0;
    ulong state = 0;
    for (int i = 0; i < bytes.Length; i++)
    {
        state = unchecked((state << 1) + table[bytes[i]]);
        int size = i + 1 - start;
        if (i + 1 < bytes.Length && size < 262144 && (size < 16384 || (state & 65535) != 0)) continue;
        yield return (start,size,Convert.ToHexString(SHA256.HashData(bytes.AsSpan(start,size))));
        start = i + 1;
        state = 0;
    }
}

static void Append(List<Block> blocks, Block block)
{
    if (blocks.Count > 0 && blocks[^1] is var prev && prev.Source == block.Source && prev.Offset + prev.Length == block.Offset)
        blocks[^1] = prev with { Length = prev.Length + block.Length };
    else blocks.Add(block);
}

Block Literal(byte[] bytes, int offset, int size)
{
    if (filled + size > Limit) Flush();
    Buffer.BlockCopy(bytes,offset,frame,filled,size);
    filled += size;
    return new(catalog.Frames.Count,filled-size,size);
}

void Flush()
{
    if (filled == 0) return;
    if (jobs.Count >= 5) jobs.Dequeue().GetAwaiter().GetResult();
    int index = catalog.Frames.Count, count = filled;
    byte[] input = frame;
    frame = new byte[Limit];
    filled = 0;
    catalog.Frames.Add(new(count,Convert.ToHexString(SHA256.HashData(input.AsSpan(0,count)))));
    jobs.Enqueue(Task.Run(() => {
        var encoded = new byte[Limit + 131072];
        nuint n = ZSTD_compress(encoded,(nuint)encoded.Length,input,(nuint)count,7);
        if (n > (nuint)encoded.Length) throw new InvalidDataException("Zstd compression failed");
        using var file = File.Create(Path.Combine(output,$"{index:D5}.zst"));
        file.Write(encoded,0,(int)n);
    }));
}
