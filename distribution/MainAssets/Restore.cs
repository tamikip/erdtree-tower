using System.Diagnostics;
using System.Security.Cryptography;
using System.Text.Json;
using SoulsFormats;
using static Format;

if (args.Length != 3 || args[2] is not ("main" or "base" or "main-title" or "base-title" or "verify"))
    throw new ArgumentException("Expected root game main|base|main-title|base-title|verify");
bool titleOnly = args[2].EndsWith("-title",StringComparison.Ordinal);
string mode = titleOnly ? args[2][..^6] : args[2];
string root = Path.GetFullPath(args[0]), game = Path.GetFullPath(args[1]);
bool verify = mode == "verify";
string titlePath = (mode == "main" ? Main : "") + "scene-assets/chr/c0000_a00_hi.anibnd.dcx";
var catalog = JsonSerializer.Deserialize<Catalog>(File.ReadAllBytes(Safe("asset-patches/main/index.json")));
if (catalog?.Version != 1 || catalog.Files.Count == 0) throw new InvalidDataException("Invalid main asset index");
string cachePath = Safe($".tower-{mode}-assets.json");
using var guard = verify ? null : new FileStream(Safe("asset-patches/.restore.lock"),FileMode.OpenOrCreate,FileAccess.ReadWrite,FileShare.None);
Dictionary<string,Stamp> cache = [];
if (!verify && File.Exists(cachePath))
{
    try { cache = JsonSerializer.Deserialize<Dictionary<string,Stamp>>(File.ReadAllBytes(cachePath)) ?? []; }
    catch (JsonException) { }
}
bool adopted = false;
var pending = new List<(Asset Asset,string[] Targets)>();
var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
foreach (var asset in catalog.Files)
{
    var targets = new List<string>();
    foreach (string path in asset.Paths)
    {
        if (!Eligible(path) || !seen.Add(path) || (asset.Codec == "raw") != path.EndsWith(".tpfbdt"))
            throw new InvalidDataException(path);
        if (!verify && path.StartsWith(Main) != (mode == "main")) continue;
        if (titleOnly && path != titlePath) continue;
        var info = new FileInfo(Safe(path));
        if (verify)
        {
            if (FileHash(info.FullName) != asset.Original) throw new InvalidDataException(path);
        }
        else if (!titleOnly && info.Exists && cache.TryGetValue(path,out var stamp) &&
                 stamp == new Stamp(info.Length,info.LastWriteTimeUtc.Ticks,asset.Hash)) continue;
        else if (info.Exists && FileHash(info.FullName) == asset.Original)
        {
            cache[path] = new(info.Length,info.LastWriteTimeUtc.Ticks,asset.Hash);
            adopted = true;
            continue;
        }
        targets.Add(path);
    }
    if (targets.Count > 0) pending.Add((asset,targets.ToArray()));
}
if (titleOnly && !seen.Contains(titlePath)) throw new InvalidDataException(titlePath);
if (pending.Count == 0)
{
    if (adopted) Atomic(cachePath,file => JsonSerializer.Serialize(file,cache));
    return;
}
if (!verify && Process.GetProcessesByName("eldenring").Length != 0)
    throw new IOException("请先退出游戏再还原主包资源。");
LoadCodec(root,game);
var buffers = new Dictionary<int,byte[]>();
var order = new LinkedList<int>();
long memory = 0;
int done = 0;
var jobs = new Queue<Task>();
try
{
    foreach (var (asset,targets) in pending)
    {
        if (done % 20 == 0 || asset.Length > 67108864)
            Console.WriteLine($"TOWER_PROGRESS|building|{done}|{pending.Count}|正在还原本地资源|{Path.GetFileName(targets[0])}");
        done++;
        if (asset.Length > 67108864) Drain();
        if (asset.Codec == "raw")
        {
            foreach (var path in targets) WriteRaw(path,asset);
            continue;
        }
        if (asset.Length <= 0 || asset.Length > 1073741824) throw new InvalidDataException(targets[0]);
        var decoded = new byte[asset.Length];
        int pos = 0;
        var copies = new Dictionary<int,List<(int From,int To,int Length)>>();
        foreach (var block in asset.Blocks)
        {
            if (!copies.TryGetValue(block.Source,out var ranges)) copies[block.Source] = ranges = [];
            ranges.Add((block.Offset,pos,block.Length));
            pos = checked(pos + block.Length);
        }
        foreach (var (source,ranges) in copies)
        {
            var bytes = Read(source);
            foreach (var (from,to,length) in ranges)
                Buffer.BlockCopy(bytes,from,decoded,to,length);
        }
        if (pos != asset.Length || Hash(decoded) != asset.Hash) throw new InvalidDataException(targets[0]);
        if (jobs.Count >= 3) jobs.Dequeue().GetAwaiter().GetResult();
        jobs.Enqueue(Task.Run(() => {
            DCX.CompressionInfo codec = asset.Codec switch
            {
                "000110004B52414B" => new DCX.DcxKrakCompressionInfo(2,(Oodle.OodleLZ_Compressor)8),
                "0001100044464C54" => new DCX.DcxDfltCompressionInfo(DCX.DfltCompressionPreset.DCX_DFLT_11000_44_9),
                "0001000044464C54" => new DCX.DcxDfltCompressionInfo(DCX.DfltCompressionPreset.DCX_DFLT_10000_44_9),
                _ => throw new InvalidDataException(asset.Codec)
            };
            var packed = DCX.Compress(decoded,codec);
            if ((verify || titleOnly) && !DCX.Decompress(packed).AsSpan().SequenceEqual(decoded)) throw new InvalidDataException(targets[0]);
            if (!verify)
                foreach (string path in targets) Save(path,asset.Hash,file => file.Write(packed));
        }));
        if (asset.Length > 67108864) Drain();
    }
}
finally
{
    Drain();
    if (!verify) Atomic(cachePath,file => JsonSerializer.Serialize(file,cache));
}
Console.WriteLine($"TOWER_PROGRESS|building|{done}|{done}|资源还原校验完成|{pending.Sum(p => p.Targets.Length)} files");

void Drain()
{
    while (jobs.Count != 0) jobs.Dequeue().GetAwaiter().GetResult();
}

string Safe(string path)
{
    string result = root;
    foreach (var part in path.Split('/'))
    {
        result = Path.Combine(result,part);
        try
        {
            if ((File.GetAttributes(result) & FileAttributes.ReparsePoint) != 0)
                throw new InvalidDataException("Linked asset path: " + result);
        }
        catch (FileNotFoundException) { }
        catch (DirectoryNotFoundException) { }
    }
    return result;
}

string Archive(Source source)
{
    if (!Archives.Contains(source.Archive) || source.Offset < 0 || source.Size < 0)
        throw new InvalidDataException("Invalid game resource");
    return Path.Combine(game,source.Archive + ".bdt");
}

byte[] Read(int id)
{
    if (buffers.TryGetValue(id,out var bytes)) order.Remove(id);
    else
    {
        if (id < 0)
        {
            var source = catalog.Sources[-id-1];
            using var input = File.OpenRead(Archive(source));
            input.Position = source.Offset;
            var raw = new byte[source.Size];
            input.ReadExactly(raw);
            if (Hash(raw) != source.Hash) throw new InvalidDataException($"游戏资源版本不匹配，请校验游戏文件。{source.Archive}.bdt");
            foreach (var repair in source.Repairs) repair.Bytes.CopyTo(raw,repair.Offset);
            bytes = DCX.Decompress(raw);
        }
        else
        {
            var frame = catalog.Frames[id];
            if (frame.Size <= 0 || frame.Size > Limit) throw new InvalidDataException("Invalid block size");
            var compressed = File.ReadAllBytes(Safe($"asset-patches/main/{id:D5}.zst"));
            bytes = new byte[frame.Size];
            if (ZSTD_decompress(bytes,(nuint)bytes.Length,compressed,(nuint)compressed.Length) != (nuint)bytes.Length ||
                Hash(bytes) != frame.Hash) throw new InvalidDataException($"资源块 {id} 损坏，请在启动器校验修复。");
        }
        if (bytes.Length > 256L << 20) return bytes;
        memory += bytes.Length;
        while (memory > 256L << 20 && order.Count > 0)
        {
            int oldest = order.First.Value;
            memory -= buffers[oldest].Length;
            buffers.Remove(oldest);
            order.RemoveFirst();
        }
        buffers.Add(id,bytes);
    }
    order.AddLast(id);
    return bytes;
}

void WriteRaw(string path, Asset asset)
{
    void RestoreTo(Stream output)
    {
        using var sha = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
        byte[] buffer = new byte[1 << 20];
        long written = 0;
        foreach (var block in asset.Blocks)
        {
            if (block.Source < 0)
            {
                var source = catalog.Sources[-block.Source-1];
                using var input = File.OpenRead(Archive(source));
                if (block.Offset < 0 || block.Length > source.Size - block.Offset) throw new InvalidDataException(path);
                input.Position = checked(source.Offset + block.Offset);
                for (int left = block.Length; left > 0;)
                {
                    int size = Math.Min(buffer.Length,left);
                    input.ReadExactly(buffer,0,size);
                    sha.AppendData(buffer,0,size);
                    output.Write(buffer,0,size);
                    left -= size;
                }
            }
            else
            {
                var data = Read(block.Source).AsSpan(block.Offset,block.Length);
                sha.AppendData(data);
                output.Write(data);
            }
            written += block.Length;
        }
        if (written != asset.Length || Convert.ToHexString(sha.GetHashAndReset()) != asset.Hash)
            throw new InvalidDataException($"资源校验失败，请检查游戏版本。{path}");
    }
    if (verify) RestoreTo(Stream.Null);
    else Save(path,asset.Hash,RestoreTo);
}

void Save(string path, string hash, Action<Stream> write)
{
    string target = Safe(path);
    Directory.CreateDirectory(Path.GetDirectoryName(target));
    Atomic(target,write);
    var info = new FileInfo(target);
    lock (cache) cache[path] = new(info.Length,info.LastWriteTimeUtc.Ticks,hash);
}

static void Atomic(string target, Action<Stream> write)
{
    string temp = $"{target}.{Guid.NewGuid():N}.part";
    try
    {
        using (var file = new FileStream(temp,FileMode.CreateNew,FileAccess.Write,FileShare.None)) write(file);
        File.Move(temp,target,true);
    }
    finally { File.Delete(temp); }
}

record Stamp(long Length,long Ticks,string Hash);
