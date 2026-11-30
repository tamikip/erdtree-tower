using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml.Linq;
using SoulsFormats;

// 武器品质背景贴图（方案 A · 圣环铭刻碑框）：
// 按 scene-assets/weapon-bg-icons.tsv（由 scene-builder/weapon_bg.py 生成）把全部 478 把基础武器图标
// 叠上 4 档品质底图（scene-assets/weapon-bg/weapon-bg-{0..3}.rgba）及武器暗影，压缩为 BC7（DX10，同原版 SB_Icon_00），
// 编为 SB_Icon_TowerWeapons_00..NN（每张 4096×2048，24×12 = 288 个 160×160 图标，164px 间距留 4px 防溢边）。
// - weapon-bg-menu：写入 menu/hi、low 的 01_common.tpf.dcx / 01_common.sblytbnd.dcx（需要 Oodle，Windows），
//   并写出 weapon-bg/menu-ready.txt 供原生 DLL 确认菜单图集已就绪。
// - weapon-bg-patch：可选静态改写 regulation.bin 里全部词条与奖励武器的 iconId（原生 DLL 检测到 menu-ready.txt 也会在运行时自动切换）。
static class WeaponBgAssets {
    public const int IconBase = 50000;
    const string AtlasPrefix = "SB_Icon_TowerWeapons_";
    const int Size = 160;
    const int Cell = 164;
    const int Cols = 24;
    const int Rows = 12;
    const int PerAtlas = Cols * Rows;
    const int AtlasW = 4096;
    const int AtlasH = 2048;

    static readonly int[] W16 = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

    static Dictionary<int, int[]> LoadMap(string input) {
        var path = Path.Combine(input, "weapon-bg-icons.tsv");
        if (!File.Exists(path)) throw new Exception("Missing weapon-bg-icons.tsv: run python3 scene-builder/weapon_bg.py first");
        var map = new Dictionary<int, int[]>();
        foreach (var raw in File.ReadAllLines(path)) {
            if (string.IsNullOrWhiteSpace(raw)) continue;
            var p = raw.Split('\t');
            if (p.Length != 5) throw new Exception($"Invalid weapon-bg-icons.tsv row: {raw}");
            var baseIcon = int.Parse(p[0]);
            map[baseIcon] = [int.Parse(p[1]), int.Parse(p[2]), int.Parse(p[3]), int.Parse(p[4])];
        }
        return map;
    }

    static byte[][] LoadBackgrounds(string input) {
        var bgs = new byte[4][];
        for (int t = 0; t < 4; t++) {
            var p = Path.Combine(input, "weapon-bg", $"weapon-bg-{t}.rgba");
            if (!File.Exists(p)) throw new Exception($"Missing weapon background tile: {p}");
            bgs[t] = File.ReadAllBytes(p);
            if (bgs[t].Length != Size * Size * 4) throw new Exception($"Invalid weapon background size: {p}");
        }
        return bgs;
    }

    // 3 次可分离盒式模糊近似 sigma≈3.0 的武器暗影，再按 Porter-Duff Source-Over 依次叠底图 -> 暗影 -> 武器
    static byte[] Composite(byte[] bg, byte[] weapon) {
        var alpha = new float[Size * Size];
        for (int i = 0; i < Size * Size; i++) alpha[i] = weapon[i * 4 + 3] / 255f;
        var tmp = new float[Size * Size];
        for (int pass = 0; pass < 3; pass++) {
            for (int y = 0; y < Size; y++) {
                int row = y * Size;
                for (int x = 0; x < Size; x++) {
                    float sum = 0f;
                    for (int dx = -2; dx <= 2; dx++) {
                        int sx = Math.Clamp(x + dx, 0, Size - 1);
                        sum += alpha[row + sx];
                    }
                    tmp[row + x] = sum / 5f;
                }
            }
            for (int y = 0; y < Size; y++) {
                int row = y * Size;
                for (int x = 0; x < Size; x++) {
                    float sum = 0f;
                    for (int dy = -2; dy <= 2; dy++) {
                        int sy = Math.Clamp(y + dy, 0, Size - 1);
                        sum += tmp[sy * Size + x];
                    }
                    alpha[row + x] = sum / 5f;
                }
            }
        }

        var dst = new byte[Size * Size * 4];
        Buffer.BlockCopy(bg, 0, dst, 0, dst.Length);
        static void Over(byte[] buf, int o, float sr, float sg, float sb, float sa) {
            if (sa <= 0f) return;
            float da = buf[o + 3] / 255f;
            float oa = sa + da * (1f - sa);
            if (oa <= 1e-6f) return;
            float inv = 1f / oa;
            float dr = buf[o] / 255f, dg = buf[o + 1] / 255f, db = buf[o + 2] / 255f;
            buf[o] = (byte)Math.Clamp(MathF.Round((sr * sa + dr * da * (1f - sa)) * inv * 255f), 0, 255);
            buf[o + 1] = (byte)Math.Clamp(MathF.Round((sg * sa + dg * da * (1f - sa)) * inv * 255f), 0, 255);
            buf[o + 2] = (byte)Math.Clamp(MathF.Round((sb * sa + db * da * (1f - sa)) * inv * 255f), 0, 255);
            buf[o + 3] = (byte)Math.Clamp(MathF.Round(oa * 255f), 0, 255);
        }

        for (int y = 0; y < Size; y++) {
            for (int x = 0; x < Size; x++) {
                int o = (y * Size + x) * 4;
                if (y >= 2) {
                    float sa = alpha[(y - 2) * Size + x] * 0.62f;
                    Over(dst, o, 6f / 255f, 5f / 255f, 8f / 255f, sa);
                }
                float wa = weapon[o + 3] / 255f;
                Over(dst, o, weapon[o] / 255f, weapon[o + 1] / 255f, weapon[o + 2] / 255f, wa);
            }
        }
        return dst;
    }

    // BC7 mode 6 块编码（单分区 RGBA，7 位端点 + 共享 p 位 + 4 位索引；与原版 DXGI_FORMAT_BC7_UNORM / TPF format 102 完全一致）
    static void EncodeBc7Block(ReadOnlySpan<byte> atlasRgba, int atlasW, int bx, int by, Span<byte> outBlock) {
        Span<int> px = stackalloc int[64];
        bool allZeroA = true;
        for (int dy = 0; dy < 4; dy++) {
            int rowOff = ((by + dy) * atlasW + bx) * 4;
            for (int dx = 0; dx < 4; dx++) {
                int k = (dy * 4 + dx) * 4;
                int o = rowOff + dx * 4;
                px[k] = atlasRgba[o];
                px[k + 1] = atlasRgba[o + 1];
                px[k + 2] = atlasRgba[o + 2];
                int a = atlasRgba[o + 3];
                px[k + 3] = a;
                if (a != 0) allZeroA = false;
            }
        }
        if (allZeroA) {
            outBlock.Clear();
            outBlock[0] = 0x40;
            return;
        }

        Span<double> mean = stackalloc double[4];
        for (int k = 0; k < 16; k++)
            for (int c = 0; c < 4; c++) mean[c] += px[k * 4 + c];
        for (int c = 0; c < 4; c++) mean[c] /= 16.0;

        Span<double> d = stackalloc double[64];
        for (int k = 0; k < 16; k++)
            for (int c = 0; c < 4; c++) d[k * 4 + c] = px[k * 4 + c] - mean[c];

        Span<double> cov = stackalloc double[16];
        for (int i = 0; i < 4; i++)
            for (int j = 0; j < 4; j++) {
                double s = 0;
                for (int k = 0; k < 16; k++) s += d[k * 4 + i] * d[k * 4 + j];
                cov[i * 4 + j] = s;
            }

        Span<double> axis = [1.0, 1.0, 1.0, 1.0];
        Span<double> vec = stackalloc double[4];
        for (int iter = 0; iter < 8; iter++) {
            double maxAbs = 0;
            for (int i = 0; i < 4; i++) {
                double s = 0;
                for (int j = 0; j < 4; j++) s += cov[i * 4 + j] * axis[j];
                vec[i] = s;
                double ab = Math.Abs(s);
                if (ab > maxAbs) maxAbs = ab;
            }
            if (maxAbs < 1e-9) break;
            for (int i = 0; i < 4; i++) axis[i] = vec[i] / maxAbs;
        }

        double lo = double.PositiveInfinity, hi = double.NegativeInfinity, nn = 0;
        for (int c = 0; c < 4; c++) nn += axis[c] * axis[c];
        if (nn == 0) nn = 1.0;
        for (int k = 0; k < 16; k++) {
            double t = 0;
            for (int c = 0; c < 4; c++) t += d[k * 4 + c] * axis[c];
            if (t < lo) lo = t;
            if (t > hi) hi = t;
        }

        Span<double> c0 = stackalloc double[4];
        Span<double> c1 = stackalloc double[4];
        for (int c = 0; c < 4; c++) {
            c0[c] = Math.Clamp(mean[c] + axis[c] * lo / nn, 0.0, 255.0);
            c1[c] = Math.Clamp(mean[c] + axis[c] * hi / nn, 0.0, 255.0);
        }

        Span<int> bq0 = stackalloc int[4], bq1 = stackalloc int[4], bidx = stackalloc int[16];
        int bp0 = 0, bp1 = 0;
        double bestErr = TryEnds(px, c0, c1, bq0, out bp0, bq1, out bp1, bidx);

        Span<double> e0 = stackalloc double[4], e1 = stackalloc double[4];
        Span<int> tq0 = stackalloc int[4], tq1 = stackalloc int[4], tidx = stackalloc int[16];
        for (int iter = 0; iter < 2; iter++) {
            if (!FitEndpoints(px, bidx, e0, e1)) break;
            double candErr = TryEnds(px, e0, e1, tq0, out int tp0, tq1, out int tp1, tidx);
            if (candErr >= bestErr) break;
            bestErr = candErr;
            tq0.CopyTo(bq0); tq1.CopyTo(bq1); tidx.CopyTo(bidx);
            bp0 = tp0; bp1 = tp1;
        }

        if (bidx[0] >= 8) {
            for (int c = 0; c < 4; c++) (bq0[c], bq1[c]) = (bq1[c], bq0[c]);
            (bp0, bp1) = (bp1, bp0);
            for (int k = 0; k < 16; k++) bidx[k] = 15 - bidx[k];
        }

        UInt128 bits = (UInt128)1 << 6;
        int pos = 7;
        for (int c = 0; c < 4; c++) {
            bits |= (UInt128)(uint)bq0[c] << pos; pos += 7;
            bits |= (UInt128)(uint)bq1[c] << pos; pos += 7;
        }
        bits |= (UInt128)(uint)bp0 << pos; pos += 1;
        bits |= (UInt128)(uint)bp1 << pos; pos += 1;
        for (int k = 0; k < 16; k++) {
            bits |= (UInt128)(uint)bidx[k] << pos;
            pos += k == 0 ? 3 : 4;
        }

        ulong lo64 = (ulong)bits;
        ulong hi64 = (ulong)(bits >> 64);
        BitConverter.TryWriteBytes(outBlock[..8], lo64);
        BitConverter.TryWriteBytes(outBlock[8..16], hi64);
    }

    static void QuantizeEndpoint(ReadOnlySpan<double> c, Span<int> qOut, out int pOut, Span<int> vOut) {
        double bestE = double.PositiveInfinity;
        pOut = 0;
        Span<int> q = stackalloc int[4], v = stackalloc int[4];
        for (int p = 0; p < 2; p++) {
            double e = 0;
            for (int k = 0; k < 4; k++) {
                int qk = Math.Clamp((int)Math.Round((c[k] - p) * 0.5, MidpointRounding.ToEven), 0, 127);
                int vk = qk * 2 + p;
                q[k] = qk; v[k] = vk;
                double diff = vk - c[k];
                e += diff * diff;
            }
            if (e < bestE) {
                bestE = e; pOut = p;
                q.CopyTo(qOut); v.CopyTo(vOut);
            }
        }
    }

    static double TryEnds(ReadOnlySpan<int> px, ReadOnlySpan<double> c0, ReadOnlySpan<double> c1,
        Span<int> q0, out int p0, Span<int> q1, out int p1, Span<int> idx) {
        Span<int> v0 = stackalloc int[4], v1 = stackalloc int[4], pal = stackalloc int[64];
        QuantizeEndpoint(c0, q0, out p0, v0);
        QuantizeEndpoint(c1, q1, out p1, v1);
        for (int i = 0; i < 16; i++) {
            int w = W16[i];
            for (int c = 0; c < 4; c++) pal[i * 4 + c] = ((64 - w) * v0[c] + w * v1[c] + 32) >> 6;
        }
        double tot = 0;
        for (int k = 0; k < 16; k++) {
            int r = px[k * 4], g = px[k * 4 + 1], b = px[k * 4 + 2], a = px[k * 4 + 3];
            double aw = 0.25 + a / 255.0;
            double be = double.PositiveInfinity;
            int bi = 0;
            for (int i = 0; i < 16; i++) {
                int dr = r - pal[i * 4], dg = g - pal[i * 4 + 1], db = b - pal[i * 4 + 2], da = a - pal[i * 4 + 3];
                double e = (dr * dr + dg * dg + db * db) * aw + 2.0 * (da * da);
                if (e < be) { be = e; bi = i; }
            }
            idx[k] = bi;
            tot += be;
        }
        return tot;
    }

    static bool FitEndpoints(ReadOnlySpan<int> px, ReadOnlySpan<int> idx, Span<double> e0, Span<double> e1) {
        double a11 = 0, a12 = 0, a22 = 0;
        for (int k = 0; k < 16; k++) {
            double x = W16[idx[k]] / 64.0;
            double omt = 1.0 - x;
            a11 += omt * omt;
            a12 += omt * x;
            a22 += x * x;
        }
        double det = a11 * a22 - a12 * a12;
        if (Math.Abs(det) < 1e-6) return false;
        for (int ch = 0; ch < 4; ch++) {
            double b1 = 0, b2 = 0;
            for (int k = 0; k < 16; k++) {
                double x = W16[idx[k]] / 64.0;
                double v = px[k * 4 + ch];
                b1 += (1.0 - x) * v;
                b2 += x * v;
            }
            e0[ch] = Math.Clamp((a22 * b1 - a12 * b2) / det, 0.0, 255.0);
            e1[ch] = Math.Clamp((a11 * b2 - a12 * b1) / det, 0.0, 255.0);
        }
        return true;
    }

    static byte[] BuildBc7Dds(byte[] headerTemplate, byte[] atlasRgba, int width, int height) {
        int bxCount = width / 4, byCount = height / 4;
        int dataSize = bxCount * byCount * 16;
        var dds = new byte[148 + dataSize];
        Buffer.BlockCopy(headerTemplate, 0, dds, 0, 148);
        BitConverter.GetBytes((uint)height).CopyTo(dds, 12);
        BitConverter.GetBytes((uint)width).CopyTo(dds, 16);
        BitConverter.GetBytes((uint)dataSize).CopyTo(dds, 20);
        BitConverter.GetBytes(1u).CopyTo(dds, 28); // dwMipMapCount = 1

        Parallel.For(0, byCount, by => {
            for (int bx = 0; bx < bxCount; bx++) {
                int dstOff = 148 + (by * bxCount + bx) * 16;
                EncodeBc7Block(atlasRgba, width, bx * 4, by * 4, dds.AsSpan(dstOff, 16));
            }
        });
        return dds;
    }

    public static void PatchMenu(string input, string output) {
        var map = LoadMap(input);
        var bgs = LoadBackgrounds(input);
        var items = new List<(int framedId, int baseIcon, int tier)>(map.Count * 4);
        foreach (var (baseIcon, framed) in map.OrderBy(kv => kv.Key))
            for (int t = 0; t < 4; t++) items.Add((framed[t], baseIcon, t));
        var framedIds = items.Select(x => x.framedId).ToHashSet();

        // 先定位原版 SB_Icon_00 的 DX10 BC7 头部作为模板
        var refTpf = TPF.Read(Path.Combine(input, "menu", "hi", "01_common.tpf.dcx"));
        var refTex = refTpf.Textures.FirstOrDefault(t => t.Name == "SB_Icon_00")
            ?? throw new Exception("Missing vanilla SB_Icon_00 in menu/hi/01_common.tpf.dcx");
        if (refTex.Bytes.Length < 148 || Encoding.ASCII.GetString(refTex.Bytes, 84, 4) != "DX10" || BitConverter.ToInt32(refTex.Bytes, 128) != 98)
            throw new Exception("Unexpected SB_Icon_00 format (expected DX10 BC7)");
        var headerTemplate = refTex.Bytes[..148];

        int atlasCount = (items.Count + PerAtlas - 1) / PerAtlas;
        var atlases = new List<(string name, byte[] dds, string xml)>(atlasCount);
        var baseCache = new Dictionary<int, byte[]>();
        foreach (var baseIcon in map.Keys) {
            var p = Path.Combine(input, "reward-icons", $"{baseIcon}.rgba");
            var raw = File.ReadAllBytes(p);
            if (raw.Length != Size * Size * 4) throw new Exception($"Invalid base weapon icon: {p}");
            baseCache[baseIcon] = raw;
        }

        for (int a = 0; a < atlasCount; a++) {
            string atlasName = $"{AtlasPrefix}{a:00}";
            var slice = items.Skip(a * PerAtlas).Take(PerAtlas).ToArray();
            var rgba = new byte[AtlasW * AtlasH * 4];
            var xml = new XElement("TextureAtlas", new XAttribute("imagePath", atlasName + ".png"));
            for (int i = 0; i < slice.Length; i++) {
                var (framedId, baseIcon, tier) = slice[i];
                int gx = (i % Cols) * Cell;
                int gy = (i / Cols) * Cell;
                var iconRgba = Composite(bgs[tier], baseCache[baseIcon]);
                for (int y = 0; y < Size; y++)
                    Buffer.BlockCopy(iconRgba, y * Size * 4, rgba, ((gy + y) * AtlasW + gx) * 4, Size * 4);
                xml.Add(new XElement("SubTexture",
                    new XAttribute("name", $"MENU_ItemIcon_{framedId}.png"),
                    new XAttribute("x", gx), new XAttribute("y", gy),
                    new XAttribute("width", Size), new XAttribute("height", Size), new XAttribute("half", 0)));
            }
            var dds = BuildBc7Dds(headerTemplate, rgba, AtlasW, AtlasH);
            atlases.Add((atlasName, dds, xml.ToString()));
            Console.WriteLine($"Encoded {atlasName}: {slice.Length} weapon icons ({AtlasW}x{AtlasH} BC7, {dds.Length / 1024} KB)");
        }

        var roots = new[] { input }.Concat(Directory.Exists(Path.Combine(input, "locales"))
            ? Directory.GetDirectories(Path.Combine(input, "locales")) : Array.Empty<string>());
        foreach (var root in roots) foreach (var quality in new[] { "hi", "low" }) {
            var relative = Path.GetRelativePath(input, Path.Combine(root, "menu", quality));
            var dir = Path.Combine(input, relative);
            if (!Directory.Exists(dir)) continue;
            var tpf = TPF.Read(Path.Combine(dir, "01_common.tpf.dcx"));
            var layout = BND4.Read(Path.Combine(dir, "01_common.sblytbnd.dcx"));
            foreach (var f in layout.Files.Where(f => f.Name.EndsWith(".layout") && !Path.GetFileName(f.Name).StartsWith(AtlasPrefix))) {
                var xml = XElement.Parse(Encoding.UTF8.GetString(f.Bytes));
                foreach (var e in xml.Elements())
                    if (Regex.Match((string)e.Attribute("name") ?? "", @"MENU_ItemIcon_(\d+)") is var m && m.Success && framedIds.Contains(int.Parse(m.Groups[1].Value)))
                        throw new Exception($"Weapon background icon ID collision: {m.Groups[1].Value}");
            }
            var originalTextures = tpf.Textures.Where(t => !t.Name.StartsWith(AtlasPrefix)).ToArray();
            var originalLayouts = layout.Files.Where(f => !Path.GetFileName(f.Name).StartsWith(AtlasPrefix)).ToArray();
            tpf.Textures.RemoveAll(t => t.Name.StartsWith(AtlasPrefix));
            layout.Files.RemoveAll(f => Path.GetFileName(f.Name).StartsWith(AtlasPrefix));

            var template = layout.Files.First(f => f.Name.EndsWith(".layout"));
            var prefix = template.Name[..(template.Name.LastIndexOf('\\') + 1)];
            int nextId = layout.Files.Max(f => f.ID) + 1;
            foreach (var (atlasName, dds, xmlText) in atlases) {
                tpf.Textures.Add(new TPF.Texture(atlasName, refTex.Format, 0, dds, TPF.TPFPlatform.PC) { Mipmaps = 1 });
                layout.Files.Add(new BinderFile(template.Flags, nextId++, prefix + atlasName + ".layout", Encoding.UTF8.GetBytes(xmlText)) { CompressionInfo = template.CompressionInfo });
            }

            var dest = Path.Combine(output, relative);
            Directory.CreateDirectory(dest);
            tpf.Write(Path.Combine(dest, "01_common.tpf.dcx"));
            layout.Write(Path.Combine(dest, "01_common.sblytbnd.dcx"));

            var checkTpf = TPF.Read(Path.Combine(dest, "01_common.tpf.dcx"));
            var checkLayout = BND4.Read(Path.Combine(dest, "01_common.sblytbnd.dcx"));
            foreach (var t in originalTextures)
                if (!checkTpf.Textures.Single(x => x.Name == t.Name).Bytes.SequenceEqual(t.Bytes)) throw new Exception("Unrelated texture changed");
            foreach (var f in originalLayouts)
                if (!checkLayout.Files.Single(x => x.ID == f.ID).Bytes.SequenceEqual(f.Bytes)) throw new Exception("Unrelated layout changed");
            foreach (var (atlasName, dds, _) in atlases)
                if (!checkTpf.Textures.Single(t => t.Name == atlasName).Bytes.SequenceEqual(dds)) throw new Exception($"Atlas roundtrip failed: {atlasName}");
            Console.WriteLine($"{relative}: {items.Count} framed weapon icons added across {atlasCount} BC7 atlases; existing resources preserved");
        }

        // 写出就绪标记文件，供原生 DLL 确认 01_common 已包含 50000..=51911 武器底图图标
        var stampDir = Path.Combine(output, "weapon-bg");
        Directory.CreateDirectory(stampDir);
        var mapHash = Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(Path.Combine(input, "weapon-bg-icons.tsv"))));
        File.WriteAllText(Path.Combine(stampDir, "menu-ready.txt"),
            $"style=A\nicons={items.Count}\natlases={atlasCount}\nmap_sha256={mapHash}\n");
    }

    public static void PatchParams(string input, string output) {
        if (Path.GetFullPath(input) == Path.GetFullPath(output)) throw new Exception("Separate staging output required");
        var map = LoadMap(input);
        var weaponRarity = new Dictionary<int, int>();
        var armorRarity = new Dictionary<int, int>();
        var talismanRarity = new Dictionary<int, int>();
        foreach (var name in new[] { "reward-rarities.tsv", "affix-rarities.tsv", "affix-v2-rarities.tsv", "talisman-rarities.tsv", "talisman-passive-rarities.tsv" }) {
            var p = Path.Combine(input, name);
            if (!File.Exists(p)) continue;
            foreach (var line in File.ReadAllLines(p)) {
                var cols = line.Split('\t');
                if (cols.Length < 2 || !uint.TryParse(cols[0], out var id)) continue;
                int tier = Math.Clamp(int.Parse(cols[1]), 0, 3);
                int raw = (int)(id & 0x0fffffff);
                switch (id >> 28) {
                    case 0: weaponRarity[raw] = tier; break;
                    case 1: armorRarity[raw] = tier; break;
                    case 2: talismanRarity[raw] = tier; break;
                }
            }
        }
        foreach (var name in new[] { "affix-catalog.txt", "affix-v2-catalog.txt" }) {
            var p = Path.Combine(input, name);
            if (!File.Exists(p)) continue;
            foreach (var line in File.ReadAllLines(p)) {
                var cols = line.Split('|');
                if (cols.Length < 4 || !int.TryParse(cols[1], out var raw)) continue;
                int tier = Math.Clamp(int.Parse(cols[3]), 0, 3);
                if (cols[0] == "weapon") weaponRarity[raw] = tier;
                else if (cols[0] == "armor") armorRarity[raw] = tier;
            }
        }

        var reg = SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input, "regulation.bin"));
        var defs = Environment.GetEnvironmentVariable("TOWER_PARAMDEFS") ?? "work/SoulsRandomizers/diste/Defs";

        void LoadTable(string tableName, out BinderFile bf, out PARAMDEF def, out PARAM original, out PARAM table) {
            bf = reg.Files.Single(f => Path.GetFileNameWithoutExtension(f.Name.Replace('\\', '/')) == tableName);
            def = PARAMDEF.XmlDeserialize(Path.Combine(defs, tableName + ".xml"));
            table = PARAM.Read(bf.Bytes); table.ApplyParamdef(def);
            original = PARAM.Read(bf.Bytes); original.ApplyParamdef(def);
        }

        LoadTable("EquipParamWeapon", out var wepFile, out var wepDef, out var wepOrig, out var wepTable);
        LoadTable("EquipParamProtector", out var armFile, out var armDef, out var armOrig, out var armTable);
        LoadTable("EquipParamAccessory", out var talFile, out var talDef, out var talOrig, out var talTable);

        var expectedWep = new Dictionary<int, ushort>();
        int changedWep = 0;
        foreach (var row in wepTable.Rows) {
            int variant = row.ID / 10000 * 10000;
            if (!weaponRarity.TryGetValue(variant, out int tier)) continue;
            int current = Convert.ToInt32(row["iconId"].Value);
            if (!map.TryGetValue(current, out var framed)) continue;
            ushort target = (ushort)framed[tier];
            expectedWep[row.ID] = target;
            if (current != target) {
                row["iconId"].Value = Convert.ChangeType(target, row["iconId"].Value.GetType());
                changedWep++;
            }
        }
        if (changedWep > 0) wepFile.Bytes = wepTable.Write();

        var expectedArm = new Dictionary<int, (ushort m, ushort f)>();
        int changedArm = 0;
        foreach (var row in armTable.Rows) {
            if (!armorRarity.TryGetValue(row.ID, out int tier)) continue;
            int curM = Convert.ToInt32(row["iconIdM"].Value);
            int curF = Convert.ToInt32(row["iconIdF"].Value);
            ushort targetM = map.TryGetValue(curM, out var fm) ? (ushort)fm[tier] : (ushort)curM;
            ushort targetF = curF != 0
                ? (map.TryGetValue(curF, out var ff) ? (ushort)ff[tier] : (map.ContainsKey(curM) ? targetM : (ushort)curF))
                : (ushort)curF;
            if (targetM == curM && targetF == curF) continue;
            expectedArm[row.ID] = (targetM, targetF);
            if (curM != targetM) { row["iconIdM"].Value = Convert.ChangeType(targetM, row["iconIdM"].Value.GetType()); changedArm++; }
            if (curF != targetF) { row["iconIdF"].Value = Convert.ChangeType(targetF, row["iconIdF"].Value.GetType()); changedArm++; }
        }
        if (changedArm > 0) armFile.Bytes = armTable.Write();

        var expectedTal = new Dictionary<int, ushort>();
        int changedTal = 0;
        foreach (var row in talTable.Rows) {
            if (!talismanRarity.TryGetValue(row.ID, out int tier)) continue;
            int current = Convert.ToInt32(row["iconId"].Value);
            if (!map.TryGetValue(current, out var framed)) continue;
            ushort target = (ushort)framed[tier];
            expectedTal[row.ID] = target;
            if (current != target) {
                row["iconId"].Value = Convert.ChangeType(target, row["iconId"].Value.GetType());
                changedTal++;
            }
        }
        if (changedTal > 0) talFile.Bytes = talTable.Write();

        var touched = new HashSet<string> { wepFile.Name, armFile.Name, talFile.Name };
        var others = reg.Files.Where(f => !touched.Contains(f.Name)).ToDictionary(f => f.Name, f => f.Bytes.ToArray());
        Directory.CreateDirectory(output);
        var path = Path.Combine(output, "regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(path, reg);
        var check = SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(path);
        foreach (var f in check.Files.Where(f => !touched.Contains(f.Name)))
            if (!f.Bytes.SequenceEqual(others[f.Name])) throw new Exception($"Unrelated param changed: {f.Name}");

        void VerifySingle(string fileName, PARAMDEF def, PARAM orig, Dictionary<int, ushort> exp, string col) {
            var actual = PARAM.Read(check.Files.Single(f => f.Name == fileName).Bytes); actual.ApplyParamdef(def);
            var rows = actual.Rows.ToDictionary(r => r.ID);
            foreach (var row in orig.Rows) foreach (var cell in row.Cells) {
                var value = rows[row.ID][cell.Def.InternalName].Value;
                if (exp.TryGetValue(row.ID, out var icon) && cell.Def.InternalName == col) {
                    if (Convert.ToUInt16(value) != icon) throw new Exception($"{fileName} icon not written: {row.ID}");
                    continue;
                }
                if (!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value, value))
                    throw new Exception($"Unrelated field changed: {fileName}/{row.ID}/{cell.Def.InternalName}");
            }
        }
        VerifySingle(wepFile.Name, wepDef, wepOrig, expectedWep, "iconId");
        VerifySingle(talFile.Name, talDef, talOrig, expectedTal, "iconId");
        {
            var actual = PARAM.Read(check.Files.Single(f => f.Name == armFile.Name).Bytes); actual.ApplyParamdef(armDef);
            var rows = actual.Rows.ToDictionary(r => r.ID);
            foreach (var row in armOrig.Rows) foreach (var cell in row.Cells) {
                var value = rows[row.ID][cell.Def.InternalName].Value;
                if (expectedArm.TryGetValue(row.ID, out var icons) && (cell.Def.InternalName == "iconIdM" || cell.Def.InternalName == "iconIdF")) {
                    ushort want = cell.Def.InternalName == "iconIdM" ? icons.m : icons.f;
                    if (Convert.ToUInt16(value) != want) throw new Exception($"EquipParamProtector {cell.Def.InternalName} not written: {row.ID}");
                    continue;
                }
                if (!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value, value))
                    throw new Exception($"Unrelated armor field changed: {row.ID}/{cell.Def.InternalName}");
            }
        }
        Console.WriteLine($"Equipment rarity backgrounds: weapons={changedWep}/{expectedWep.Count}, armors={changedArm}/{expectedArm.Count}, talismans={changedTal}/{expectedTal.Count}; other params preserved");
    }
}
