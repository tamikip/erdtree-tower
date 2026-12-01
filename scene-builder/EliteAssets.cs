using SoulsFormats;
static class EliteAssets {
    // 只能往后追加（第 i 个的效果是 9700000+i，与 src/elite.rs 的 BUFFS 一致）；2026-11-29 追加 33 种
    public static readonly int[] Buffs=[1000,1010,1020,1030,1040,1060,1070,1080,1090,1150,2060,2130,2180,2200,3000,3040,1160,1170,1180,1190,1200,1210,1230,2070,2090,2100,2110,2120,2150,2220,3060,3070,4000,4010,4020,4030,4040,4050,4060,4100,4110,5020,7030,8020,8030,8040,8110,8130,8140];
    public const int First=9700000;
    public static void Build(PARAM effects,PARAM accessories,Action<string,PARAM> save) {
        for(int i=0;i<Buffs.Length;i++) {
            var accessory=accessories.Rows.Single(r=>r.ID==Buffs[i]);
            var source=effects.Rows.Single(r=>r.ID==Convert.ToInt32(accessory["refId"].Value));
            var row=new PARAM.Row(source){ID=First+i,Name="Tower elite permanent talisman"};
            if(effects.Rows.Any(r=>r.ID==row.ID))throw new Exception("Elite effect ID conflict");
            foreach(var (key,value) in new[]{("effectEndurance",-1),("spCategory",0),("categoryPriority",0),("saveCategory",-1),("dontDeleteOnDead",0)})row[key].Value=Convert.ChangeType(value,row[key].Value.GetType());
            effects.Rows.Add(row);
        }
        save("SpEffectParam",effects);
    }
    /// 增量：给已打过补丁的 regulation 补上新追加护符的效果行（已有的逐格校验不动），其余参数不变
    public static void Append(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging output required");
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        BinderFile File_(string n)=>reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))==n);
        PARAM Read(string n,string d){var p=PARAM.Read(File_(n).Bytes);p.ApplyParamdef(PARAMDEF.XmlDeserialize($"work/SoulsRandomizers/diste/Defs/{d}.xml"));return p;}
        var effects=Read("SpEffectParam","SpEffect");var accessories=Read("EquipParamAccessory","EquipParamAccessory");var goods=Read("EquipParamGoods","EquipParamGoods");
        var before=effects.Rows.Count;int added=0;
        for(int i=0;i<Buffs.Length;i++) {
            if(effects.Rows.Any(r=>r.ID==First+i)) {if(effects.Rows.Single(r=>r.ID==First+i).Name!="Tower elite permanent talisman")throw new Exception($"Elite effect ID conflict: {First+i}");continue;}
            var accessory=accessories.Rows.Single(r=>r.ID==Buffs[i]);
            var source=effects.Rows.Single(r=>r.ID==Convert.ToInt32(accessory["refId"].Value));
            var row=new PARAM.Row(source){ID=First+i,Name="Tower elite permanent talisman"};
            foreach(var (key,value) in new[]{("effectEndurance",-1),("spCategory",0),("categoryPriority",0),("saveCategory",-1),("dontDeleteOnDead",0)})row[key].Value=Convert.ChangeType(value,row[key].Value.GetType());
            effects.Rows.Add(row);added++;
        }
        effects.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));File_("SpEffectParam").Bytes=effects.Write();
        var others=reg.Files.Where(f=>f.Name!=File_("SpEffectParam").Name).ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());
        Directory.CreateDirectory(output);var path=Path.Combine(output,"regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(path,reg);
        var check=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(path);
        foreach(var f in check.Files.Where(f=>others.ContainsKey(f.Name)))if(!f.Bytes.SequenceEqual(others[f.Name]))throw new Exception($"Unrelated param changed: {f.Name}");
        var after=PARAM.Read(check.Files.Single(f=>!others.ContainsKey(f.Name)).Bytes);after.ApplyParamdef(effects.AppliedParamdef);
        if(after.Rows.Count!=before+added)throw new Exception("Unexpected effect count");
        Verify(after,accessories,goods);
        Console.WriteLine($"Added {added} elite talisman effects");
    }
    public static void Verify(PARAM effects,PARAM accessories,PARAM goods) {
        var changed=new HashSet<string>{"effectEndurance","spCategory","categoryPriority","saveCategory","dontDeleteOnDead"};
        for(int i=0;i<Buffs.Length;i++) {
            var accessory=accessories.Rows.Single(r=>r.ID==Buffs[i]);
            foreach(var field in new[]{"residentSpEffectId1","residentSpEffectId2","residentSpEffectId3","residentSpEffectId4"})if(Convert.ToInt32(accessory[field].Value)>0)throw new Exception("Unsupported multi-effect elite talisman");
            var source=effects.Rows.Single(r=>r.ID==Convert.ToInt32(accessory["refId"].Value));
            var row=effects.Rows.Single(r=>r.ID==First+i);
            foreach(var cell in source.Cells.Where(c=>!changed.Contains(c.Def.InternalName)))if(!Equals(cell.Value,row[cell.Def.InternalName].Value))throw new Exception("Elite talisman effect differs from original");
            if(Convert.ToSingle(row["effectEndurance"].Value)!=-1||Convert.ToInt32(row["saveCategory"].Value)!=-1)throw new Exception("Elite effect lifetime invalid");
        }
        foreach(int id in new[]{10020,8185}.Concat(Enumerable.Range(1000,26)).Concat(Enumerable.Range(1050,26)))if(!goods.Rows.Any(r=>r.ID==id))throw new Exception("Missing native tear/flask item");
        Console.WriteLine($"Verified {Buffs.Length} original talisman effects, sacred tear and all 12 flask upgrades");
    }
}
