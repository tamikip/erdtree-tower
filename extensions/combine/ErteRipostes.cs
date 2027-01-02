using SoulsFormats;
using SoulsFormats.Cryptography;

static class ErteRipostes
{
    const int HeolstorParry = 13758000;
    static int Read(PARAM.Row row, string field) => Convert.ToInt32(row[field].Value);

    static int Patch(PARAM table, bool repair)
    {
        var rows = table.Rows.ToDictionary(r => r.ID);
        int changed = 0;
        void Set(PARAM.Row row, string key, int from, int value)
        {
            int current = Read(row, key);
            if (current == value) return;
            if (!repair || current != from)
                throw new InvalidDataException($"ThrowParam {row.ID}: unexpected {key}={current}");
            row[key].Value = Convert.ChangeType(value, row[key].Value.GetType());
            changed++;
        }

        // These converted FLVERs have anchor 230 only. Leave unrelated grabs and backstabs alone.
        foreach (var (id, model, missing) in new[] {
            (13857000, 8570, 231), (14857000, 8570, 231), (13858000, 8580, 232),
            (13867000, 8670, 232), (17866000, 8660, 232), (17877000, 8770, 232),
            (14882000, 8820, 232)
        })
        {
            if (!rows.TryGetValue(id, out var r)) continue;
            if (Read(r, "DefChrId") != model || Read(r, "AtkChrId") != 0 ||
                Read(r, "throwType") != (id == 13857000 ? 20 : 25))
                throw new InvalidDataException($"Unexpected riposte row {id}");
            Set(r, "defSorbDmyId", missing, 230);
            if (id == 14882000) Set(r, "defAnimId", 11060, 11010);
            if (id == 13857000 && Read(r, "atkAnimId") == 31750)
            {
                Set(r, "isTurnAtker", 0, 1);
                Set(r, "throwFollowingType", 1, 0);
                Set(r, "isEnableCorrectPos_forThrowAdjust", 1, 0);
            }
        }

        // 8500 opens the parry window (30). 11010 imports the existing 11060 clip.
        if (rows.TryGetValue(14758000, out var front) && Read(front, "DefChrId") == 7580)
        {
            if (Read(front, "AtkChrId") != 0 || Read(front, "throwType") != 25 ||
                Read(front, "defAnimId") != 11060 || Read(front, "atkAnimId") != 31750)
                throw new InvalidDataException("Unexpected Heolstor front riposte");
            bool Parry(PARAM.Row r) => Read(r, "DefChrId") == 7580 && Read(r, "AtkChrId") == 0 &&
                Read(r, "throwType") == 20;
            var parry = table.Rows.SingleOrDefault(Parry);
            if (parry == null)
            {
                if (!repair || rows.ContainsKey(HeolstorParry) || table.Rows.Count >= ushort.MaxValue)
                    throw new InvalidDataException("Missing Heolstor parry or occupied ThrowParam slot 13758000");
                parry = new PARAM.Row(front) { ID = HeolstorParry, Name = "Heolstor - Parry" };
                Set(parry, "throwType", 25, 20);
                Set(parry, "defAnimId", 11060, 11010);
                table.Rows.Add(parry);
                table.Rows.Sort((a, b) => a.ID.CompareTo(b.ID));
            }
            if (Read(parry, "defAnimId") != 11010 || Read(parry, "defSorbDmyId") != 230 ||
                Read(parry, "atkAnimId") != 31750 || Read(front, "throwType") != 25)
                throw new InvalidDataException("Invalid Heolstor parry");
        }
        return changed;
    }

    public static void Apply(string root, string defs, bool repair)
    {
        string path = Path.Combine(root, "regulation.bin");
        var reg = RegulationDecryptor.DecryptERRegulation(path);
        var file = reg.Files.Single(f => Path.GetFileName(f.Name) == "ThrowParam.param");
        var definition = PARAMDEF.XmlDeserialize(Path.Combine(defs, "ThrowParam.xml"));
        PARAM Load(byte[] bytes)
        {
            var t = PARAM.Read(bytes);
            t.ApplyParamdef(definition);
            return t;
        }
        var table = Load(file.Bytes);
        int changed = Patch(table, repair);
        if (changed == 0) return;
        file.Bytes = table.Write();
        ProfileAssets.Replace(path, tmp => {
            RegulationDecryptor.EncryptERRegulation(tmp, reg);
            var data = RegulationDecryptor.DecryptERRegulation(tmp).Files.Single(f => f.Name == file.Name).Bytes;
            if (!data.AsSpan().SequenceEqual(file.Bytes))
                throw new InvalidDataException("Riposte readback failed");
            Patch(Load(data), false);
        });
        Console.WriteLine($"ERTE ripostes: {changed} corrections");
    }
}
