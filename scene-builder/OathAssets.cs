using SoulsFormats;
// 幕间誓约重做：每份誓约 I–III 级各一条增益效果，复制旧誓约的增益行（保留原版攻击类型过滤）只改倍率；
// 代价行保留供旧效果清理；运行时不再挂载。处刑增益不再补偿旧代价的全伤害折扣。
static class OathAssets {
    const int First=ContractAssets.First;
    static void Set(PARAM.Row r,string key,object value)=>r[key].Value=Convert.ChangeType(value,r[key].Value.GetType());
    static void Damage(PARAM.Row r,float rate) {
        foreach(var element in new[]{"physics","magic","fire","thunder","dark"})Set(r,element+"AttackRate",rate);
        foreach(var target in new[]{"Player","Enemy"})foreach(var element in new[]{"Physics","Magic","Fire","Thunder","Dark"})Set(r,$"atk{target}DmgCorrectRate_{element}",1f);
    }
    // (新行偏移, 复制的旧行偏移, 倍率, 精力恢复)
    // 与 src/contracts.rs 的 NARROW / MYSTIC / FEATHER / FEATHER_STAMINA / BLOOD 一致：2026-11-28 整体削弱约三成
    static readonly (int offset,int source,float rate,int stamina)[] Boons=[
        (3,0,1.20f,0),(4,0,1.25f,0),(5,0,1.30f,0),
        (13,10,1.20f,0),(14,10,1.25f,0),(15,10,1.30f,0),
        (23,20,1.20f,0),(24,20,1.25f,0),(25,20,1.30f,0),
        (33,30,1.20f,0),(34,30,1.25f,0),(35,30,1.30f,0),
        (43,40,1.18f,0),(44,40,1.23f,0),(45,40,1.28f,0),(46,41,1.18f,0),(47,41,1.23f,0),(48,41,1.28f,0),
        (53,50,1.20f,0),(54,50,1.25f,0),(55,50,1.30f,0),
        (63,60,1.20f,0),(64,60,1.25f,0),(65,60,1.30f,0),
        (73,70,1.14f,4),(74,70,1.18f,5),(75,70,1.21f,6),
        (83,80,1.20f,0),(84,80,1.25f,0),(85,80,1.30f,0),
    ];
    static readonly int[] Banes=[29,39];
    // 连击之誓（偏移 23–25）：原来照抄双刀护符只加成连段末击（攻击分类 104）；改为每段轻攻击连段的第一下。
    // 原版没有“第一下轻攻击”的分类，给玩家武器轻攻击连段起手（BehaviorParam_PC 判定 000 单手、200 双手、400 双持）
    // 对应的 AtkParam_Pc 行补上自定义分类 140（原版没用过的值），誓约效果只认 140
    public const int FirstLightTag=140;
    static readonly int[] FirstLightJudges=[0,200,400];
    static bool Combo(int offset)=>offset is 23 or 24 or 25;
    static int[] Offsets=>Boons.Select(b=>b.offset).Concat(Banes).ToArray();
    static PARAM.Row Create(PARAM p,int offset) {
        if(offset==29) {
            var r=new PARAM.Row(p.Rows.Single(r=>r.ID==First+21)){ID=First+offset,Name="Tower oath combo drawback"};
            foreach(var element in new[]{"slash","blow","thrust","neutral","magic","fire","thunder","dark"})Set(r,element+"DamageCutRate",1.05f);
            return r;
        }
        if(offset==39) {
            var r=new PARAM.Row(p.Rows.Single(r=>r.ID==First+31)){ID=First+offset,Name="Tower oath guard drawback"};
            Set(r,"consumeStaminaRate",1.1f);return r;
        }
        var spec=Boons.Single(b=>b.offset==offset);
        var row=new PARAM.Row(p.Rows.Single(r=>r.ID==First+spec.source)){ID=First+offset,Name=$"Tower oath level {(offset%10-3)%3+1}"};
        Damage(row,spec.rate);
        if(Combo(offset))Set(row,"magicSubCategoryChange1",FirstLightTag);
        if(spec.stamina!=0)Set(row,"staminaRecoverChangeSpeed",spec.stamina);
        return row;
    }
    static void Verify(PARAM p) {
        var legacy=p.Rows.Single(r=>r.ID==First+60);
        if(Convert.ToInt32(legacy["stateInfo"].Value)!=367)throw new Exception("Legacy execution lost critical filtering");
        foreach(var element in new[]{"physics","magic","fire","thunder","dark"})
            if(Math.Abs(Convert.ToSingle(legacy[element+"AttackRate"].Value)-1.3f)>0.00001f)throw new Exception("Legacy execution boon mismatch");
        foreach(int offset in Offsets) {
            var expected=Create(p,offset);var actual=p.Rows.Single(r=>r.ID==First+offset);
            foreach(var cell in expected.Cells)if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value,actual[cell.Def.InternalName].Value))throw new Exception($"Oath effect mismatch: {First+offset} {cell.Def.InternalName}");
            if(Convert.ToInt32(actual["spCategory"].Value)!=0||Convert.ToSingle(actual["effectEndurance"].Value)!=-1f||Convert.ToInt32(actual["saveCategory"].Value)!=-1)throw new Exception($"Oath effect must be resident: {First+offset}");
        }
        foreach(var (offset,source,_,_) in Boons) {
            var row=p.Rows.Single(r=>r.ID==First+offset);var original=p.Rows.Single(r=>r.ID==First+source);
            foreach(var key in new[]{"magicSubCategoryChange1","magicSubCategoryChange2","magicSubCategoryChange3","stateInfo","magParamChange","miracleParamChange"})
                if(!(Combo(offset)&&key=="magicSubCategoryChange1")&&!Equals(row[key].Value,original[key].Value))throw new Exception($"Oath lost native attack filtering: {First+offset}");
        }
    }
    /// 轻攻击连段起手的攻击行：只取玩家武器（BehaviorParam_PC ≥ 100000000）直接引用的 AtkParam_Pc，且不被其他判定共用
    static int[] FirstLightAttacks(PARAM behaviors,PARAM attacks) {
        var refs=behaviors.Rows.Where(b=>b.ID>=100000000&&Convert.ToInt32(b["refType"].Value)==0).GroupBy(b=>Convert.ToInt32(b["refId"].Value)).ToDictionary(g=>g.Key,g=>g.Select(b=>b.ID%1000).ToArray());
        var ids=attacks.Rows.Select(r=>r.ID).ToHashSet();
        return refs.Where(kv=>ids.Contains(kv.Key)&&kv.Value.All(j=>FirstLightJudges.Contains(j))).Select(kv=>kv.Key).Order().ToArray();
    }
    static string[] SubCategories=>["subCategory1","subCategory2","subCategory3","subCategory4"];
    static int TagFirstLight(PARAM behaviors,PARAM attacks) {
        int changed=0;var rows=attacks.Rows.ToDictionary(r=>r.ID);
        foreach(int id in FirstLightAttacks(behaviors,attacks)) {
            var row=rows[id];if(SubCategories.Any(k=>Convert.ToInt32(row[k].Value)==FirstLightTag))continue;
            if(SubCategories.Any(k=>Convert.ToInt32(row[k].Value) is 100 or 102 or 103 or 104))throw new Exception($"First light attack already has a special category: {id}");
            var free=SubCategories.FirstOrDefault(k=>Convert.ToInt32(row[k].Value)==0)??throw new Exception($"No free attack category slot: {id}");
            Set(row,free,FirstLightTag);changed++;
        }
        return changed;
    }
    public static void Patch(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging output required");
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        var file=reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))=="SpEffectParam");
        var def=PARAMDEF.XmlDeserialize("work/SoulsRandomizers/diste/Defs/SpEffect.xml");
        var original=PARAM.Read(file.Bytes);original.ApplyParamdef(def);
        var effects=PARAM.Read(file.Bytes);effects.ApplyParamdef(def);
        var existing=Offsets.Count(o=>effects.Rows.Any(r=>r.ID==First+o));
        if(existing==Offsets.Length) {
            // 已经打过补丁：数值调整过的行原地换成新定义（只换誓约自己的行）
            int replaced=0;
            foreach(int offset in Offsets) {
                var expected=Create(effects,offset);int index=effects.Rows.FindIndex(r=>r.ID==First+offset);
                if(!expected.Cells.All(c=>System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(c.Value,effects.Rows[index][c.Def.InternalName].Value))){effects.Rows[index]=expected;replaced++;}
            }
            if(replaced>0){file.Bytes=effects.Write();Console.WriteLine($"Oath effects: {replaced} replaced");}
        }
        else if(existing>0) throw new Exception("Oath effect IDs partly in use");
        else {
            foreach(int offset in Offsets)effects.Rows.Add(Create(effects,offset));
            effects.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));file.Bytes=effects.Write();
        }
        Damage(effects.Rows.Single(r=>r.ID==First+60),1.3f);
        file.Bytes=effects.Write();
        BinderFile Named(string n)=>reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))==n);
        var atkFile=Named("AtkParam_Pc");var atkDef=PARAMDEF.XmlDeserialize("work/SoulsRandomizers/diste/Defs/AtkParam.xml");
        var behaviors=PARAM.Read(Named("BehaviorParam_PC").Bytes);behaviors.ApplyParamdef(PARAMDEF.XmlDeserialize("work/SoulsRandomizers/diste/Defs/BehaviorParam.xml"));
        var attacks=PARAM.Read(atkFile.Bytes);attacks.ApplyParamdef(atkDef);var attacksBefore=PARAM.Read(atkFile.Bytes);attacksBefore.ApplyParamdef(atkDef);
        int tagged=TagFirstLight(behaviors,attacks);if(tagged>0){atkFile.Bytes=attacks.Write();Console.WriteLine($"First light attacks: {tagged} tagged with category {FirstLightTag}");}
        var others=reg.Files.Where(f=>f!=file&&f!=atkFile).ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());
        Directory.CreateDirectory(output);var path=Path.Combine(output,"regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(path,reg);
        var check=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(path);
        foreach(var f in check.Files.Where(f=>others.ContainsKey(f.Name)))if(!f.Bytes.SequenceEqual(others[f.Name]))throw new Exception($"Unrelated param changed: {f.Name}");
        var actual=PARAM.Read(check.Files.Single(f=>f.Name==file.Name).Bytes);actual.ApplyParamdef(def);Verify(actual);
        // 攻击行：只有轻攻击连段起手多了分类 140，其余逐格不变
        var attacksAfter=PARAM.Read(check.Files.Single(f=>f.Name==atkFile.Name).Bytes);attacksAfter.ApplyParamdef(atkDef);
        var firstLight=FirstLightAttacks(behaviors,attacksAfter).ToHashSet();var afterRows=attacksAfter.Rows.ToDictionary(r=>r.ID);
        if(firstLight.Count==0||attacksAfter.Rows.Count!=attacksBefore.Rows.Count)throw new Exception("Unexpected attack rows");
        foreach(var row in attacksBefore.Rows)foreach(var cell in row.Cells) {
            var now=afterRows[row.ID][cell.Def.InternalName].Value;
            if(System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value,now))continue;
            if(!(firstLight.Contains(row.ID)&&SubCategories.Contains(cell.Def.InternalName)&&Convert.ToInt32(cell.Value)==0&&Convert.ToInt32(now)==FirstLightTag))throw new Exception($"Unexpected attack change: {row.ID} {cell.Def.InternalName}");
        }
        foreach(int id in firstLight)if(SubCategories.Count(k=>Convert.ToInt32(afterRows[id][k].Value)==FirstLightTag)!=1)throw new Exception($"First light attack not tagged: {id}");
        if(actual.Rows.Count!=original.Rows.Count+(existing>0?0:Offsets.Length))throw new Exception("Unexpected effect count");
        var rows=actual.Rows.ToDictionary(r=>r.ID);
        var own=Offsets.Select(o=>First+o).Append(First+60).ToHashSet();
        foreach(var row in original.Rows.Where(r=>!own.Contains(r.ID)))foreach(var cell in row.Cells)if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value,rows[row.ID][cell.Def.InternalName].Value))throw new Exception($"Existing effect changed: {row.ID}");
        string Hash(string p)=>Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(File.ReadAllBytes(p)));
        File.WriteAllText(Path.Combine(output,"oath-build.json"),System.Text.Json.JsonSerializer.Serialize(new{effects=Offsets.Select(o=>First+o),sourceRegulationSha256=Hash(Path.Combine(input,"regulation.bin")),regulationSha256=Hash(path)},new System.Text.Json.JsonSerializerOptions{WriteIndented=true}));
        Console.WriteLine($"Verified {Offsets.Length} oath effects and legacy execution; other regulation data preserved");
    }
}
