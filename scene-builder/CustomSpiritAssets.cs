using SoulsFormats;
using System.Text.Json;

static class CustomSpiritAssets {
    const string Message="msg/zhocn/item_dlc02.msgbnd.dcx";
    record Spec(int Id,int Model,int Npc,int Think,int Tier,int Hp,int IconSource,string Name,string Info);
    static bool FillText(FMG fmg,int id,string value) {
        var entries=fmg.Entries.Where(e=>e.ID==id).ToArray();
        if(entries.Length>1)throw new Exception($"Duplicate spirit text: {id}");
        if(entries.Length==1) {
            if(!string.IsNullOrWhiteSpace(entries[0].Text))return false;
            entries[0].Text=value;
        } else fmg.Entries.Add(new FMG.Entry(id,value));
        return true;
    }
    public static void TextTest() {
        var fmg=new FMG();fmg.Entries.Add(new FMG.Entry(1,"preserved"));fmg.Entries.Add(new FMG.Entry(2,null));
        if(FillText(fmg,1,"replacement")||!FillText(fmg,2,"repaired")||!FillText(fmg,3,"new")
            ||FillText(fmg,2,"again")||fmg.Entries.Single(e=>e.ID==1).Text!="preserved"
            ||fmg.Entries.Single(e=>e.ID==2).Text!="repaired")throw new Exception("Text repair regression");
        Console.WriteLine("PASS: missing/empty spirit text repaired, existing text retained, repeat repair is idempotent");
    }
    public static void PatchText(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging required");
        var specs=File.ReadAllLines(Path.Combine(input,"custom-spirit-definitions.tsv")).Where(l=>!string.IsNullOrWhiteSpace(l)).Select(l=>{
            var p=l.Split('|');return (Id:int.Parse(p[0]),Name:p[7],Info:p[8]);
        }).ToArray();
        if(specs.Length<12||specs.Select(s=>s.Id).Distinct().Count()!=specs.Length
            ||specs.Where((s,i)=>s.Id!=270000+i*1000).Any()||specs.Any(s=>string.IsNullOrWhiteSpace(s.Name)||string.IsNullOrWhiteSpace(s.Info)))throw new Exception("Invalid spirit text definitions");
        var text=BND4.Read(Path.Combine(input,Message));
        var original=text.Files.ToDictionary(f=>f.ID,f=>f.Bytes.ToArray());
        var managed=specs.SelectMany(s=>Enumerable.Range(0,SpiritLevelAssets.Max+1).Select(level=>s.Id+level)).ToHashSet();
        int repaired=0;var touched=new HashSet<int>();
        foreach(var table in new[]{"GoodsName","GoodsInfo","GoodsCaption"}) {
            var file=text.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name).Split("_dlc")[0]==table&&FMG.Read(f.Bytes).Entries.Any(e=>e.ID==200000&&!string.IsNullOrWhiteSpace(e.Text)));
            var fmg=FMG.Read(file.Bytes);int changed=0;
            foreach(var s in specs)for(int level=0;level<=SpiritLevelAssets.Max;level++) {
                var value=table=="GoodsName"?s.Name+(level==0?"":$"＋{level}"):s.Info+(table=="GoodsCaption"?"\n\n黄金树爬塔的召唤骨灰。可强化至 +39。\n每次召唤消耗一份骨灰；召唤师在胜利时按存活情况返还。":"");
                if(FillText(fmg,s.Id+level,value))changed++;
            }
            if(changed>0){file.Bytes=fmg.Write();touched.Add(file.ID);}
            repaired+=changed;
            Console.WriteLine($"{table}: {managed.Count} entries checked, {changed} repaired");
            var entries=FMG.Read(file.Bytes).Entries.ToDictionary(e=>e.ID,e=>e.Text);
            if(managed.Any(id=>!entries.TryGetValue(id,out var value)||string.IsNullOrWhiteSpace(value)))throw new Exception("Incomplete spirit text");
            foreach(var entry in FMG.Read(original[file.ID]).Entries)
                if((!managed.Contains(entry.ID)||!string.IsNullOrWhiteSpace(entry.Text))&&entries[entry.ID]!=entry.Text)throw new Exception($"Unrelated text changed: {entry.ID}");
        }
        foreach(var file in text.Files.Where(f=>!touched.Contains(f.ID)))if(!file.Bytes.SequenceEqual(original[file.ID]))throw new Exception("Unrelated FMG changed");
        var path=Path.Combine(output,Message);Directory.CreateDirectory(Path.GetDirectoryName(path)!);text.Write(path);
        foreach(var file in BND4.Read(path).Files)if(!file.Bytes.SequenceEqual(text.Files.Single(f=>f.ID==file.ID).Bytes))throw new Exception("Spirit text roundtrip failed");
        Console.WriteLine($"Verified {specs.Length} spirits x {SpiritLevelAssets.Max+1} levels x 3 text tables; {repaired} repairs; unrelated text preserved");
    }
    static int I(PARAM.Row row,string field)=>Convert.ToInt32(row[field].Value);
    public static void PatchLocalizedText(string input,string output,string language,string templates) {
        if(language is not ("zhocn" or "engus" or "zhotw")||Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate output and supported language required");
        var specs=File.ReadAllLines(Path.Combine(input,"custom-spirit-definitions.tsv")).Select(l=>l.Split('|')).ToArray();
        var values=JsonSerializer.Deserialize<string[]>(File.ReadAllText(templates))??throw new Exception("Missing spirit translations");
        if(values.Length!=specs.Length*3||values.Any(string.IsNullOrWhiteSpace)||language=="engus"&&values.Any(v=>v.Any(c=>c>='\u3400'&&c<='\u9fff')))throw new Exception("Incomplete spirit translations");
        string relative=$"msg/{language}/item_dlc02.msgbnd.dcx";
        var text=BND4.Read(Path.Combine(input,relative));var before=text.Files.ToDictionary(f=>f.ID,f=>f.Bytes.ToArray());
        var managed=specs.SelectMany(p=>Enumerable.Range(int.Parse(p[0]),40)).ToHashSet();
        int changed=0;
        var tables=new[]{"GoodsName","GoodsInfo","GoodsCaption"};
        for(int table=0;table<tables.Length;table++) {
            var file=text.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name).Split("_dlc")[0]==tables[table]&&FMG.Read(f.Bytes).Entries.Any(e=>e.ID==200000));
            var fmg=FMG.Read(file.Bytes);var original=FMG.Read(before[file.ID]).Entries.Where(e=>!managed.Contains(e.ID)).ToDictionary(e=>e.ID,e=>e.Text);
            fmg.Entries.RemoveAll(e=>managed.Contains(e.ID));
            for(int family=0;family<specs.Length;family++)for(int level=0;level<40;level++) {
                string value=values[family*3+table]+(table==0&&level>0?(language=="engus"?" +":"＋")+level:"");
                fmg.Entries.Add(new FMG.Entry(int.Parse(specs[family][0])+level,value));changed++;
            }
            fmg.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));
            if(fmg.Entries.Where(e=>!managed.Contains(e.ID)).Any(e=>!original.TryGetValue(e.ID,out var old)||old!=e.Text))throw new Exception("Unrelated text changed");
            file.Bytes=fmg.Write();
        }
        var dest=Path.Combine(output,relative);Directory.CreateDirectory(Path.GetDirectoryName(dest)!);text.Write(dest);
        foreach(var f in BND4.Read(dest).Files)if(!f.Bytes.SequenceEqual(text.Files.Single(x=>x.ID==f.ID).Bytes))throw new Exception("Localized spirit text roundtrip failed");
        Console.WriteLine($"PASS: {specs.Length} spirits x40 levels x3 {language} text tables ({changed} entries)");
    }
    static void Set(PARAM.Row row,string field,int value)=>row[field].Value=Convert.ChangeType(value,row[field].Value.GetType());
    public static void Patch(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging required");
        var specs=File.ReadAllLines(Path.Combine(input,"custom-spirit-definitions.tsv")).Select(l=>{
            var p=l.Split('|');return new Spec(int.Parse(p[0]),int.Parse(p[1]),int.Parse(p[2]),int.Parse(p[3]),int.Parse(p[4]),int.Parse(p[5]),int.Parse(p[6]),p[7],p[8]);
        }).ToArray();
        // 编号按行连续：第 n 行是 270000+n*1000（调试菜单与运行时按这个从 BuddyParam 反推骨灰）；第 10 列 dlc 表示 DLC 怪物的模型
        if(specs.Length<12||specs.Select(s=>s.Id).Distinct().Count()!=specs.Length||specs.Any(s=>s.Tier is <1 or >3)||specs.Where((s,i)=>s.Id!=270000+i*1000).Any())throw new Exception("Invalid custom spirit definitions");
        // 没有 Oodle（Linux）时读不了地图和 dcx 文本：只写参数与奖励表，地图模型检查和物品文本留给 Windows 上再跑一次（已有的行会跳过）
        bool oodle=Environment.GetEnvironmentVariable("TOWER_NO_OODLE")!="1";
        if(!oodle)Console.WriteLine("TOWER_NO_OODLE=1: skipping map model checks and item text; rerun on Windows to finish.");
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        var original=reg.Files.ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());
        var defs=Environment.GetEnvironmentVariable("TOWER_PARAMDEFS")??"work/SoulsRandomizers/diste/Defs";
        BinderFile File_(string name)=>reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))==name);
        var tables=new Dictionary<string,PARAM>();
        foreach(var name in new[]{"EquipParamGoods","SpEffectParam","BuddyParam","NpcParam","NpcThinkParam"}) {
            var p=PARAM.Read(File_(name).Bytes);p.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(defs,(name=="SpEffectParam"?"SpEffect":name)+".xml")));tables.Add(name,p);
        }
        var index=tables.ToDictionary(t=>t.Key,t=>t.Value.Rows.ToDictionary(r=>r.ID));
        PARAM.Row Row(string table,int id)=>index[table].TryGetValue(id,out var row)?row:throw new Exception($"Missing source {table}/{id}");
        void Add(string table,PARAM.Row row) {
            if(!index[table].TryAdd(row.ID,row))throw new Exception($"Custom spirit ID collision: {table}/{row.ID}");
            tables[table].Rows.Add(row);
        }
        var ally=Row("NpcParam",121000000);var allyThink=Row("NpcThinkParam",121000000);
        var sourceBuddy=Row("BuddyParam",20000000);
        var mapNames=!oodle?Enumerable.Empty<string>():File.ReadAllLines(Path.Combine(input,"arenas-built.txt")).Where(l=>!l.StartsWith('#')&&!string.IsNullOrWhiteSpace(l)).Select(l=>l.Split('|')[1])
            .Concat(File.ReadAllLines(Path.Combine(input,"battlefields.txt")).Select(l=>l.Split('|')[1])).Distinct();
        var arenaModels=mapNames.ToDictionary(m=>m,m=>MSBE.Read(Path.Combine(input,"map/mapstudio",m+".msb.dcx")).Models.Enemies.Select(e=>e.Name).ToHashSet());
        var audit=new List<object>();
        for(int family=0;family<specs.Length;family++) {
            var s=specs[family];int npcId=100000000+s.Model*10000+8000+family,thinkId=npcId;
            int sourceMaps=oodle?arenaModels.Values.Count(models=>models.Contains($"c{s.Model:D4}")):-1;
            if(sourceMaps==0)throw new Exception($"Summon model c{s.Model:D4} not present in existing arena resources");
            // 已经生成过的骨灰（重跑或追加时）：参数保留原样，只核对名字
            if(index["NpcParam"].TryGetValue(npcId,out var existing)) {
                // 已有行保持原样（之后的联机对齐补丁可能改过 AI 字段，重新套用会与校验冲突）
                if(!index["EquipParamGoods"].ContainsKey(s.Id+SpiritLevelAssets.Max)||!existing.Name.StartsWith("Tower custom spirit "))throw new Exception($"Custom spirit ID collision: NpcParam/{npcId}");
                // 定义表里改过名字的骨灰（如 大型银色泪滴 → 铁球）：参数行只是内部标签，跟着改名，不再中止
                if(existing.Name!="Tower custom spirit "+s.Name){Console.WriteLine($"Relabel NpcParam/{npcId}: {existing.Name} -> Tower custom spirit {s.Name}");existing.Name="Tower custom spirit "+s.Name;}
                audit.Add(new {s.Id,s.Model,s.Name,s.Tier,s.Hp,npcId,thinkId,levels=40,team=47,sourceMaps,liveTested=false});continue;
            }
            var npc=new PARAM.Row(Row("NpcParam",s.Npc)){ID=npcId,Name="Tower custom spirit "+s.Name};
            int sourceSp0=I(npc,"spEffectID0");
            bool hadTrollKnightMarker=Enumerable.Range(0,32).Any(slot=>I(npc,$"spEffectID{slot}")==10144);
            Set(npc,"GameClearSpEffectID",I(ally,"GameClearSpEffectID"));Set(npc,"dlcGameClearSpEffectID",I(ally,"dlcGameClearSpEffectID"));
            Set(npc,"teamType",I(ally,"teamType"));Set(npc,"hp",s.Hp);Set(npc,"getSoul",0);
            Set(npc,"itemLotId_enemy",-1);Set(npc,"itemLotId_map",-1);
            // Use the native spirit's allegiance/scaling effects; retain model-specific move effects and non-default animIdOffset (5401/5402/5404).
            foreach(int slot in Enumerable.Range(0,15).Concat(Enumerable.Range(25,7)))Set(npc,$"spEffectID{slot}",I(ally,$"spEffectID{slot}"));
            if(sourceSp0 is >=5401 and <=5409)Set(npc,"spEffectID0",sourceSp0);
            if(hadTrollKnightMarker&&I(npc,"spEffectID15")<=0)Set(npc,"spEffectID15",10144);
            for(int slot=15;slot<25;slot++)if(I(npc,$"spEffectID{slot}")==4301)Set(npc,$"spEffectID{slot}",4302);
            Add("NpcParam",npc);
            var think=new PARAM.Row(Row("NpcThinkParam",s.Think)){ID=thinkId,Name="Tower custom spirit AI "+s.Name};
            Set(think,"isBuddyAI",1);
            Set(think,"TeamAttackEffectivity",0);Set(think,"thinkAttr_doAdmirer",0);
            if(s.Id==309000)SilverSphereAssets.ConfigureThink(think);
            if(s.Model is 5391 or 4601 or 4600) {
                Set(think,"logicId",10000);Set(think,"disableLocalSteering",0);
                if(I(think,"eye_dist")<100)Set(think,"eye_dist",100);
                Set(think,"eye_angX",180);Set(think,"eye_angY",180);Set(think,"disableDark",1);
            }
            foreach(var field in new[]{"maxBackhomeDist","backhomeDist","backhomeBattleDist"})Set(think,field,I(allyThink,field));
            Add("NpcThinkParam",think);
            for(int level=0;level<=SpiritLevelAssets.Max;level++) {
                int trigger=610000000+family*40000+level*1000,buddyId=1600000000+family*40000+level*1000;
                var triggerEffect=new PARAM.Row(Row("SpEffectParam",200000)){ID=trigger,Name=$"Tower custom spirit trigger {s.Id}+{level}"};
                Add("SpEffectParam",triggerEffect);
                int scaling=level<=10?290000+level:tables["SpEffectParam"].Rows.Single(r=>r.Name==$"Tower spirit scaling 290010+{level}").ID;
                var buddy=new PARAM.Row(sourceBuddy){ID=buddyId,Name=$"Tower custom spirit buddy {s.Id}+{level}"};
                Set(buddy,"triggerSpEffectId",trigger);Set(buddy,"npcParamId",npcId);Set(buddy,"npcThinkParamId",thinkId);
                Set(buddy,"npcParamId_ridden",-1);Set(buddy,"npcThinkParamId_ridden",-1);Set(buddy,"npcPlayerInitParamId",-1);
                // Enemy animations do not necessarily contain the native ashes' summon animation.
                Set(buddy,"generateAnimId",-1);
                if(s.Id==309000)SilverSphereAssets.ConfigureBuddy(buddy);
                for(int n=0;n<=10;n++)Set(buddy,$"dopingSpEffect_lv{n}",scaling);
                Add("BuddyParam",buddy);
                var goods=new PARAM.Row(Row("EquipParamGoods",200000+Math.Min(level,10))){ID=s.Id+level,Name=$"Tower custom spirit {s.Name}+{level}"};
                Set(goods,"refId_default",trigger);Set(goods,"iconId",I(Row("EquipParamGoods",s.IconSource),"iconId"));
                Set(goods,"rarity",s.Tier);Set(goods,"reinforceGoodsId",level==SpiritLevelAssets.Max?-1:s.Id+level+1);
                Set(goods,"reinforceMaterialId",700000);Set(goods,"reinforcePrice",0);Set(goods,"consumeMP",0);Set(goods,"consumeHP",-1);
                Add("EquipParamGoods",goods);
                if(I(npc,"teamType")!=47||I(think,"isBuddyAI")!=1||I(npc,"getSoul")!=0||I(npc,"itemLotId_enemy")!=-1||
                    !index["SpEffectParam"].ContainsKey(scaling)||I(buddy,"triggerSpEffectId")!=I(goods,"refId_default"))
                    throw new Exception("Custom spirit allegiance/reference mismatch");
            }
            audit.Add(new {s.Id,s.Model,s.Name,s.Tier,s.Hp,npcId,thinkId,levels=40,team=47,sourceMaps,liveTested=false});
        }
        foreach(var (name,p) in tables){p.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));File_(name).Bytes=p.Write();}
        Directory.CreateDirectory(output);var path=Path.Combine(output,"regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(path,reg);
        var check=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(path);
        foreach(var file in check.Files) {
            var name=Path.GetFileNameWithoutExtension(file.Name.Replace('\\','/'));
            if(!tables.TryGetValue(name,out var p)) {if(!file.Bytes.SequenceEqual(original[file.Name]))throw new Exception("Unrelated table changed");continue;}
            var before=PARAM.Read(original[file.Name]);before.ApplyParamdef(p.AppliedParamdef);
            var actual=PARAM.Read(file.Bytes);actual.ApplyParamdef(p.AppliedParamdef);var rows=actual.Rows.ToDictionary(r=>r.ID);
            if(actual.Rows.Count!=p.Rows.Count)throw new Exception("Custom spirit row count mismatch");
            foreach(var row in before.Rows)foreach(var cell in row.Cells)
                if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value,rows[row.ID][cell.Def.InternalName].Value))throw new Exception($"Existing row changed: {name}/{row.ID}");
            foreach(var row in p.Rows)foreach(var cell in row.Cells)
                if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value,rows[row.ID][cell.Def.InternalName].Value))throw new Exception("Custom spirit serialization mismatch");
        }
        if(oodle)PatchText(input,output);
        var catalog=File.ReadAllLines(Path.Combine(input,"reward-catalog.txt")).ToList();
        var details=File.ReadAllLines(Path.Combine(input,"reward-details.tsv")).ToList();
        var rarities=File.ReadAllLines(Path.Combine(input,"reward-rarities.tsv")).ToList();
        foreach(var s in specs) {
            uint full=0x40000000u|(uint)s.Id;int icon=I(Row("EquipParamGoods",s.Id),"iconId");
            bool listed=catalog.Any(l=>l.StartsWith($"spirit|{s.Id}|")),detailed=details.Any(l=>l.StartsWith(full+"\t")),rated=rarities.Any(l=>l.StartsWith(full+"\t"));
            if(listed&&detailed&&rated)continue;
            if(listed||detailed||rated)throw new Exception("Custom spirit catalog partially present: "+s.Id);
            if(new FileInfo(Path.Combine(input,"reward-icons",icon+".rgba")).Length!=160*160*4)throw new Exception("Custom spirit icon missing");
            catalog.Add($"spirit|{s.Id}|{s.Name}");rarities.Add($"{full}\t{s.Tier}");
            details.Add($"{full}\t{icon}\t{s.Name}\t{s.Info}\t{s.Info}\\n\\n可强化至 +39。每次召唤消耗一份骨灰。\t召唤消耗：0 专注值、0 生命值。\\n装备到快捷栏后，在战斗区域召唤。\t");
        }
        File.WriteAllLines(Path.Combine(output,"reward-catalog.txt"),catalog);
        File.WriteAllLines(Path.Combine(output,"reward-details.tsv"),details);
        File.WriteAllLines(Path.Combine(output,"reward-rarities.tsv"),rarities);
        File.WriteAllText(Path.Combine(output,"custom-spirit-build.json"),JsonSerializer.Serialize(audit,new JsonSerializerOptions{WriteIndented=true}));
        if(oodle) {
            SpiritBalanceAssets.Patch(output,output,input);
            SpiritVisualAssets.Patch(output,output);
            SpiritNetAssets.Patch(output,output);
            SpiritModelAssets.Patch(input,output);
        }
        Console.WriteLine($"Verified {specs.Length} custom spirits × 40 levels, friendly NPC/AI, no drops, summon references and texts; model sources found across {arenaModels.Count} maps, existing rows preserved. Live behavior not yet tested.");
    }
}
