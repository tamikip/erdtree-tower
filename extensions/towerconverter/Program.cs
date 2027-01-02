using System.Buffers.Binary;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml.Linq;
using AssetRipper.TextureDecoder.Bc;
using AssetRipper.TextureDecoder.Dxt;
using AssetRipper.TextureDecoder.Rgb.Formats;
using SixLabors.ImageSharp;
using SixLabors.ImageSharp.PixelFormats;
using SixLabors.ImageSharp.Processing;
using SoulsFormats;

class Program
{
    static int Main(string[] args)
    {
        if (args.Length == 0)
        {
            Console.Error.WriteLine("Usage: TowerConverter <run|crop-import-icons|crop-shs-icons|shs-hud-scale|verify-pools|verify-combo> [args...]");
            return 2;
        }
        try
        {
            switch (args[0].ToLowerInvariant())
            {
                case "run":
                    return RunAssembly(args[1..]);
                case "crop-import-icons":
                    CropImportIcons(args[1]);
                    return 0;
                case "crop-shs-icons":
                    CropShsIcons(args[1], args[2]);
                    return 0;
                case "shs-hud-scale":
                    ShsHudScale(args[1], args[2], args.Length > 3 && args[3] == "--verify");
                    return 0;
                case "verify-pools":
                    VerifyPools(args[1], args[2], args.Length > 3 ? args[3] : Path.Combine(AppContext.BaseDirectory, "..", "pools"));
                    return 0;
                case "verify-combo":
                    VerifyCombo(args[1], args[2], args[3]);
                    return 0;
                case "make-tpf-delta":
                    MakeTpfDelta(args[1], args[2], args[3]);
                    return 0;
                case "apply-tpf-delta":
                    ApplyTpfDelta(args[1], args[2], args[3]);
                    return 0;
                case "make-bnd-delta":
                    MakeBndDelta(args[1], args[2], args[3]);
                    return 0;
                case "apply-bnd-delta":
                    ApplyBndDelta(args[1], args[2], args[3]);
                    return 0;
                default:
                    Console.Error.WriteLine("Unknown command: " + args[0]);
                    return 2;
            }
        }
        catch (TargetInvocationException tie)
        {
            Console.Error.WriteLine(tie.InnerException?.ToString() ?? tie.ToString());
            return 1;
        }
        catch (Exception ex)
        {
            Console.Error.WriteLine(ex.ToString());
            return 1;
        }
    }

    static int RunAssembly(string[] args)
    {
        if (args.Length == 0) throw new ArgumentException("Missing assembly name");
        string asmPath = Path.IsPathRooted(args[0])
            ? args[0]
            : Path.Combine(AppContext.BaseDirectory, args[0]);
        if (!File.Exists(asmPath))
            throw new FileNotFoundException("Assembly not found", asmPath);
        var asm = Assembly.LoadFrom(asmPath);
        var entry = asm.EntryPoint ?? throw new InvalidOperationException("No EntryPoint in " + asmPath);
        var forward = args[1..];
        var parameters = entry.GetParameters();
        object? result = parameters.Length == 0
            ? entry.Invoke(null, null)
            : entry.Invoke(null, new object[] { forward });
        if (result is Task<int> ti) return ti.GetAwaiter().GetResult();
        if (result is Task t) { t.GetAwaiter().GetResult(); return 0; }
        if (result is int code) return code;
        return 0;
    }

    // ==================== DDS Decoder (BC1/BC2/BC3/BC7/RGBA/BGRA) ====================
    static Image<Rgba32> DecodeDds(string path)
    {
        byte[] data = File.ReadAllBytes(path);
        if (data.Length < 128 || BinaryPrimitives.ReadUInt32LittleEndian(data.AsSpan(0, 4)) != 0x20534444)
            throw new InvalidDataException("Not a valid DDS file: " + path);

        int height = BinaryPrimitives.ReadInt32LittleEndian(data.AsSpan(12, 4));
        int width = BinaryPrimitives.ReadInt32LittleEndian(data.AsSpan(16, 4));
        uint pfFlags = BinaryPrimitives.ReadUInt32LittleEndian(data.AsSpan(80, 4));
        uint fourCc = BinaryPrimitives.ReadUInt32LittleEndian(data.AsSpan(84, 4));
        uint rgbBitCount = BinaryPrimitives.ReadUInt32LittleEndian(data.AsSpan(88, 4));
        uint rMask = BinaryPrimitives.ReadUInt32LittleEndian(data.AsSpan(92, 4));

        int offset = 128;
        uint dxgiFormat = 0;
        if ((pfFlags & 0x4) != 0 && fourCc == 0x30315844) // "DX10"
        {
            dxgiFormat = BinaryPrimitives.ReadUInt32LittleEndian(data.AsSpan(128, 4));
            offset = 148;
        }

        ReadOnlySpan<byte> payload = data.AsSpan(offset);
        byte[] rgba = new byte[width * height * 4];

        if (dxgiFormat != 0)
        {
            switch (dxgiFormat)
            {
                case 98: // BC7_UNORM
                case 99: // BC7_UNORM_SRGB
                    Bc7.Decompress<ColorRGBA<byte>, byte>(payload, width, height, rgba);
                    break;
                case 71: // BC1_UNORM
                case 72: // BC1_UNORM_SRGB
                    DxtDecoder.DecompressDXT1<ColorRGBA<byte>, byte>(payload, width, height, rgba);
                    break;
                case 74: // BC2_UNORM
                case 75: // BC2_UNORM_SRGB
                    DxtDecoder.DecompressDXT3<ColorRGBA<byte>, byte>(payload, width, height, rgba);
                    break;
                case 77: // BC3_UNORM
                case 78: // BC3_UNORM_SRGB
                    DxtDecoder.DecompressDXT5<ColorRGBA<byte>, byte>(payload, width, height, rgba);
                    break;
                case 28: // R8G8B8A8_UNORM
                case 29: // R8G8B8A8_UNORM_SRGB
                    payload.Slice(0, rgba.Length).CopyTo(rgba);
                    break;
                case 87: // B8G8R8A8_UNORM
                case 91: // B8G8R8A8_UNORM_SRGB
                    for (int i = 0; i < rgba.Length; i += 4)
                    {
                        rgba[i] = payload[i + 2];
                        rgba[i + 1] = payload[i + 1];
                        rgba[i + 2] = payload[i];
                        rgba[i + 3] = payload[i + 3];
                    }
                    break;
                default:
                    throw new NotSupportedException($"Unsupported DXGI format {dxgiFormat} in {path}");
            }
        }
        else if ((pfFlags & 0x4) != 0)
        {
            switch (fourCc)
            {
                case 0x31545844: // DXT1
                    DxtDecoder.DecompressDXT1<ColorRGBA<byte>, byte>(payload, width, height, rgba);
                    break;
                case 0x33545844: // DXT3
                    DxtDecoder.DecompressDXT3<ColorRGBA<byte>, byte>(payload, width, height, rgba);
                    break;
                case 0x35545844: // DXT5
                    DxtDecoder.DecompressDXT5<ColorRGBA<byte>, byte>(payload, width, height, rgba);
                    break;
                default:
                    throw new NotSupportedException($"Unsupported FourCC 0x{fourCc:X8} in {path}");
            }
        }
        else if (rgbBitCount == 32)
        {
            bool bgra = rMask == 0x00FF0000;
            if (bgra)
            {
                for (int i = 0; i < rgba.Length; i += 4)
                {
                    rgba[i] = payload[i + 2];
                    rgba[i + 1] = payload[i + 1];
                    rgba[i + 2] = payload[i];
                    rgba[i + 3] = payload[i + 3];
                }
            }
            else
            {
                payload.Slice(0, rgba.Length).CopyTo(rgba);
            }
        }
        else
        {
            throw new NotSupportedException($"Unsupported DDS pixel format in {path}");
        }

        return Image.LoadPixelData<Rgba32>(rgba, width, height);
    }

    static byte[] ToRawRgba(Image<Rgba32> img)
    {
        byte[] buf = new byte[img.Width * img.Height * 4];
        img.CopyPixelDataTo(buf);
        return buf;
    }

    // ==================== 1. Replaces extensions/import/Icons.py ====================
    static void CropImportIcons(string sceneAssetsDir)
    {
        string iconsDir = Path.Combine(sceneAssetsDir, "reward-icons");
        string atlasDir = Path.Combine(sceneAssetsDir, "atlas");
        Directory.CreateDirectory(iconsDir);

        var tiles = new Dictionary<string, List<(int Key, int X, int Y, int W, int H)>>();
        foreach (string line in File.ReadLines(Path.Combine(atlasDir, "hi.tsv"), Encoding.UTF8))
        {
            if (string.IsNullOrWhiteSpace(line)) continue;
            string[] row = line.TrimStart('\uFEFF').Split('\t');
            string sheetName = row[1];
            if (!tiles.TryGetValue(sheetName, out var list))
                tiles[sheetName] = list = new();
            list.Add((int.Parse(row[0]), int.Parse(row[2]), int.Parse(row[3]), int.Parse(row[4]), int.Parse(row[5])));
        }

        foreach (var (name, entries) in tiles)
        {
            string ddsPath = Path.Combine(atlasDir, $"hi-{name}.dds");
            using var sheet = DecodeDds(ddsPath);
            foreach (var (key, x, y, w, h) in entries)
            {
                using var icon = sheet.Clone(ctx =>
                {
                    ctx.Crop(new Rectangle(x, y, w, h));
                    if (w != 160 || h != 160)
                        ctx.Resize(160, 160);
                });
                File.WriteAllBytes(Path.Combine(iconsDir, $"{2000000 + key}.rgba"), ToRawRgba(icon));
            }
        }

        string detailsPath = Path.Combine(sceneAssetsDir, "reward-details.tsv");
        var outLines = new List<string>();
        foreach (string line in File.ReadLines(detailsPath, Encoding.UTF8))
        {
            string clean = line.TrimStart('\uFEFF');
            string[] row = clean.Split('\t');
            if (row.Length == 7 && int.TryParse(row[1], out int iconId) && iconId >= 2000000
                && !File.Exists(Path.Combine(iconsDir, $"{iconId}.rgba")))
            {
                int fallback = iconId - 2000000;
                Console.WriteLine($"Original icon unavailable {row[2]} {fallback}");
                if (!File.Exists(Path.Combine(iconsDir, $"{fallback}.rgba")))
                    throw new InvalidDataException($"Missing icon for {row[2]}");
                row[1] = fallback.ToString();
            }
            outLines.Add(string.Join('\t', row));
        }
        File.WriteAllText(detailsPath, string.Join('\n', outLines) + "\n", new UTF8Encoding(false));

        foreach (string dds in Directory.GetFiles(atlasDir, "*.dds"))
            File.Delete(dds);
    }

    // ==================== 2. Replaces extensions/shs/Icons.py ====================
    static void CropShsIcons(string workDir, string outputDir)
    {
        Directory.CreateDirectory(outputDir);
        var found = new HashSet<int>();
        foreach (string layoutPath in Directory.GetFiles(workDir, "*.layout"))
        {
            string ddsPath = Path.ChangeExtension(layoutPath, ".dds");
            using var atlas = DecodeDds(ddsPath);
            var root = XDocument.Load(layoutPath).Root!;
            foreach (var tile in root.Elements())
            {
                string name = (string)tile.Attribute("name")!;
                int key = int.Parse(name.Substring(name.Length - 9, 5));
                int x = int.Parse((string)tile.Attribute("x")!);
                int y = int.Parse((string)tile.Attribute("y")!);
                int w = int.Parse((string)tile.Attribute("width")!);
                int h = int.Parse((string)tile.Attribute("height")!);
                if (found.Contains(key) || w != 160 || h != 160 || x + w > atlas.Width || y + h > atlas.Height)
                    throw new InvalidDataException($"Invalid SHS icon tile {key}");
                using var icon = atlas.Clone(ctx => ctx.Crop(new Rectangle(x, y, w, h)));
                byte[] raw = ToRawRgba(icon);
                bool anyNonZero = false;
                for (int i = 0; i < raw.Length; i++)
                    if (raw[i] != 0) { anyNonZero = true; break; }
                if (!anyNonZero)
                    throw new InvalidDataException($"Empty SHS icon {key}");
                File.WriteAllBytes(Path.Combine(outputDir, $"{key}.rgba"), raw);
                found.Add(key);
            }
        }
        var expected046 = Enumerable.Range(45001, 3).ToHashSet();
        var expected050 = Enumerable.Range(45001, 9).ToHashSet();
        if (!found.SetEquals(expected046) && !found.SetEquals(expected050))
            throw new InvalidDataException($"SHS icon set mismatch: got {string.Join(',', found)}");
    }

    // ==================== 3. Replaces extensions/shs/HudScale.py ====================
    static readonly Dictionary<int, (double X, double Y)[]> ShsPositions = BuildShsPositions();
    static Dictionary<int, (double X, double Y)[]> BuildShsPositions()
    {
        var p402 = new List<(double, double)>
        {
            (-207.65, -66.65), (-45, 113), (-241, -23), (-52, -23), (-45, 12)
        };
        for (int i = 1; i <= 6; i++) p402.Add((-52 + i / 20.0, -23 - i / 20.0));
        return new Dictionary<int, (double, double)[]>
        {
            [392] = new[] { (-45.0, 113.0), (-45.0, 12.0), (-52.0, -23.0), (-241.0, -23.0), (-153.0, 5.0), (-300.95, -256.6) },
            [402] = p402.ToArray(),
            [449] = new[] { (118.75, -36.1), (147.3, -35.8), (147.3, -53.85), (147.3, -71.9), (147.3, -71.9), (86.55, 10.85), (65.0, -44.0) },
        };
    }

    static string SignedBits(int v, int w)
    {
        uint mask = (w == 32) ? uint.MaxValue : ((1u << w) - 1u);
        uint u = unchecked((uint)v) & mask;
        return Convert.ToString(u, 2).PadLeft(w, '0');
    }

    static int BitLength(int v)
    {
        uint u = (uint)Math.Abs(v);
        int bits = 0;
        while (u > 0) { bits++; u >>= 1; }
        return bits;
    }

    static byte[] RewriteMatrix(ReadOnlySpan<byte> data, (double X, double Y) pos, bool mirror)
    {
        var sb = new StringBuilder(128);
        int take = Math.Min(16, data.Length);
        for (int i = 0; i < take; i++)
            sb.Append(Convert.ToString(data[i], 2).PadLeft(8, '0'));
        string bits = sb.ToString();
        if (bits[0] != '1') throw new InvalidDataException("Missing scale");
        int off = 6 + 2 * Convert.ToInt32(bits.Substring(1, 5), 2);
        int shift = bits[off] == '0' ? off + 1 : off + 6 + 2 * Convert.ToInt32(bits.Substring(off + 1, 5), 2);
        int end = (shift + 5 + 2 * Convert.ToInt32(bits.Substring(shift, 5), 2) + 7) / 8;

        // Python round() uses bankers rounding (MidpointRounding.ToEven)
        int x = (int)Math.Round(pos.X * 20.0, MidpointRounding.ToEven);
        int y = (int)Math.Round(pos.Y * 20.0, MidpointRounding.ToEven);
        int n = Math.Max(BitLength(x), BitLength(y)) + 1;

        string scale = mirror
            ? "1" + SignedBits(18, 5) + SignedBits(-65536, 18) + SignedBits(65536, 18)
            : "0";
        string outBits = scale + bits.Substring(off, shift - off) + SignedBits(n, 5) + SignedBits(x, n) + SignedBits(y, n);
        int paddedLen = ((outBits.Length + 7) / 8) * 8;
        outBits = outBits.PadRight(paddedLen, '0');
        int byteCount = paddedLen / 8;

        byte[] result = new byte[byteCount + (data.Length - end)];
        for (int i = 0; i < byteCount; i++)
            result[i] = Convert.ToByte(outBits.Substring(i * 8, 8), 2);
        data.Slice(end).CopyTo(result.AsSpan(byteCount));
        return result;
    }

    static byte[] RewriteGfxTags(ReadOnlySpan<byte> buf, int? sprite, HashSet<int> seen)
    {
        int offset = 0, count = 0;
        Span<byte> hdr = stackalloc byte[6];
        using var ms = new MemoryStream(buf.Length + 64);
        while (offset + 2 <= buf.Length)
        {
            ushort head = BinaryPrimitives.ReadUInt16LittleEndian(buf.Slice(offset, 2));
            offset += 2;
            int kind = head >> 6;
            int size = head & 63;
            if (size == 63)
            {
                size = (int)BinaryPrimitives.ReadUInt32LittleEndian(buf.Slice(offset, 4));
                offset += 4;
            }
            byte[] item = buf.Slice(offset, size).ToArray();
            offset += size;

            if (kind == 39 && sprite == null)
            {
                int child = BinaryPrimitives.ReadUInt16LittleEndian(item.AsSpan(0, 2));
                if (ShsPositions.ContainsKey(child))
                {
                    byte[] inner = RewriteGfxTags(item.AsSpan(4), child, seen);
                    byte[] rebuilt = new byte[4 + inner.Length];
                    Array.Copy(item, 0, rebuilt, 0, 4);
                    Array.Copy(inner, 0, rebuilt, 4, inner.Length);
                    item = rebuilt;
                }
            }
            else if (sprite.HasValue && kind == 26 && (item[0] & 4) != 0)
            {
                int start = 3 + ((item[0] & 2) != 0 ? 2 : 0);
                var (px, py) = ShsPositions[sprite.Value][count];
                double dy = sprite.Value == 449 ? 10.0 : (sprite.Value == 392 && count == 5 ? 60.0 : -12.0);
                byte[] mat = RewriteMatrix(item.AsSpan(start), (px + 32.0, py + dy), sprite.Value == 449 && count == 5);
                byte[] rebuilt = new byte[start + mat.Length];
                Array.Copy(item, 0, rebuilt, 0, start);
                Array.Copy(mat, 0, rebuilt, start, mat.Length);
                item = rebuilt;
                count++;
            }

            if ((head & 63) == 63 || item.Length >= 63)
            {
                BinaryPrimitives.WriteUInt16LittleEndian(hdr.Slice(0, 2), (ushort)(kind * 64 + 63));
                BinaryPrimitives.WriteUInt32LittleEndian(hdr.Slice(2, 4), (uint)item.Length);
                ms.Write(hdr);
            }
            else
            {
                BinaryPrimitives.WriteUInt16LittleEndian(hdr.Slice(0, 2), (ushort)(kind * 64 + item.Length));
                ms.Write(hdr.Slice(0, 2));
            }
            ms.Write(item);
            if (kind == 0) break;
        }
        if (sprite.HasValue)
        {
            if (count != ShsPositions[sprite.Value].Length)
                throw new InvalidDataException($"Sprite {sprite.Value} count mismatch: {count}");
            seen.Add(sprite.Value);
        }
        if (offset < buf.Length)
            ms.Write(buf.Slice(offset));
        return ms.ToArray();
    }

    static void ShsHudScale(string sourcePath, string targetPath, bool verifyOnly)
    {
        byte[] data = File.ReadAllBytes(sourcePath);
        string sha = Convert.ToHexString(SHA256.HashData(data)).ToLowerInvariant();
        if (sha != "dee09e5fc79c020f6c76aab55276f2501c75f088d8a771ac3049e6ef843314e0")
            throw new InvalidDataException("Unsupported SHS HUD");
        var seen = new HashSet<int>();
        byte[] tail = RewriteGfxTags(data.AsSpan(22), null, seen);
        if (!seen.SetEquals(ShsPositions.Keys))
            throw new InvalidDataException("Missing sprites in SHS HUD");
        byte[] result = new byte[22 + tail.Length];
        Array.Copy(data, 0, result, 0, 22);
        Array.Copy(tail, 0, result, 22, tail.Length);
        BinaryPrimitives.WriteUInt32LittleEndian(result.AsSpan(4, 4), (uint)result.Length);
        if (verifyOnly)
        {
            byte[] actual = File.ReadAllBytes(targetPath);
            if (!actual.AsSpan().SequenceEqual(result))
                throw new InvalidDataException("Scaled HUD mismatch");
        }
        else
        {
            Directory.CreateDirectory(Path.GetDirectoryName(targetPath)!);
            File.WriteAllBytes(targetPath, result);
        }
    }

    // ==================== 4. Replaces extensions/pools/Check.py ====================
    static void Check(bool ok, string msg) { if (!ok) throw new InvalidDataException(msg); }
    static List<string[]> ReadPipeTable(string path) =>
        File.ReadAllLines(path, Encoding.UTF8)
            .Select(l => l.TrimStart('\uFEFF'))
            .Where(l => !string.IsNullOrEmpty(l))
            .Select(l => l.Split('|'))
            .ToList();

    static void VerifyPools(string pack, string folder, string poolsDir)
    {
        string[] parts = pack.Split('-');
        string scene = Path.Combine(folder, "scene-assets");
        string profile = Path.Combine(folder, "preview.me3");
        var candidates = File.Exists(profile)
            ? Regex.Matches(File.ReadAllText(profile), @"(?im)^\s*path\s*=\s*['""](erdtree_tower_preview_v[0-9]+\.dll)['""]")
                .Select(match => match.Groups[1].Value)
            : Directory.EnumerateFiles(folder, "erdtree_tower_preview_v*.dll")
                .Select(Path.GetFileName).Where(name => Regex.IsMatch(name!, @"^erdtree_tower_preview_v[0-9]+\.dll$"));
        var modules = candidates.Distinct(StringComparer.OrdinalIgnoreCase).ToArray();
        Check(modules.Length == 1, "Missing or ambiguous preview module in " + folder);
        byte[] runtime = File.ReadAllBytes(Path.Combine(folder, modules[0]!));
        bool universal = runtime.AsSpan().IndexOf("ASSETS_ROOT scene_assets="u8) >= 0;

        foreach (string name in new[] { "shop-catalog.txt", "shop-extras.txt", "reward-catalog.txt", "enemy-pools.txt", "boss-pool.txt", "party-pool-slots.tsv", "expansion-encounters.tsv" })
        {
            byte[] data = File.ReadAllBytes(Path.Combine(scene, name));
            Check(data.Length > 0, "Empty runtime table: " + name);
            if (!universal)
                Check(runtime.AsSpan().IndexOf(data) >= 0, "DLL mismatch: " + name);
        }

        var stock = ReadPipeTable(Path.Combine(scene, "shop-catalog.txt"));
        var extras = ReadPipeTable(Path.Combine(scene, "shop-extras.txt"));
        foreach (var s in ReadPipeTable(Path.Combine(poolsDir, "supplies.tsv")))
        {
            string key = s[0], group = s[1], price = s[2], zh = s[3];
            var rows = extras.Where(r => r.Length >= 3 && r[1] == "3" && r[2] == key).ToList();
            if (parts.Contains("erte"))
            {
                string[] expected = { group, "3", key, price, group == "grease" ? "1" : "-1", zh };
                Check(rows.Count == 1 && rows[0].SequenceEqual(expected), "Supply mismatch: " + key);
            }
            else
            {
                Check(rows.Count == 0, "Unexpected supply: " + key);
            }
        }

        var weapons = new Dictionary<string, int>();
        foreach (var r in stock.Where(r => r[0] == "0"))
            weapons[r[1]] = weapons.GetValueOrDefault(r[1]) + 1;
        foreach (var r in extras.Where(r => r[1] == "0"))
            weapons[r[2]] = weapons.GetValueOrDefault(r[2]) + 1;

        var changes = ReadPipeTable(Path.Combine(folder, "changes.tsv"));
        foreach (var c in changes)
        {
            if (c[0] == "weapon")
                Check(weapons.GetValueOrDefault(c[1]) == (c[1] == "180000" ? 0 : 1), "Invalid offer: " + c[2]);
        }
        Check(stock.Count == stock.Select(r => r[0] + "|" + r[1]).Distinct().Count(), "Duplicate stock");

        var expectedEnc = ReadPipeTable(Path.Combine(poolsDir, "encounters.tsv"))
            .Where(r => parts.Contains(r[0])).ToList();
        var actors = ReadPipeTable(Path.Combine(scene, "expansion-encounters.tsv"));
        Check(actors.Count == expectedEnc.Count, $"Encounter count {actors.Count} != {expectedEnc.Count}");

        var field = ReadPipeTable(Path.Combine(scene, "enemy-pools.txt")).Skip(281).ToList();
        var bosses = ReadPipeTable(Path.Combine(scene, "boss-pool.txt")).Skip(172).ToList();
        var slots = ReadPipeTable(Path.Combine(scene, "party-pool-slots.tsv"));
        Check(field.Count + bosses.Count == actors.Count, "Roster count");
        for (int i = 0; i < slots.Count; i++)
            Check(int.Parse(slots[i][5]) == 48040000 + i, "Slot overlap");

        int start = 540;
        for (int i = 0; i < expectedEnc.Count; i++)
        {
            var row = expectedEnc[i];
            var actor = actors[i];
            string origin = row[0], act = row[1], role = row[2], model = row[3], source = row[4], ai = row[5], dlc = row[7], zh = row[8], tw = row[9], en = row[10];
            if (origin == "convergence")
            {
                string scriptPath = Path.Combine(scene, "action", "script", $"c{int.Parse(model):D4}.hks");
                Check(File.Exists(scriptPath) && new FileInfo(scriptPath).Length > 0, $"Missing actor script: c{int.Parse(model):D4}.hks ({zh})");
            }
            string npc = actor[1];
            Check(actor.SequenceEqual(new[] { model, npc, role, zh, en, tw }) && model != "8132", "Wrong actor: " + zh);
            if (role == "boss")
            {
                var entry = bosses.First(r => r[3] == model);
                Check(entry[0] == act && entry[4] == source && entry[5] == ai && entry[10] == "pool"
                    && entry[8].EndsWith("_dlc") == (dlc == "1") && int.Parse(npc) == 950000002 + 2 * int.Parse(entry[2]), zh);
            }
            else
            {
                var entry = field.First(r => r[2] == model);
                Check(entry[0] == act && entry[1] == role && entry[6] == "ext" && entry[7] == source && entry[8] == ai
                    && entry[5] == (dlc == "1" ? "dlc" : "party") && int.Parse(npc) == 900000000 + int.Parse(source), zh);
            }
            int copies = role == "weak" ? 4 : role == "elite" ? 3 : 1;
            for (int c = 0; c < copies; c++)
            {
                Check(slots[start].Take(5).SequenceEqual(new[] { act, npc, model, ai, c.ToString() }), "Party slot: " + zh);
                start++;
            }
        }
        Check(start == slots.Count && slots.Count <= 600, $"Slot count {start}/{slots.Count}");
        Console.WriteLine($"{pack} verified: {field.Count} field, {bosses.Count} bosses, {start} party slots");
    }

    // ==================== 5. Replaces extensions/VerifyCombination.py ====================
    static void VerifyCombo(string baseDir, string pack, string path)
    {
        var codes = new Dictionary<string, string>
        {
            ["erte-convergence"] = "ERC", ["erte-shs"] = "ERS", ["convergence-shs"] = "CS", ["erte-convergence-shs"] = "ECS"
        };
        var tags = new Dictionary<string, uint>
        {
            ["weapon"] = 0, ["armor"] = 1, ["talisman"] = 2, ["sorcery"] = 4, ["incantation"] = 4
        };
        var playerScripts = new Dictionary<string, string[]>
        {
            ["erte"] = new[] { "1f23ba36b0fc5901c1da97ab23869dc41d7eb1cae8fa1960327b4b36b28fe007" },
            ["shs"] = new[] { "385811537d45077259be4877e663a771e03e9d2983e79dfa8ec850b8432bd1d5", "18f3a0f5d7b44ebc98011d83280910a3f7fc110446c52ef6fbaec3ed63297929" },
            ["erte-shs"] = new[] { "8888b31fe15f050c500d1ed598e4d32c7716c25ce218bfbd579ee901d0971076", "d7a22c43fcaa3bbe371d47fba7c3c2c7d9820c201bfff825a0485d4cff127dcc" },
            ["convergence-shs"] = new[] { "3b780bc813beb02159e1c39ed85bb8415044a86d9394dacb7c1617e4919c5653", "73a70a76cea78707e4e5d5154727652699de2945418db3d43962b97cbdb87600" },
        };
        static string ShaHex(string p) => Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(p))).ToLowerInvariant();
        static string[] ReadLines(string p) => File.ReadAllLines(p, Encoding.UTF8).Select(l => l.TrimStart('\uFEFF')).ToArray();

        string[] parts = pack.Split('-');
        string primaryName = parts.Contains("shs") ? "shs" : "erte";
        string primary = Path.Combine(baseDir, primaryName);

        if (parts.Contains("erte") && parts.Contains("convergence"))
        {
            var routes = ReadLines(Path.Combine(path, "weapon-routing.tsv")).Where(l => !string.IsNullOrEmpty(l)).Select(l => l.Split('\t')).ToList();
            Check(routes.Count > 0 && routes.Select(r => r[0]).Distinct().Count() == routes.Count, "weapon routing");
        }

        string profile = File.ReadAllText(Path.Combine(path, "preview.me3"), Encoding.UTF8);
        var saves = Regex.Matches(profile, @"(?m)^savefile\s*=\s*""(.+)""").Select(m => m.Groups[1].Value.Trim()).ToList();
        Check(saves.Count == 1 && saves[0] == "ER_TOWER_" + codes[pack] + ".sl2", "savefile");
        Check(profile.Contains("start_online = false"), "online");
        foreach (Match m in Regex.Matches(profile, @"(?m)^path\s*=\s*['""]([^'""]+)['""]"))
            Check(File.Exists(Path.Combine(path, m.Groups[1].Value)) || Directory.Exists(Path.Combine(path, m.Groups[1].Value)), m.Groups[1].Value);

        string scriptRel = Path.Combine("scene-assets", "action", "script", "c0000.hks");
        Check(playerScripts[primaryName].Contains(ShaHex(Path.Combine(primary, scriptRel))), "unsupported primary player script");
        string sourceAssets = Path.Combine(primary, "scene-assets");
        string targetAssets = Path.Combine(path, "scene-assets");
        void Same(string item) => Check(ShaHex(Path.Combine(sourceAssets, item)) == ShaHex(Path.Combine(targetAssets, item)), item);
        Same("menu/01_000_fe.gfx");
        if (parts.Contains("erte") && parts.Contains("convergence"))
            CombatGraph.Check(sourceAssets, targetAssets, pack);
        else
        {
            Check(playerScripts[pack].Contains(ShaHex(Path.Combine(path, scriptRel))), scriptRel);
            Same("chr/c0000.behbnd.dcx");
        }

        var sourceCounts = new Dictionary<(string, string), int>();
        foreach (string part in parts)
        {
            foreach (string line in ReadLines(Path.Combine(baseDir, part, "changes.tsv")).Where(l => !string.IsNullOrEmpty(l)))
            {
                var p = line.Split('|', 3);
                var key = (p[0], p[2]);
                sourceCounts[key] = sourceCounts.GetValueOrDefault(key) + 1;
            }
        }
        var changes = ReadLines(Path.Combine(path, "changes.tsv")).Where(l => !string.IsNullOrEmpty(l)).ToArray();
        var comboCounts = new Dictionary<(string, string), int>();
        foreach (string line in changes)
        {
            var p = line.Split('|', 3);
            var key = (p[0], p[2]);
            comboCounts[key] = comboCounts.GetValueOrDefault(key) + 1;
        }
        Check(comboCounts.Count == sourceCounts.Count && comboCounts.All(kv => sourceCounts.GetValueOrDefault(kv.Key) == kv.Value), "lost or changed rewards");

        var catalog = ReadLines(Path.Combine(path, "scene-assets", "reward-catalog.txt")).ToHashSet();
        Check(changes.All(c => catalog.Contains(c)), "missing catalog entry");

        var details = new Dictionary<uint, string[]>();
        foreach (string line in ReadLines(Path.Combine(path, "scene-assets", "reward-details.tsv")).Where(l => !string.IsNullOrEmpty(l)))
        {
            var fields = line.Split('\t');
            Check(fields.Length == 7, line.Substring(0, Math.Min(80, line.Length)));
            uint key = uint.Parse(fields[0]);
            Check(details.TryAdd(key, fields), $"duplicate detail {key}");
        }

        string? dllPath = Directory.EnumerateFiles(path, "erdtree_tower_preview*.dll")
            .OrderByDescending(f => f, StringComparer.OrdinalIgnoreCase)
            .FirstOrDefault();
        Check(dllPath != null && File.Exists(dllPath), "missing erdtree_tower_preview DLL");
        byte[] dll = File.ReadAllBytes(dllPath!);
        bool universal = dll.AsSpan().IndexOf("ASSETS_ROOT scene_assets="u8) >= 0;
        if (!universal)
        {
            byte[] catBytes = File.ReadAllBytes(Path.Combine(path, "scene-assets", "reward-catalog.txt"));
            Check(dll.AsSpan().IndexOf(catBytes) >= 0, "DLL catalog mismatch");
        }

        var seen = new HashSet<uint>();
        foreach (string line in changes)
        {
            var p = line.Split('|', 3);
            uint key = uint.Parse(p[1]) | (tags[p[0]] << 28);
            Check(seen.Add(key) && details[key][2] == p[2], $"ID or name mismatch {key} {p[2]}");
            string iconPath = Path.Combine(path, "scene-assets", "reward-icons", details[key][1] + ".rgba");
            Check(File.Exists(iconPath) && new FileInfo(iconPath).Length == 160 * 160 * 4, iconPath);
        }
        Console.WriteLine($"{pack}: {seen.Count} rewards verified, isolated profile, assets and DLL OK");
    }

    // ==================== 6. Entry-level TPF / BND4 Delta Pack & Restore ====================
    static string Sha256Hex(byte[] data) => Convert.ToHexString(SHA256.HashData(data));

    static void MakeTpfDelta(string basePath, string targetPath, string deltaPath)
    {
        var bt = TPF.Read(basePath);
        var tt = TPF.Read(targetPath);
        var baseMap = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        foreach (var t in bt.Textures) baseMap[t.Name] = Sha256Hex(t.Bytes);
        var delta = new TPF { Platform = tt.Platform, Encoding = tt.Encoding, Flag2 = tt.Flag2 };
        foreach (var t in tt.Textures)
        {
            if (!baseMap.TryGetValue(t.Name, out var h) || h != Sha256Hex(t.Bytes))
                delta.Textures.Add(t);
        }
        Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(deltaPath))!);
        delta.Write(deltaPath);
        Console.WriteLine($"TPF delta: {delta.Textures.Count}/{tt.Textures.Count} textures -> {new FileInfo(deltaPath).Length / 1048576.0:F2} MB");
    }

    static void ApplyTpfDelta(string basePath, string deltaPath, string outPath)
    {
        var bt = TPF.Read(basePath);
        var dt = TPF.Read(deltaPath);
        var byName = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        for (int i = 0; i < bt.Textures.Count; i++) byName[bt.Textures[i].Name] = i;
        foreach (var t in dt.Textures)
        {
            if (byName.TryGetValue(t.Name, out int idx)) bt.Textures[idx] = t;
            else { byName[t.Name] = bt.Textures.Count; bt.Textures.Add(t); }
        }
        Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(outPath))!);
        string tmp = outPath + ".delta-tmp";
        bt.Write(tmp);
        var verify = TPF.Read(tmp);
        Check(verify.Textures.Count == bt.Textures.Count, "TPF restore count mismatch");
        File.Move(tmp, outPath, overwrite: true);
        Console.WriteLine($"TPF restored: {Path.GetFileName(outPath)} ({verify.Textures.Count} textures)");
    }

    static void MakeBndDelta(string basePath, string targetPath, string deltaPath)
    {
        var bb = BND4.Read(basePath);
        var tb = BND4.Read(targetPath);
        var baseMap = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        foreach (var f in bb.Files) baseMap[f.Name] = Sha256Hex(f.Bytes);
        var delta = new BND4
        {
            Version = tb.Version,
            Format = tb.Format,
            Unicode = tb.Unicode,
            Extended = tb.Extended,
            BitBigEndian = tb.BitBigEndian,
            BigEndian = tb.BigEndian,
        };
        foreach (var f in tb.Files)
        {
            if (!baseMap.TryGetValue(f.Name, out var h) || h != Sha256Hex(f.Bytes))
                delta.Files.Add(f);
        }
        Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(deltaPath))!);
        delta.Write(deltaPath);
        Console.WriteLine($"BND4 delta: {delta.Files.Count}/{tb.Files.Count} files -> {new FileInfo(deltaPath).Length / 1048576.0:F2} MB");
    }

    static void ApplyBndDelta(string basePath, string deltaPath, string outPath)
    {
        var bb = BND4.Read(basePath);
        var db = BND4.Read(deltaPath);
        var byName = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        var usedIds = new HashSet<int>();
        int maxId = 0;
        for (int i = 0; i < bb.Files.Count; i++)
        {
            byName[bb.Files[i].Name] = i;
            usedIds.Add(bb.Files[i].ID);
            if (bb.Files[i].ID > maxId) maxId = bb.Files[i].ID;
        }
        foreach (var f in db.Files)
        {
            if (byName.TryGetValue(f.Name, out int idx))
            {
                bb.Files[idx].Bytes = f.Bytes;
            }
            else
            {
                int newId = usedIds.Add(f.ID) ? f.ID : ++maxId;
                while (newId != f.ID && !usedIds.Add(newId)) newId = ++maxId;
                f.ID = newId;
                byName[f.Name] = bb.Files.Count;
                bb.Files.Add(f);
            }
        }
        bb.Files.Sort((a, b) => a.ID.CompareTo(b.ID));
        Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(outPath))!);
        string tmp = outPath + ".delta-tmp";
        bb.Write(tmp);
        var verify = BND4.Read(tmp);
        Check(verify.Files.Count == bb.Files.Count, "BND4 restore count mismatch");
        File.Move(tmp, outPath, overwrite: true);
        Console.WriteLine($"BND4 restored: {Path.GetFileName(outPath)} ({verify.Files.Count} files)");
    }
}
