using SoulsFormats;
// 怪物池参数：为 enemy-pools.txt 中尚无参数行的敌人补上 900000000+模型号×10000，
// 做法与 NativeAssets（复制原版基础行，去掉掉落，按池内卢恩给魂）及 BalanceAssets（生命、卢恩倍率）相同。已有行不动，可重复运行。
static class EnemyPoolAssets {
    static void Set(PARAM.Row r,string k,object v)=>r[k].Value=Convert.ChangeType(v,r[k].Value.GetType());
    public static void Patch(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging output required");
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        BinderFile File_(string name)=>reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))==name);
        PARAM Read(string name) {var p=PARAM.Read(File_(name).Bytes);p.ApplyParamdef(PARAMDEF.XmlDeserialize($"work/SoulsRandomizers/diste/Defs/{name}.xml"));return p;}
        var npcs=Read("NpcParam");var think=Read("NpcThinkParam");var before=npcs.Rows.Count;
        var added=new List<int>();
        // Verified source AI from the DLC map placements; these models/variants share differently numbered AI rows.
        // 58400090: 双头剑黑骑士（58400390, spEffect 5402）原配 58400090 为大锤 battleGoalID=584000，替换为双头剑 AI 58401090（battleGoalID=584010）。
        foreach(var (id,sourceId,replace) in new[]{(52510000,52512010,false),(50610000,50600200,false),(58500000,58500100,true),(58400090,58401090,true)}) {
            if(replace)think.Rows.RemoveAll(r=>r.ID==id);
            if(!think.Rows.Any(r=>r.ID==id))think.Rows.Add(new PARAM.Row(think.Rows.Single(r=>r.ID==sourceId)){ID=id,Name="Tower DLC AI alias"});
        }
        foreach(var p in File.ReadAllLines(Path.Combine(input,"enemy-pools.txt")).Select(l=>l.Split('|'))) {
            // 扩充怪池的变体在第 8、9 列写明原版参数行与 AI 行（与 native/src/enemies.rs 一致）；其余用模型号×10000
            int model=int.Parse(p[2]),sourceId=p.Length>8?int.Parse(p[7]):model*10000,thinkId=p.Length>8?int.Parse(p[8]):model*10000,id=900000000+sourceId,runes=int.Parse(p[3]);
            if(sourceId/10000!=model||thinkId/100000!=sourceId/100000)throw new Exception($"Variant rows must belong to model {model}");
            if(!think.Rows.Any(r=>r.ID==thinkId))throw new Exception($"Missing enemy AI: {thinkId}");
            var source=npcs.Rows.SingleOrDefault(r=>r.ID==sourceId)??throw new Exception($"Missing enemy base parameters: {sourceId}");
            // 已有行必须是怪池自己生成的（防止模型号算出的编号撞上别的系统的参数段，例如史东薇尔卢恩的 970000000）
            var existing=npcs.Rows.SingleOrDefault(r=>r.ID==id);
            if(existing!=null){if(existing.Name!="Tower rune-only enemy"&&id>=900000000+2000*10000)throw new Exception($"Enemy pool id collides with another parameter row: {id} {existing.Name}");continue;}
            var row=new PARAM.Row(source){ID=id,Name="Tower rune-only enemy"};
            Set(row,"itemLotId_enemy",-1);Set(row,"itemLotId_map",-1);Set(row,"isSoulGetByBoss",0);
            Set(row,"hp",BalanceAssets.ScaleHp(Convert.ToInt64(source["hp"].Value)));Set(row,"getSoul",BalanceAssets.Scale(runes));
            // 狼、骷髅与扩充怪池（第 7 列 ext）：生成时直接套上本幕档位（tower-scaling-patch 不再整表重跑）
            bool ext=p.Length>6&&p[6]=="ext";
            if(model is 3510 or 4070||ext)TowerScalingAssets.Apply(row,TowerScalingAssets.Tiers(input)[int.Parse(p[0])][p[1]=="elite"?1:0]);
            npcs.Rows.Add(row);added.Add(id);
        }
        npcs.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));File_("NpcParam").Bytes=npcs.Write();
        think.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));File_("NpcThinkParam").Bytes=think.Write();
        var others=reg.Files.Where(f=>!new[]{"NpcParam","NpcThinkParam"}.Contains(Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/')))).ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());
        Directory.CreateDirectory(output);var path=Path.Combine(output,"regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(path,reg);
        if(new FileInfo(path).Length>4799*1024)throw new Exception("Regulation exceeds the game's size limit");
        var check=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(path);
        foreach(var f in check.Files.Where(f=>others.ContainsKey(f.Name)))if(!f.Bytes.SequenceEqual(others[f.Name]))throw new Exception($"Unrelated param changed: {f.Name}");
        var after=PARAM.Read(check.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))=="NpcParam").Bytes);after.ApplyParamdef(npcs.AppliedParamdef);
        if(after.Rows.Count!=before+added.Count)throw new Exception("Unexpected NpcParam row count");
        Console.WriteLine($"Added {added.Count} tower enemy parameter rows ({string.Join(",",added)}); existing rows and other params unchanged");
    }
}
