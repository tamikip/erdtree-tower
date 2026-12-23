using SoulsFormats;
using System.Globalization;

/// 武器命中异常 / 积蓄 / 惊醒用的异常累积行，以及血狂的叠层行（src/weapon_rolls.rs 的 BUILDUP_* 与 blood_rage_row）。
/// 累积行：9899500 + 异常 × 20 + 档位，照原版同类异常的命中行复制，只改累积量；血狂行：9899700 + 品质 × 10 + (层数 − 1)。
/// 只在 SpEffectParam 里加行（重复运行先去掉上一次生成的），其他表逐字节不变；写出 scene-assets/weapon-mechanic-rows.tsv 供测试核对。
static class WeaponMechanicAssets {
    const int BuildupFirst=9899500, RageFirst=9899700;
    // 顺序与 HitStatus::ALL 一致：出血、中毒、腐败、冻伤、睡眠、发狂
    static readonly (string name,int template,int state,string field)[] Status=[
        ("出血",6401,6,"bloodAttackPower"),("中毒",106000,2,"poizonAttackPower"),("腐败",6603,5,"diseaseAttackPower"),
        ("冻伤",107500,260,"freezeAttackPower"),("睡眠",6454,436,"sleepAttackPower"),("发狂",6753,437,"madnessAttackPower")];
    // 与 BUILDUP_AMOUNTS 一致
    static readonly int[] Amounts=[45,55,65,80,50,60,72,85,100,130,160,200,750];
    static readonly double[] RagePercent=[2,3,4,5];
    const int RageMax=10;
    static readonly string[] Attack=["physicsAttackPowerRate","magicAttackPowerRate","fireAttackPowerRate","thunderAttackPowerRate","darkAttackPowerRate"];
    static readonly string[] Buildups=["poizonAttackPower","diseaseAttackPower","bloodAttackPower","curseAttackPower","freezeAttackPower","sleepAttackPower","madnessAttackPower"];
    static void Set(PARAM.Row r,string k,object v)=>r[k].Value=Convert.ChangeType(v,r[k].Value.GetType(),CultureInfo.InvariantCulture);

    public static void Patch(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging output required");
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        var originals=reg.Files.ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());
        var file=reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))=="SpEffectParam");
        var defs=Environment.GetEnvironmentVariable("TOWER_PARAMDEFS")??"work/SoulsRandomizers/diste/Defs";
        var def=PARAMDEF.XmlDeserialize(Path.Combine(defs,"SpEffect.xml"));
        var effects=PARAM.Read(file.Bytes);effects.ApplyParamdef(def);
        bool Ours(PARAM.Row r)=>(r.ID>=BuildupFirst&&r.ID<BuildupFirst+Status.Length*20)||(r.ID>=RageFirst&&r.ID<RageFirst+40);
        if(effects.Rows.Any(r=>Ours(r)&&r.Name?.StartsWith("Tower weapon mechanic ")!=true))throw new Exception("Weapon mechanic ID collision");
        int removed=effects.Rows.RemoveAll(Ours);
        var rows=effects.Rows.ToDictionary(r=>r.ID);
        var manifest=new List<string>{"# 编号\t用途\t数值"};
        for(int s=0;s<Status.Length;s++) {
            var (name,template,state,field)=Status[s];
            var source=rows[template];
            if(Convert.ToInt32(source["stateInfo"].Value)!=state||Convert.ToInt32(source[field].Value)<=0)throw new Exception($"Unexpected {name} template {template}");
            for(int a=0;a<Amounts.Length;a++) {
                int id=BuildupFirst+s*20+a;
                var r=new PARAM.Row(source){ID=id,Name=$"Tower weapon mechanic {name} {Amounts[a]}"};
                foreach(var f in Buildups)Set(r,f,0);
                Set(r,field,Amounts[a]);
                foreach(var f in new[]{"effectTargetSelf","effectTargetSelfTarget","effectTargetOpposeTarget","effectTargetEnemy","effectTargetAI"})Set(r,f,1);
                effects.Rows.Add(r);manifest.Add($"{id}\t{name}\t{Amounts[a]}");
            }
        }
        var blank=rows[9600011];
        for(int t=0;t<4;t++)for(int k=1;k<=RageMax;k++) {
            int id=RageFirst+t*10+k-1;
            var r=new PARAM.Row(blank){ID=id,Name=$"Tower weapon mechanic 血狂 {t} {k}"};
            foreach(var (f,v) in new (string,object)[]{("iconId",-1),("effectEndurance",-1f),("spCategory",0),("categoryPriority",0),("saveCategory",-1),("dontDeleteOnDead",0),("artsConsumptionRate",1f)})Set(r,f,v);
            foreach(var f in Attack)Set(r,f,(float)(1+k*RagePercent[t]/100));
            effects.Rows.Add(r);manifest.Add($"{id}\t血狂\t{t} {k}");
        }
        effects.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));
        var before=PARAM.Read(originals[file.Name]);before.ApplyParamdef(def);
        var after=effects.Rows.ToDictionary(r=>r.ID);
        foreach(var row in before.Rows.Where(r=>!Ours(r)))foreach(var cell in row.Cells)
            if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value,after[row.ID][cell.Def.InternalName].Value))throw new Exception($"Existing effect changed: {row.ID}");
        file.Bytes=effects.Write();
        Directory.CreateDirectory(output);var dest=Path.Combine(output,"regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(dest,reg);
        if(new FileInfo(dest).Length>=4799*1024)throw new Exception("Regulation size limit exceeded");
        var check=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(dest);
        foreach(var f in check.Files)if(!f.Bytes.SequenceEqual(f.Name==file.Name?file.Bytes:originals[f.Name]))throw new Exception("Regulation roundtrip mismatch");
        File.WriteAllLines(Path.Combine(output,"weapon-mechanic-rows.tsv"),manifest);
        Console.WriteLine($"Weapon mechanic effects: {manifest.Count-1} rows written ({removed} previous removed); other effects and tables preserved");
    }
}
