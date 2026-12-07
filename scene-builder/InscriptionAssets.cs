using SoulsFormats;

/// 局外铭刻（跨职业特质 + 黄金树核心 + 超载风险）：两行轮换的常驻玩家中性 SpEffectParam（9670150/9670151），
/// 运行时按玩家当前装配的特质与核心实时改写倍率并施加到玩家身上。
static class InscriptionAssets {
    static readonly int[] Effects = { 9670150, 9670151 };

    public static void Patch(string input, string output) {
        if (Path.GetFullPath(input) == Path.GetFullPath(output))
            throw new Exception("Separate staging required");
        var reg = SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input, "regulation.bin"));
        var defs = Environment.GetEnvironmentVariable("TOWER_PARAMDEFS") ?? "work/SoulsRandomizers/diste/Defs";
        var file = reg.Files.Single(f => Path.GetFileNameWithoutExtension(f.Name.Replace('\\', '/')) == "SpEffectParam");
        var before = file.Bytes.ToArray();
        var def = PARAMDEF.XmlDeserialize(Path.Combine(defs, "SpEffect.xml"));
        var p = PARAM.Read(before);
        p.ApplyParamdef(def);
        for (int i = 0; i < Effects.Length; i++) {
            var row = EmberAssets.Player(p, Effects[i], $"Tower meta inscription {i}", 1f, -1f);
            row["maxHpRate"].Value = Convert.ChangeType(1f, row["maxHpRate"].Value.GetType());
            var old = p.Rows.SingleOrDefault(r => r.ID == row.ID);
            if (old != null && old.Name != row.Name)
                throw new Exception($"ID collision: SpEffectParam/{row.ID}");
            p.Rows.RemoveAll(r => r.ID == row.ID);
            p.Rows.Add(row);
        }
        p.Rows.Sort((a, b) => a.ID.CompareTo(b.ID));
        file.Bytes = p.Write();
        Directory.CreateDirectory(output);
        var path = Path.Combine(output, "regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(path, reg);
        if (new FileInfo(path).Length > 4799 * 1024)
            throw new Exception("Regulation exceeds the game's size limit");
        var check = SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(path);
        foreach (var f in reg.Files)
            if (!f.Bytes.SequenceEqual(check.Files.Single(x => x.Name == f.Name).Bytes))
                throw new Exception("Regulation roundtrip mismatch");
        Console.WriteLine("InscriptionAssets: SpEffectParam 9670150/9670151 written and verified.");
    }
}
