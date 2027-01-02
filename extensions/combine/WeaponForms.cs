using SoulsFormats;
using SoulsFormats.Cryptography;

static class WeaponForms
{
    static int Read(PARAM.Row row, string key) => Convert.ToInt32(row[key].Value);
    static bool Matches(PARAM.Row row, int model, int motion, int special) =>
        Read(row, "equipModelId") == model && Read(row, "wepmotionCategory") == motion &&
        Read(row, "spAtkcategory") == special;

    public static void Apply(string root, string defs, bool repair)
    {
        var path = Path.Combine(root, "regulation.bin");
        var reg = RegulationDecryptor.DecryptERRegulation(path);
        var file = reg.Files.Single(f => Path.GetFileName(f.Name) == "EquipParamWeapon.param");
        var table = PARAM.Read(file.Bytes);
        table.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(defs, "EquipParamWeapon.xml")));
        var byId = table.Rows.ToDictionary(r => r.ID);
        var variants = File.ReadLines(Path.Combine(root, "affix-v2-catalog.txt"))
            .Where(s => s.StartsWith("weapon|")).Select(s => s.Split('|')).ToLookup(p => int.Parse(p[2]));
        var forms = new Dictionary<int, int>();
        var missing = new List<PARAM.Row>();
        // In combined profiles 11190000 is the Kanabo. Resolve the original from the actual weapon data.
        var mace = table.Rows.Single(r => r.ID is 11190000 or 11980000 && Matches(r, 1212, 33, 867));
        foreach (var origin in new[] { 10200000, mace.ID })
        {
            bool blade = origin == 10200000;
            var tiers = new HashSet<int>();
            foreach (var variant in variants[origin])
            {
                int parent = int.Parse(variant[1]), tier = int.Parse(variant[3]);
                var basis = byId[parent];
                if (parent < 200000000 || parent % 10000 != 0 || Read(basis, "rarity") != tier ||
                    !(blade ? Matches(basis, 1120, 24, 107) : Matches(basis, 1212, 33, 867)) ||
                    Read(basis,"swordArtsParamId") != Read(byId[origin],"swordArtsParamId"))
                    throw new InvalidDataException($"Invalid form parent {parent} for {origin}");
                tiers.Add(tier);
                foreach (var offset in blade ? new[] { 5000 } : new[] { 1000, 2000, 3000 })
                {
                    int id = parent + offset;
                    var source = byId[origin + offset];
                    if (!(blade ? Matches(source, 1121, 25, 748) : Matches(source, 1212, 33, 867)) ||
                        Read(source,"swordArtsParamId") != Read(basis,"swordArtsParamId") ||
                        Read(source,"reinforceTypeId") != Read(basis,"reinforceTypeId"))
                        throw new InvalidDataException($"Unexpected form source {source.ID}");
                    var row = QualityVariant.Build(source, id, tier, Read(basis, "sellValue"));
                    foreach (string key in new[] { "residentSpEffectId", "residentSpEffectId1", "residentSpEffectId2" })
                    {
                        if (Read(row, key) > 0 && Read(row, key) != Read(basis, key))
                            throw new InvalidDataException($"Form passive conflict {id}");
                        row[key].Value = basis[key].Value;
                    }
                    forms.Add(id, parent);
                    if (byId.TryGetValue(id, out var existing))
                    {
                        if (row.Cells.Zip(existing.Cells).Any(c => !System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(c.First.Value, c.Second.Value)))
                            throw new InvalidDataException($"Form ID collision or mismatched parameters {id}");
                    }
                    else missing.Add(row);
                }
            }
            if (!tiers.SetEquals([0, 1, 2, 3])) throw new InvalidDataException($"Missing form parents for {origin}");
        }
        if (table.Rows.Count + missing.Count > 65535) throw new InvalidDataException("Weapon form row limit exceeded");
        if (!repair && missing.Count > 0) throw new InvalidDataException($"Missing weapon forms: {missing.Count}");
        foreach (string lang in new[] { "zhocn", "zhotw", "engus" })
            Text(Path.Combine(root, "msg", lang, "item_dlc02.msgbnd.dcx"), forms, repair);
        if (missing.Count > 0)
        {
            table.Rows.AddRange(missing);
            table.Rows.Sort((a,b) => a.ID.CompareTo(b.ID));
            file.Bytes = table.Write();
            ProfileAssets.Replace(path, tmp => {
                RegulationDecryptor.EncryptERRegulation(tmp, reg);
                var check = RegulationDecryptor.DecryptERRegulation(tmp);
                if (!file.Bytes.AsSpan().SequenceEqual(check.Files.Single(f => f.Name == file.Name).Bytes))
                    throw new InvalidDataException("Weapon form readback failed");
            });
        }
        Console.WriteLine($"Weapon forms: {forms.Count} verified, {missing.Count} added");
    }

    static void Text(string path, Dictionary<int, int> forms, bool repair)
    {
        var binder = BND4.Read(path);
        bool changed = false;
        foreach (int id in new[] { 11, 21, 25 })
        {
            var part = binder.Files.Single(f => f.ID == id);
            var fmg = FMG.Read(part.Bytes);
            var entries = fmg.Entries.ToLookup(e => e.ID);
            int count = fmg.Entries.Count;
            foreach (var (form, parent) in forms)
            {
                var text = entries[parent].Single().Text;
                if (string.IsNullOrWhiteSpace(text)) throw new InvalidDataException($"Missing {id} text for parent {parent}");
                var existing = entries[form].SingleOrDefault();
                if (existing?.Text == text) continue;
                if (!repair || existing != null) throw new InvalidDataException($"Missing or conflicting form text {id}:{form}");
                fmg.Entries.Add(new FMG.Entry(form, text));
            }
            if (count == fmg.Entries.Count) continue;
            fmg.Entries = fmg.Entries.OrderBy(e => e.ID).ToList();
            part.Bytes = fmg.Write();
            changed = true;
        }
        if (changed) ProfileAssets.Replace(path, tmp => {
            binder.Write(tmp);
            Text(tmp, forms, false);
        });
    }
}
