using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Security.Cryptography;
using System.Text;

static class CurvedSword
{
    // ERTE's paired swords share 159 with Astel's Wing and the three single swords.
    // Isolate only their heavy attacks so the other animations fall back to motion 28.
    const string Name = "a163.tae";
    const int FileId = 5000163;
    static readonly int[] Heavy = [30500, 30501, 30505, 30510, 30515, 32500, 32501, 32505, 32510, 32515];
    static readonly int[] Bullets = [101, 107, 108, 111, 117, 118, 301, 307, 308, 311, 317, 318];

    static bool Valid(TAE table) =>
        table.ID == 2163 && table.Animations.Select(a => (int)a.ID).Order().SequenceEqual(Heavy) &&
        table.Animations.All(a => a.MiniHeader is TAE.Animation.AnimMiniHeader.Standard r &&
            r.ImportsHKX && r.ImportHKXSourceAnimID == 28000000 + a.ID) &&
        table.Animations.SelectMany(a => a.Events).Where(ev => ev.Type == 2)
            .Select(ev => BitConverter.ToInt32(ev.GetParameterBytes(false), 8)).Order().SequenceEqual(Bullets);

    public static void Apply(string root, string defs, bool repair)
    {
        var path = Path.Combine(root, "regulation.bin");
        var reg = RegulationDecryptor.DecryptERRegulation(path);
        var file = reg.Files.Single(f => Path.GetFileName(f.Name) == "EquipParamWeapon.param");
        var rows = PARAM.Read(file.Bytes);
        rows.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(defs, "EquipParamWeapon.xml")));
        int count = 0, changed = 0;
        foreach (var row in rows.Rows)
        {
            int slot = Convert.ToInt32(row["spAtkcategory"].Value);
            if (slot is not (159 or 163)) continue;
            if (Convert.ToInt32(row["wepmotionCategory"].Value) != 28 ||
                Convert.ToInt32(row["isDualBlade"].Value) != 0 ||
                Convert.ToInt32(row["behaviorVariationId"].Value) is not (707 or 797 or 798 or 799))
            {
                if (slot == 163) throw new InvalidDataException($"Animation 163 is used by weapon {row.ID}");
                continue;
            }
            count++;
            if (slot == 163) continue;
            if (!repair) throw new InvalidDataException($"Paired attack on single sword {row.ID}");
            row["spAtkcategory"].Value = (ushort)163;
            changed++;
        }
        if (count == 0) return;
        var graph = BND4.Read(Path.Combine(root, "chr/c0000.behbnd.dcx")).Files.Single(f => f.ID == 7000500).Bytes;
        foreach (int id in Heavy)
            if (graph.AsSpan().IndexOf(Encoding.ASCII.GetBytes($"a163_{id:D6}\0")) < 0)
                throw new InvalidDataException($"Missing heavy attack in behavior graph: a163_{id:D6}");
        var events = Path.Combine(root, "chr/c0000.anibnd.dcx");
        var binder = BND4.Read(events);
        var from = binder.Files.Single(f => Path.GetFileName(f.Name) == "a159.tae");
        var table = TAE.Read(from.Bytes);
        table.ID = 2163;
        table.Animations.RemoveAll(a => !Heavy.Contains((int)a.ID));
        foreach (var a in table.Animations)
        {
            if (a.MiniHeader is not TAE.Animation.AnimMiniHeader.Standard r || !r.ImportsHKX)
                throw new InvalidDataException($"Unexpected sword motion {a.ID}");
            r.ImportHKXSourceAnimID = 28000000 + (int)a.ID;
        }
        var data = table.Write();
        if (!Valid(TAE.Read(data))) throw new InvalidDataException("Invalid curved sword heavy attacks");
        var dest = binder.Files.Single(f => f.ID == FileId || Path.GetFileName(f.Name) == Name);
        if (dest.ID != FileId || Path.GetFileName(dest.Name) != Name ||
            Convert.ToHexString(SHA256.HashData(dest.Bytes)) is not
                ("E8DC9CB7C177A6A8BEB4E9996ABA82A2B7F7305D94C287EF47370E6C11F59BCE" or
                 "9210BFA4E2ADCDA7B1145B4E1247FC7FBCB64AD547593E29591912FC2D49F1F5" or
                 "9E78FDE51506ECE3DFF40741E6133968CD5EC38CF5A55CF4EFC9210D36C9C9CB") &&
            !Valid(TAE.Read(dest.Bytes)))
            throw new InvalidDataException($"Animation slot already in use: {Name}");
        bool discChanged = DiscShield.Apply(binder, repair);
        if (discChanged || !dest.Bytes.AsSpan().SequenceEqual(data))
        {
            if (!repair) throw new InvalidDataException($"Missing or outdated {Name}");
            dest.Bytes = data;
            ClassicCombat.Write(events, binder);
        }
        if (changed > 0)
        {
            file.Bytes = rows.Write();
            ProfileAssets.Replace(path, tmp => {
                RegulationDecryptor.EncryptERRegulation(tmp, reg);
                var check = RegulationDecryptor.DecryptERRegulation(tmp);
                if (!file.Bytes.AsSpan().SequenceEqual(check.Files.Single(f => f.Name == file.Name).Bytes))
                    throw new InvalidDataException("Sword param readback failed");
            });
        }
        Console.WriteLine($"Single curved swords: {count} checked, {changed} separated from paired moves");
    }
}
