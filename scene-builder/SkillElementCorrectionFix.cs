using SoulsFormats;
/// 战技「单属性 × %」改为「全属性 × %」：战灰可以装在任何武器上，原版只吃一种属性补正的战技攻击（如古雷电枪 250% 雷 + 75 固定雷），
/// 装在没有这种属性攻击力的武器上（蚂蚁头盾雷 0）只剩固定值，几乎打不出伤害。
/// 处理范围：AtkParam_Pc 里战技攻击号段（3 亿～4 亿、DLC 7 亿～8 亿）中，五种属性补正（物理 / 魔力 / 火 / 雷 / 圣）有的是 0、其余大于 0 的都相同的行，
/// 把 0 的补成同一个值；固定伤害、其他字段与其他参数表逐字节不变。可重复运行（第二次没有可改的行）。
/// 对照虚空蛋黄酱威力表 v1.14：这些行都是 A' 类（只取决于武器某一属性面板）或 M 类单属性部分，光波 / 火焰 / 子弹本身，没有配对的物理行。
/// 五种都大于 0 但不相同的（如 220/100/100/100/100）不动。
static class SkillElementCorrectionFix {
    /// 战技攻击号段：本体 3 亿～4 亿，DLC（如蕾菈娜对剑「月与火的架式」700000150～182）7 亿～8 亿
    public static readonly (int first,int last)[] Ranges=[(300_000_000,399_999_999),(700_000_000,799_999_999)];
    static bool Skill(int id)=>Ranges.Any(r=>id>=r.first&&id<=r.last);
    static readonly string[] Fields=["atkPhysCorrection","atkMagCorrection","atkFireCorrection","atkThunCorrection","atkDarkCorrection"];
    /// 有的属性补正是 0、其余大于 0 的补正都相同时返回这个值：单属性（古雷电枪 250% 雷），
    /// 或威力表 A' 类「四种元素都有、唯独物理 0」（唤矛仪式 168%、亵渎圣剑 510%、黄金律法大剑 200%……纯物理武器上是 0 伤害）
    public static int? Single(PARAM.Row row) {
        var values=Fields.Select(f=>Convert.ToInt32(row[f].Value)).ToArray();
        var positive=values.Where(v=>v>0).Distinct().ToArray();
        return positive.Length==1&&values.Any(v=>v==0)?positive[0]:null;
    }
    public static void Patch(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging output required");
        var defs=Environment.GetEnvironmentVariable("TOWER_PARAMDEFS")??"work/SoulsRandomizers/diste/Defs";
        var source=Path.Combine(input,"regulation.bin");
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(source);
        var file=reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))=="AtkParam_Pc");
        var def=PARAMDEF.XmlDeserialize(Path.Combine(defs,"AtkParam.xml"));
        var original=PARAM.Read(file.Bytes);original.ApplyParamdef(def);
        var param=PARAM.Read(file.Bytes);param.ApplyParamdef(def);
        var changed=new List<(int id,int value)>();
        foreach(var row in param.Rows.Where(r=>Skill(r.ID))) {
            if(Single(row) is not int value)continue;
            foreach(var f in Fields)row[f].Value=(ushort)value;
            changed.Add((row.ID,value));
        }
        if(changed.Count==0){Console.WriteLine("No partial-element skill attacks left; nothing written");return;}
        file.Bytes=param.Write();
        var others=reg.Files.Where(f=>f!=file).ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());
        Directory.CreateDirectory(output);var path=Path.Combine(output,"regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(path,reg);
        // 回读：其他参数表逐字节不变；AtkParam_Pc 只有这些行的五个补正字段变了
        var check=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(path);
        foreach(var f in check.Files.Where(f=>f.Name!=file.Name))if(!f.Bytes.ToArray().SequenceEqual(others[f.Name]))throw new Exception($"Unrelated param changed: {f.Name}");
        var actual=PARAM.Read(check.Files.Single(f=>f.Name==file.Name).Bytes.ToArray());actual.ApplyParamdef(def);
        var fixedRows=actual.Rows.ToDictionary(r=>r.ID);var targets=changed.ToDictionary(c=>c.id,c=>c.value);
        if(actual.Rows.Count!=original.Rows.Count)throw new Exception("Row count changed");
        foreach(var row in original.Rows)foreach(var cell in row.Cells) {
            var name=cell.Def.InternalName;
            object expected=targets.TryGetValue(row.ID,out var v)&&Fields.Contains(name)?(ushort)v:cell.Value;
            if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(expected,fixedRows[row.ID][name].Value))throw new Exception($"Unexpected change: {row.ID} {name}");
        }
        string Hash(string p)=>Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(File.ReadAllBytes(p)));
        File.WriteAllText(Path.Combine(output,"skill-element-correction-build.json"),System.Text.Json.JsonSerializer.Serialize(new{rows=changed.Select(c=>new{id=c.id,correction=c.value}),sourceRegulationSha256=Hash(source),regulationSha256=Hash(path)},new System.Text.Json.JsonSerializerOptions{WriteIndented=true}));
        foreach(var (id,value) in changed)Console.WriteLine($"  AtkParam_Pc {id}: partial elements {value}% -> all elements {value}%");
        Console.WriteLine($"Converted {changed.Count} partial-element skill attacks to all-element corrections; all other params preserved");
    }
}
