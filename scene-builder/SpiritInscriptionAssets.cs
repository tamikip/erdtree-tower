using SoulsFormats;
using SoulsFormats.Cryptography;

static class SpiritInscriptionAssets {
    // 每个特质独占一行，沿用孤王契约的召唤物目标标记。倍率由铭刻表在施加前写入。
    public static void Patch(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging required");
        var reg=RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        var file=reg.Files.Single(f=>f.Name.EndsWith("SpEffectParam.param"));
        var effects=PARAM.Read(file.Bytes);
        var def=RegulationMerge.WordDef(effects);
        effects.ApplyParamdef(def);
        var basis=effects.Rows.Single(r=>r.ID==9670050);
        foreach(int id in Enumerable.Range(9670160,12)) {
            var name=$"Tower spirit inscription {id-9670160+61}";
            var old=effects.Rows.SingleOrDefault(r=>r.ID==id);
            if(old!=null && old.Name!=name)throw new Exception($"Occupied effect {id}");
            if(old!=null)effects.Rows.Remove(old);
            effects.Rows.Add(new PARAM.Row(basis){ID=id,Name=name});
        }
        effects.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));
        file.Bytes=effects.Write();
        Directory.CreateDirectory(output);
        var path=Path.Combine(output,"regulation.bin");
        RegulationDecryptor.EncryptERRegulation(path,reg);
        var check=RegulationDecryptor.DecryptERRegulation(path);
        foreach(var f in reg.Files)
            if(!f.Bytes.SequenceEqual(check.Files.Single(c=>c.Name==f.Name).Bytes))throw new Exception($"Roundtrip failed: {f.Name}");
        var actual=PARAM.Read(check.Files.Single(c=>c.Name==file.Name).Bytes);
        actual.ApplyParamdef(def);
        var rows=actual.Rows.ToDictionary(r=>r.ID);
        if(rows.Count!=effects.Rows.Count)throw new Exception("Effect count mismatch");
        foreach(var row in effects.Rows)
            if(row.Cells.Zip(rows[row.ID].Cells).Any(pair=>!Equals(pair.First.Value,pair.Second.Value)))
                throw new Exception($"Effect changed: {row.ID}");
        Console.WriteLine($"Verified {rows.Count} effects including 12 spirit inscriptions");
    }
}
