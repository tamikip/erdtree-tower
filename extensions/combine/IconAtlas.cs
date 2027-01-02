using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Buffers.Binary;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml.Linq;

static class IconAtlas
{
    const int Header = 148, Icon = 160, Step = Icon + 12;
    static readonly Regex Pages = new(@"^SB_Icon_(?:(?:Ext|Combined|TowerWeapons|TowerMagic|TowerPrayer|TowerRites)_\d+|ERTE_Supplies)$");
    static int Read(byte[] data, int offset) => BinaryPrimitives.ReadInt32LittleEndian(data.AsSpan(offset));
    static int Up(int n) => (n + 3) & ~3;

    // BC7 stores each 4x4 pixel block as 16 bytes. All offsets are in pixels.
    static Span<byte> Row(byte[] data, int width, int x, int y, int length) =>
        data.AsSpan(Header + y * width + x * 4, length * 4);

    static bool Compact(TPF.Texture texture, BinderFile file, XElement sheet)
    {
        var src = texture.Bytes;
        if (texture.Format != 102 || src.Length < Header || !src.AsSpan(0, 4).SequenceEqual("DDS "u8) ||
            Read(src, 4) != 124 || !src.AsSpan(84, 4).SequenceEqual("DX10"u8) || Read(src, 128) != 98 ||
            Read(src, 132) != 3 || Read(src, 136) != 0 || Read(src, 140) != 1 || Read(src, 28) != 1) return false;
        int w = Read(src, 16), h = Read(src, 12);
        if (w < Icon || h < Icon || (w | h) % 4 != 0 || (long)w * h != src.Length - Header ||
            Read(src, 20) != w * h || sheet.Name != "TextureAtlas") return false;
        var tiles = sheet.Elements().ToArray();
        // Detail aliases use a virtual 512-unit canvas, not physical atlas coordinates.
        if (tiles.Length == 0 || tiles.Any(t => t.Name != "SubTexture" || t.HasElements ||
            ((string)t.Attribute("name"))?.StartsWith("MENU_Knowledge_", StringComparison.Ordinal) == true ||
            (int?)t.Attribute("width") != Icon || (int?)t.Attribute("height") != Icon ||
            (string)t.Attribute("half") != "0")) return false;
        var xy = tiles.Select(t => (x: (int)t.Attribute("x"), y: (int)t.Attribute("y"))).ToArray();
        if (xy.Any(p => p.x < 0 || p.y < 0 || p.x > w - Icon || p.y > h - Icon))
            throw new InvalidDataException("Icon outside " + texture.Name);

        // Dense grids only need trimming. Sparse sheets keep a guard block on each side.
        int nw = Math.Min(w, Up(xy.Max(p => p.x) + Icon) + 4);
        int nh = Math.Min(h, Up(xy.Max(p => p.y) + Icon) + 4);
        int cols = 0;
        for (int c = 1; c * Step <= 4096; c++) {
            int rows = (tiles.Length + c - 1) / c;
            if (c < rows || c > 3 * rows || c * rows * (long)Step * Step >= nw * nh) continue;
            cols = c;
            nw = c * Step;
            nh = rows * Step;
        }
        if (nw * nh >= w * h) return false;
        if (cols != 0) {
            nw = nh = 0;
            for (int i = 0; i < tiles.Length; i++) {
                int x = i % cols * Step + 4 + xy[i].x % 4, y = i / cols * Step + 4 + xy[i].y % 4;
                tiles[i].SetAttributeValue("x", x);
                tiles[i].SetAttributeValue("y", y);
                nw = Math.Max(nw, Up(x + Icon) + 4);
                nh = Math.Max(nh, Up(y + Icon) + 4);
            }
            file.Bytes = Encoding.UTF8.GetBytes(sheet.ToString());
        }
        var dst = new byte[Header + nw * nh];
        src.AsSpan(0, Header).CopyTo(dst);
        BinaryPrimitives.WriteInt32LittleEndian(dst.AsSpan(12), nh);
        BinaryPrimitives.WriteInt32LittleEndian(dst.AsSpan(16), nw);
        BinaryPrimitives.WriteInt32LittleEndian(dst.AsSpan(20), nw * nh);
        if (cols == 0) {
            for (int y = 0; y < nh; y += 4) Row(src, w, 0, y, nw).CopyTo(Row(dst, nw, 0, y, nw));
        }
        for (int i = 0; i < tiles.Length; i++) {
            var (x, y) = xy[i];
            int dx = (int)tiles[i].Attribute("x") - x, dy = (int)tiles[i].Attribute("y") - y;
            int left = Math.Max(0, (x & ~3) - 4), top = Math.Max(0, (y & ~3) - 4);
            int length = Math.Min(w, Up(x + Icon) + 4) - left, bottom = Math.Min(h, Up(y + Icon) + 4);
            if ((dx | dy) % 4 != 0 || left + dx < 0 || left + dx + length > nw || top + dy < 0 || bottom + dy > nh)
                throw new InvalidDataException("Invalid BC7 placement on " + texture.Name);
            for (int j = top; j < bottom; j += 4) {
                var oldRow = Row(src, w, left, j, length);
                var newRow = Row(dst, nw, left + dx, j + dy, length);
                if (cols != 0) oldRow.CopyTo(newRow);
                else if (!oldRow.SequenceEqual(newRow)) throw new InvalidDataException("Icon trim mismatch on " + texture.Name);
            }
        }
        texture.Bytes = dst;
        return true;
    }

    static HashSet<string> WeaponIcons(string menu, string defs)
    {
        var reg = RegulationDecryptor.DecryptERRegulation(Path.Combine(menu, "..", "regulation.bin"));
        var weapons = PARAM.Read(reg.Files.Single(f => Path.GetFileName(f.Name) == "EquipParamWeapon.param").Bytes);
        weapons.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(defs, "EquipParamWeapon.xml")));
        return weapons.Rows.Select(r => Convert.ToInt32(r["iconId"].Value)).Distinct()
            .Select(id => $"MENU_ItemIcon_{id:D5}.png").ToHashSet();
    }

    internal static int AddDetails(string folder, HashSet<string> weapons, IEnumerable<(BinderFile file, XElement xml)> sheets)
    {
        var names = sheets.SelectMany(s => s.xml.Elements()).Select(t => (string)t.Attribute("name"))
            .ToHashSet(StringComparer.OrdinalIgnoreCase);
        using var solo = new BXF4Reader(Path.Combine(folder, "00_solo.tpfbhd"), Path.Combine(folder, "00_solo.tpfbdt"));
        foreach (var f in solo.Files)
            names.Add(Path.GetFileName(f.Name).Replace(".tpf.dcx", ".png", StringComparison.OrdinalIgnoreCase));

        int count = 0;
        foreach (var (file, sheet) in sheets) {
            var page = Path.GetFileNameWithoutExtension((string)sheet.Attribute("imagePath"));
            if (weapons == null ? !ProfileIcons.IsItemPage(page) || page.StartsWith("SB_Icon_TowerWeapons")
                                : !page.StartsWith("SB_Icon_Ext_") && !page.StartsWith("SB_Icon_Combined_")) continue;
            int before = count;
            foreach (var tile in sheet.Elements("SubTexture").ToArray()) {
                var name = (string)tile.Attribute("name");
                if (name == null || !name.StartsWith("MENU_ItemIcon_") || name == "MENU_ItemIcon_65036.png" ||
                    (weapons != null && !weapons.Contains(name)) || (int?)tile.Attribute("width") != Icon ||
                    (int?)tile.Attribute("height") != Icon || (string)tile.Attribute("half") != "0") continue;
                var detail = name.Replace("MENU_ItemIcon_", "MENU_Knowledge_");
                if (!names.Add(detail)) continue;
                var alias = new XElement(tile);
                alias.SetAttributeValue("name", detail);
                // The detail renderer scales the origin by 160/512 but keeps the sampled extent.
                foreach (var axis in new[] { "x", "y" })
                    alias.SetAttributeValue(axis, checked(((int)tile.Attribute(axis) * 512 + Icon / 2) / Icon));
                sheet.Add(alias);
                count++;
            }
            if (count != before) file.Bytes = Encoding.UTF8.GetBytes(sheet.ToString());
        }
        return count;
    }

    static string Hash(byte[] bytes) => Convert.ToHexString(SHA256.HashData(bytes));
    static IEnumerable<string> Inventory(TPF bank, BND4 layouts) =>
        bank.Textures.Select(t => $"{t.Name}|{t.Format}|{t.Flags1}|{Hash(t.Bytes)}")
            .Concat(layouts.Files.Select(f => $"{f.ID}|{f.Name}|{f.Flags}|{Hash(f.Bytes)}"));

    public static void Run(string source, string destination, string defs)
    {
        var weapons = defs == null ? null : WeaponIcons(source, defs);
        foreach (var mode in new[] { "hi", "low" }) {
            string input = Path.Combine(source, mode, "01_common."), output = Path.Combine(destination, mode, "01_common.");
            if (File.Exists(output + "tpf.dcx") || File.Exists(output + "sblytbnd.dcx"))
                throw new IOException("Expected an unused staging directory: " + destination);
            var layouts = BND4.Read(input + "sblytbnd.dcx");
            var bank = TPF.Read(input + "tpf.dcx");
            var sheets = layouts.Files.Where(f => f.Name.EndsWith(".layout"))
                .Select(f => (file: f, xml: XElement.Parse(Encoding.UTF8.GetString(f.Bytes).Trim('\uFEFF', '\0'))))
                .ToLookup(p => Path.GetFileNameWithoutExtension((string)p.xml.Attribute("imagePath")), StringComparer.OrdinalIgnoreCase);
            int count = 0, icons = 0;
            long saved = 0;
            foreach (var t in bank.Textures.Where(t => Pages.IsMatch(t.Name))) {
                if (sheets[t.Name].Count() != 1) continue;
                var (file, sheet) = sheets[t.Name].Single();
                int before = t.Bytes.Length;
                if (!Compact(t, file, sheet)) continue;
                count++;
                icons += sheet.Elements().Count();
                saved += before - t.Bytes.Length;
            }
            int details = weapons == null ? 0 : AddDetails(Path.Combine(source, mode), weapons, sheets.SelectMany(s => s));
            Console.WriteLine($"{mode}: {count} sheets, {icons} icons, saved {saved} DDS bytes, {details} new weapon details");
            if (count == 0 && details == 0) continue;
            Directory.CreateDirectory(Path.GetDirectoryName(output));
            if (count != 0) {
                bank.Compression = new DCX.DcxKrakCompressionInfo(1);
                bank.Write(output + "tpf.dcx");
            }
            layouts.Write(output + "sblytbnd.dcx");
            var expected = Inventory(bank, layouts).ToArray();
            if (!expected.SequenceEqual(Inventory(count == 0 ? bank : TPF.Read(output + "tpf.dcx"), BND4.Read(output + "sblytbnd.dcx"))))
                throw new InvalidDataException("Atlas readback failed: " + mode);
        }
    }
}
