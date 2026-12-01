using SoulsFormats;
using System.Globalization;

/// 2026-12-01 放宽三条减伤小词条（数值见 AffixAssets.EffectText / ApplyEffect）：
///   坚韧（种类 6）物理承伤 1/1.5/2/2.5% → 3/4/5/6%；坚毅（9）受到的削韧 5/7/9/11% → 10/14/18/22%；
///   御元（11）元素承伤 2/3/4/5% → 6/7/8/10%。
/// 改已有 regulation：词条效果 9850000+种类×10+品质，以及 AffixStackAssets 的 14 份叠加副本（9880000+份数×1000+偏移）。
/// 只改对应的减伤倍率字段，其余字段和其他表逐字节不变；重复运行不会再改动。
static class AffixDefenseAssets {
    static readonly string[] Physical=["slash","blow","thrust","neutral"],Elemental=["magic","fire","thunder","dark"];
    public static IEnumerable<(string field,float value)> Targets(int kind,int tier)=>kind switch {
        6=>Physical.Select(k=>(k+"DamageCutRate",1f-AffixAssets.PhysicalCut(tier)/100f)),
        9=>[("toughnessDamageCutRate",1f-AffixAssets.PoiseCut(tier)/100f)],
        11=>Elemental.Select(k=>(k+"DamageCutRate",1f-AffixAssets.ElementalCut(tier)/100f)),
        _=>[],
    };
    public static void Patch(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging output required");
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        var file=reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))=="SpEffectParam");
        var defs=Environment.GetEnvironmentVariable("TOWER_PARAMDEFS")??"work/SoulsRandomizers/diste/Defs";
        var def=PARAMDEF.XmlDeserialize(Path.Combine(defs,"SpEffect.xml"));
        var originals=reg.Files.ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());
        var effects=PARAM.Read(file.Bytes);effects.ApplyParamdef(def);
        var rows=effects.Rows.ToDictionary(r=>r.ID);
        var touched=new Dictionary<int,HashSet<string>>();int changed=0,rowsSeen=0;
        foreach(int kind in new[]{6,9,11})for(int tier=0;tier<4;tier++) {
            int offset=kind*10+tier;
            var ids=new List<int>{AffixAssets.EffectFirst+offset};
            for(int copy=0;copy<=AffixStackAssets.Copies;copy++)ids.Add(AffixStackAssets.First+copy*AffixStackAssets.Span+offset);
            foreach(int id in ids) {
                if(!rows.TryGetValue(id,out var row))throw new Exception($"Affix effect {id} missing");
                rowsSeen++;
                foreach(var (field,value) in Targets(kind,tier)) {
                    if(Convert.ToSingle(row[field].Value,CultureInfo.InvariantCulture)!=value){row[field].Value=value;changed++;}
                    (touched.TryGetValue(id,out var set)?set:touched[id]=new()).Add(field);
                }
            }
        }
        var before=PARAM.Read(originals[file.Name]);before.ApplyParamdef(def);
        var after=rows;
        if(before.Rows.Count!=effects.Rows.Count)throw new Exception("SpEffect row count changed");
        foreach(var row in before.Rows)foreach(var cell in row.Cells) {
            if(touched.TryGetValue(row.ID,out var fields)&&fields.Contains(cell.Def.InternalName))continue;
            if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value,after[row.ID][cell.Def.InternalName].Value))throw new Exception($"Unrelated field changed: {row.ID}/{cell.Def.InternalName}");
        }
        file.Bytes=effects.Write();
        Directory.CreateDirectory(output);var dest=Path.Combine(output,"regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(dest,reg);
        if(new FileInfo(dest).Length>=4799*1024)throw new Exception("Regulation size limit exceeded");
        var check=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(dest);
        foreach(var f in check.Files)if(!f.Bytes.SequenceEqual(f.Name==file.Name?file.Bytes:originals[f.Name]))throw new Exception("Regulation roundtrip mismatch");
        Console.WriteLine($"Affix defense values updated: {rowsSeen} effect rows checked, {changed} fields changed; unrelated fields and tables preserved");
    }
}
