using SoulsFormats;

// 失色战灰图标编号：按 somber-ash-icons.tsv（战技号 → 图标号）与 scene-builder/somber-ashes.tsv（战灰号 ↔ 战技号）
// 只改 EquipParamGem 的 iconId，其余字段和其他表逐字节不变；不碰文本，Linux 上就能跑（完整重建仍用 somber-ashes 步骤）。
static class SomberIconIdAssets {
    public static void Patch(string input,string output,string manifest) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging output required");
        var icons=File.ReadLines(Path.Combine(input,"somber-ash-icons.tsv")).Select(l=>l.Trim()).Where(l=>l.Length>0&&!l.StartsWith('#'))
            .Select(l=>l.Split('\t')).ToDictionary(p=>int.Parse(p[0]),p=>int.Parse(p[1]));
        if(icons.Values.Any(i=>i<=0||i>=65536))throw new Exception("Icon IDs must fit in u16");
        var gemOf=File.ReadLines(manifest).Skip(1).Select(l=>l.Split('\t')).ToDictionary(p=>int.Parse(p[1]),p=>int.Parse(p[0]));
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        var originals=reg.Files.ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());
        var file=reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))=="EquipParamGem");
        var defs=Environment.GetEnvironmentVariable("TOWER_PARAMDEFS")??"work/SoulsRandomizers/diste/Defs";
        var def=PARAMDEF.XmlDeserialize(Path.Combine(defs,"EquipParamGem.xml"));
        var gems=PARAM.Read(file.Bytes);gems.ApplyParamdef(def);var rows=gems.Rows.ToDictionary(r=>r.ID);
        int changed=0;var touched=new HashSet<int>();
        foreach(var (art,icon) in icons) {
            if(!gemOf.TryGetValue(art,out int gem))throw new Exception($"Skill {art} has no somber ash");
            if(!rows.TryGetValue(gem,out var row))throw new Exception($"Somber ash {gem} missing; run somber-ashes first");
            if(Convert.ToInt32(row["iconId"].Value)!=icon){row["iconId"].Value=Convert.ChangeType(icon,row["iconId"].Value.GetType());changed++;}
            touched.Add(gem);
        }
        var before=PARAM.Read(originals[file.Name]);before.ApplyParamdef(def);
        foreach(var row in before.Rows)foreach(var cell in row.Cells) {
            if(touched.Contains(row.ID)&&cell.Def.InternalName=="iconId")continue;
            if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value,rows[row.ID][cell.Def.InternalName].Value))throw new Exception($"Unrelated field changed: {row.ID}/{cell.Def.InternalName}");
        }
        file.Bytes=gems.Write();
        Directory.CreateDirectory(output);var dest=Path.Combine(output,"regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(dest,reg);
        if(new FileInfo(dest).Length>=4799*1024)throw new Exception("Regulation size limit exceeded");
        var check=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(dest);
        foreach(var f in check.Files)if(!f.Bytes.SequenceEqual(f.Name==file.Name?file.Bytes:originals[f.Name]))throw new Exception("Regulation roundtrip mismatch");
        Console.WriteLine($"Somber ash icon IDs: {touched.Count} ashes checked, {changed} updated; other fields and tables preserved");
    }
}
