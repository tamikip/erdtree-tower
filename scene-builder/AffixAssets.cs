using SoulsFormats;
using System.Globalization;

static class AffixAssets {
    public const int WeaponFirst=100000000,ArmorFirst=10000000,EffectFirst=9850000;
    static readonly string[] Tiers=["普通","稀有","史诗","传说"];
    // 词条池：0–6 为最初的通用词条；7–20 替换了原来的属性点词条（7–11）并扩充，见 AffixPoolPatch
    static readonly string[] Names=["活力","灵慧","耐久","复苏","锋锐","专注","坚韧","战技","处决","坚毅","丰饶","御元","蓄力","凌空","反击","猎手","秘法","祈祷","铁卫","轻捷","甘露"];
    public static int Kinds=>Names.Length;
    // 减伤类词条的百分比（2026-12-01 放宽，见 AffixDefenseAssets）
    public static int PhysicalCut(int tier)=>3+tier;
    public static int PoiseCut(int tier)=>10+4*tier;
    public static int ElementalCut(int tier)=>new[]{6,7,8,10}[tier];
    public static ulong Mix(ulong n) {unchecked {n=(n^(n>>30))*0xbf58476d1ce4e5b9UL;n=(n^(n>>27))*0x94d049bb133111ebUL;return n^(n>>31);}}
    static void Set(PARAM.Row r,string k,object v)=>r[k].Value=Convert.ChangeType(v,r[k].Value.GetType(),CultureInfo.InvariantCulture);
    static int I(PARAM.Row r,string k)=>Convert.ToInt32(r[k].Value);
    static string EffectText(int kind,int tier)=>kind switch {
        0=>$"最大生命 +{2+tier}%",1=>$"最大专注 +{3+tier}%",2=>$"最大耐力 +{2+tier}%",3=>$"耐力恢复速度 +{1+tier}",
        4=>$"各类攻击伤害 +{2+tier}%",5=>$"魔法与祷告专注消耗 -{2+tier}%",6=>$"物理承伤 -{PhysicalCut(tier)}%",
        7=>$"战技伤害 +{6+2*tier}%",8=>$"致命一击伤害 +{8+3*tier}%",9=>$"受到的削韧 -{PoiseCut(tier)}%",10=>$"卢恩获取 +{5+3*tier}%",
        11=>$"元素承伤 -{ElementalCut(tier)}%",12=>$"蓄力重攻击伤害 +{6+2*tier}%",13=>$"跳跃攻击伤害 +{6+2*tier}%",14=>$"防御反击伤害 +{8+2*tier}%",
        15=>$"弓弩伤害 +{5+2*tier}%",16=>$"魔法伤害 +{4+2*tier}%",17=>$"祷告伤害 +{4+2*tier}%",18=>$"防御时精力消耗 -{8+3*tier}%",
        19=>$"动作精力消耗 -{3+tier}%",20=>$"圣杯瓶恢复量 +{4+2*tier}%",
        _=>throw new Exception($"Unknown affix kind {kind}")
    };
    /// 旧词条池（12 种，7–11 为属性点）的说明文字，用于定位并替换已生成的文本
    public static string LegacyText(int kind,int tier)=>kind==6?$"物理承伤 -{1+tier*0.5:0.#}%":kind<7?EffectText(kind,tier):$"{new[]{"力量","灵巧","智力","信仰","感应"}[kind-7]} +{1+tier}";
    public const int LegacyKinds=12;
    // 只对某类攻击生效的词条复制原版护符行，保留其攻击类型过滤
    static int? Template(int kind)=>kind switch {7=>312310,8=>320900,12=>321300,13=>321800,14=>322000,15=>321500,16=>330010,17=>330500,18=>341000,_=>null};
    static float Rate(int kind,int tier)=>1f+kind switch {7=>6+2*tier,8=>8+3*tier,12=>6+2*tier,13=>6+2*tier,14=>8+2*tier,15=>5+2*tier,16=>4+2*tier,17=>4+2*tier,_=>0}/100f;
    public static PARAM.Row CreateEffect(PARAM effects,int kind,int tier) {
        int id=EffectFirst+kind*10+tier;
        if(Template(kind) is int source) {
            var r=new PARAM.Row(effects.Rows.Single(x=>x.ID==source)){ID=id,Name=$"Tower affix {kind}:{tier}"};
            foreach(var (k,v) in new (string,object)[]{("iconId",-1),("effectEndurance",-1f),("spCategory",0),("categoryPriority",0),("saveCategory",-1),("dontDeleteOnDead",0)})Set(r,k,v);
            foreach(var e in new[]{"physics","magic","fire","thunder","dark"})Set(r,e+"AttackRate",Rate(kind,tier));
            foreach(var target in new[]{"Player","Enemy"})foreach(var e in new[]{"Physics","Magic","Fire","Thunder","Dark"})Set(r,$"atk{target}DmgCorrectRate_{e}",1f);
            if(kind==18)Set(r,"guardStaminaMult",1f-(8+3*tier)/100f);
            return r;
        }
        var row=new PARAM.Row(effects.Rows.Single(r=>r.ID==9600011)){ID=id,Name=$"Tower affix {kind}:{tier}"};
        ApplyEffect(row,kind,tier);return row;
    }
    public static string DescribeEffect(int kind,int tier)=>EffectText(kind,tier);
    static void ApplyEffect(PARAM.Row r,int kind,int tier) {
        Set(r,"artsConsumptionRate",1f);
        if(kind<3)Set(r,new[]{"maxHpRate","maxMpRate","maxStaminaRate"}[kind],1f+(kind==1?3+tier:2+tier)/100f);
        else if(kind==3)Set(r,"staminaRecoverChangeSpeed",1+tier);
        else if(kind==4)foreach(var e in new[]{"physics","magic","fire","thunder","dark"})Set(r,e+"AttackPowerRate",1f+(2+tier)/100f);
        else if(kind==5)foreach(var k in new[]{"magicConsumptionRate","miracleConsumptionRate"})Set(r,k,1f-(2+tier)/100f);
        else if(kind==6)foreach(var k in new[]{"slash","blow","thrust","neutral"})Set(r,k+"DamageCutRate",1f-PhysicalCut(tier)/100f);
        else if(kind==9)Set(r,"toughnessDamageCutRate",1f-PoiseCut(tier)/100f);
        else if(kind==10)Set(r,"soulRate",1f+(5+3*tier)/100f);
        else if(kind==11)foreach(var k in new[]{"magic","fire","thunder","dark"})Set(r,k+"DamageCutRate",1f-ElementalCut(tier)/100f);
        else if(kind==19)Set(r,"consumeStaminaRate",1f-(3+tier)/100f);
        else if(kind==20)foreach(var k in new[]{"changeHpEstusFlaskCorrectRate","changeMpEstusFlaskCorrectRate"})Set(r,k,1f+(4+2*tier)/100f);
        else throw new Exception($"Affix kind {kind} needs a template");
    }
    public static void Build(Func<string,PARAM> read,Action<string,PARAM> save,BND4 messages,string input,string output,bool append=false) {
        var effects=read("SpEffectParam");
        if(!append&&effects.Rows.Any(r=>r.ID>=EffectFirst&&r.ID<EffectFirst+Names.Length*10))throw new Exception("Affix effect ID collision");
        for(int kind=0;!append&&kind<Names.Length;kind++)for(int tier=0;tier<4;tier++)effects.Rows.Add(CreateEffect(effects,kind,tier));
        save("SpEffectParam",effects);
        var texts=messages.Files.ToDictionary(f=>f.ID,f=>FMG.Read(f.Bytes));
        var details=File.ReadAllLines(Path.Combine(input,"reward-details.tsv")).Select(l=>l.Split('\t')).ToDictionary(p=>uint.Parse(p[0]));
        var catalog=File.ReadAllLines(Path.Combine(input,"reward-catalog.txt")).Select(l=>l.Split('|')).Where(p=>p[0] is "weapon" or "armor").ToList();
        var manifest=new List<string>();var detailLines=new List<string>();var rarityLines=new List<string>();
        if(append) {
            manifest.AddRange(File.ReadAllLines(Path.Combine(input,"affix-catalog.txt")));
            detailLines.AddRange(File.ReadAllLines(Path.Combine(input,"affix-details.tsv")));
            rarityLines.AddRange(File.ReadAllLines(Path.Combine(input,"affix-rarities.tsv")));
        }
        foreach(var kind in new[]{"weapon","armor"}) {
            bool weapon=kind=="weapon";uint tag=weapon?0u:0x10000000u;
            string param=weapon?"EquipParamWeapon":"EquipParamProtector";
            var p=read(param);var originals=p.Rows.ToArray();var occupied=originals.Select(r=>r.ID).ToHashSet();
            var existing=manifest.Select(l=>l.Split('|')).Where(e=>e[0]==kind).ToArray();
            var known=existing.Select(e=>int.Parse(e[2])).ToHashSet();
            var identityFile=Path.Combine(input,"affix-catalog.txt");
            var identities=(File.Exists(identityFile)?File.ReadAllLines(identityFile):Array.Empty<string>()).Select(l=>l.Split('|')).Where(e=>e[0]==kind)
                .GroupBy(e=>int.Parse(e[2])).ToDictionary(g=>g.Key,g=>(g.Min(e=>int.Parse(e[1]))-(weapon?WeaponFirst:ArmorFirst))/(4*(weapon?10000:1000)));
            int ordinal=identities.Values.DefaultIfEmpty(-1).Max()+1;
            foreach(var entry in catalog.Where(e=>e[0]==kind&&!known.Contains(int.Parse(e[1]))).OrderBy(e=>int.Parse(e[1]))) {
                int baseId=int.Parse(entry[1]);var source=originals.Single(r=>r.ID==baseId);
                int itemOrdinal=identities.TryGetValue(baseId,out var savedOrdinal)?savedOrdinal:ordinal++;
                var family=weapon?originals.Where(r=>r.ID>=baseId&&r.ID<baseId+10000).ToArray():[source];
                var detail=details[tag|(uint)baseId];
                for(int tier=0;tier<4;tier++) {
                    int id=(weapon?WeaponFirst:ArmorFirst)+(itemOrdinal*4+tier)*(weapon?10000:1000);
                    ulong seed=Mix((ulong)baseId^((ulong)tier<<32)^0xa771f1UL);
                    var choices=Enumerable.Range(0,Names.Length).OrderBy(i=>Mix(seed^(ulong)i)).ToArray();
                    var slotNames=weapon?new[]{"residentSpEffectId","residentSpEffectId1","residentSpEffectId2"}:new[]{"residentSpEffectId","residentSpEffectId2","residentSpEffectId3"};
                    int count=Math.Min(tier<2?1:tier,family.Min(r=>slotNames.Count(k=>I(r,k)<=0)));
                    var description=string.Join("\\n",choices.Take(count).Select(i=>EffectText(i,tier)));
                    string name=$"{Tiers[tier]}·{entry[2]}";
                    PARAM.Row basis=null;
                    foreach(var original in family) {
                        var row=new PARAM.Row(original){ID=id+original.ID-baseId,Name=$"Tower affix {baseId}:{tier}"};
                        if(!occupied.Add(row.ID))throw new Exception("Affix equipment ID collision");
                        double roll=(Mix(seed^(ulong)baseId)%1001)/1000.0;
                        Set(row,"weight",Math.Round(Convert.ToDouble(original["weight"].Value)*(0.92+roll*0.16),2));
                        Set(row,"rarity",tier);Set(row,"sellValue",WeaponSaleAssets.Price(tier));
                        if(weapon) {
                            foreach(var f in new[]{"attackBasePhysics","attackBaseMagic","attackBaseFire","attackBaseThunder","attackBaseDark"})
                                Set(row,f,Math.Clamp((int)Math.Round(I(original,f)*(0.96+roll*0.08+tier*AffixQualityAssets.AttackStep)),0,ushort.MaxValue));
                            // Seeded by name length, so INT and FAI share a roll; frozen because v1 variants are already in released runs.
                            foreach(var f in new[]{"correctStrength","correctAgility","correctMagic","correctFaith","correctLuck"})
                                Set(row,f,Math.Round(Convert.ToDouble(original[f].Value)*(0.92+(Mix(seed^(ulong)f.Length)%1001)/1000.0*0.16+tier*AffixQualityAssets.ScalingStep),2));
                            foreach(var f in row.Cells.Where(c=>c.Def.InternalName.StartsWith("originEquipWep")).Select(c=>c.Def.InternalName)) {
                                int origin=I(original,f);
                                if(origin>=baseId&&origin<baseId+10000)Set(row,f,id+origin-baseId);
                                else if(origin>=0)throw new Exception($"Cross-family reinforcement origin {baseId}:{f}:{origin}");
                            }
                        } else {
                            foreach(var f in new[]{"neutral","slash","blow","thrust","magic","fire","thunder","dark"}.Select(k=>k+"DamageCutRate")) {
                                double mitigation=1-Convert.ToDouble(original[f].Value);
                                Set(row,f,Math.Clamp(1-mitigation*(0.95+roll*0.1+tier*0.05),0.1,1));
                            }
                        }
                        int j=0;foreach(var slot in slotNames.Where(k=>I(original,k)<=0).Take(count))Set(row,slot,EffectFirst+choices[j++]*10+tier);
                        p.Rows.Add(row);if(original.ID==baseId)basis=row;
                    }
                    foreach(int textTable in weapon?new[]{11,21,25}:new[]{12,22,26}) {
                        string infoText=description.Replace("\\n","\n");
                        string text=textTable is 11 or 12?name:textTable is 21 or 22?infoText
                            :string.IsNullOrEmpty(infoText)?detail[4].Replace("\\n","\n")
                            :AffixTextFix.FitTop(infoText,detail[4].Replace("\\n","\n"),textTable==25?AffixTextFix.WeaponCaptionLines:AffixTextFix.ProtectorCaptionLines);
                        if(texts[textTable].Entries.Any(e=>e.ID==id))throw new Exception("Affix FMG collision");
                        texts[textTable].Entries.Add(new FMG.Entry(id,text));
                    }
                    string stats=weapon?$"属性要求：无（保留属性补正）\\n基础攻击力（+0，未计属性补正）：\\n物理 {I(basis,"attackBasePhysics")}　魔力 {I(basis,"attackBaseMagic")}　火 {I(basis,"attackBaseFire")}　雷 {I(basis,"attackBaseThunder")}　圣 {I(basis,"attackBaseDark")}\\n重量：{basis["weight"].Value}":$"重量：{basis["weight"].Value}\\n减伤与重量已随机调整；实际防御以装备菜单为准。";
                    manifest.Add($"{kind}|{id}|{baseId}|{tier}|{name}");
                    detailLines.Add(string.Join('\t',new[]{(tag|(uint)id).ToString(),detail[1],name,description,string.IsNullOrEmpty(description)?detail[4]:detail[4]+"\\n\\n"+description,stats,detail[6]}));
                    rarityLines.Add($"{tag|(uint)id}\t{tier}");
                }
            }
            save(param,p);
        }
        foreach(var file in messages.Files) {texts[file.ID].Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));file.Bytes=texts[file.ID].Write();}
        File.WriteAllLines(Path.Combine(output,"affix-catalog.txt"),manifest);
        File.WriteAllLines(Path.Combine(output,"affix-details.tsv"),detailLines);
        File.WriteAllLines(Path.Combine(output,"affix-rarities.tsv"),rarityLines);
        Console.WriteLine($"Built {manifest.Count} affixed equipment variants and {Names.Length*4} effects");
    }
    public static void Patch(string input,string output,bool advanced=false,bool append=false) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging directory required");
        Directory.CreateDirectory(output);
        File.Copy(Path.Combine(input,"reward-catalog.txt"),Path.Combine(output,"reward-catalog.txt"),true);
        if(append&&File.Exists(Path.Combine(input,"random-ashes.tsv")))File.Copy(Path.Combine(input,"random-ashes.tsv"),Path.Combine(output,"random-ashes.tsv"),true);
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        var before=reg.Files.ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());
        var originals=new Dictionary<string,PARAM>();var generated=new Dictionary<string,PARAM>();
        PARAM Read(string name) {
            var p=PARAM.Read(reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==name).Bytes);
            var def=PARAMDEF.XmlDeserialize("work/SoulsRandomizers/diste/Defs/"+(name=="SpEffectParam"?"SpEffect":name)+".xml");
            if(p.ParamType!=def.ParamType||p.DetectedSize!=def.GetRowSize())throw new Exception("Affix paramdef mismatch");
            p.ApplyParamdef(def);originals[name]=p;return p;
        }
        void Save(string name,PARAM p) {p.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));generated[name]=p;reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==name).Bytes=p.Write();}
        var messages=BND4.Read(Path.Combine(input,"msg/zhocn/item_dlc02.msgbnd.dcx"));
        var originalText=messages.Files.ToDictionary(f=>f.ID,f=>FMG.Read(f.Bytes).Entries.Select(e=>(e.ID,e.Text)).ToArray());
        if(advanced)AdvancedAffixAssets.Build(Read,Save,messages,input,output,append);else Build(Read,Save,messages,input,output,append);
        var path=Path.Combine(output,"regulation.bin");SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(path,reg);
        if(new FileInfo(path).Length>4799*1024)throw new Exception("Affixed regulation exceeds the game's regulation size limit");
        var check=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(path);
        var effectIds=generated["SpEffectParam"].Rows.Select(e=>e.ID).ToHashSet();
        foreach(var f in check.Files) {
            var name=Path.GetFileNameWithoutExtension(f.Name);
            if(!generated.ContainsKey(name)) {if(!before[f.Name].SequenceEqual(f.Bytes))throw new Exception("Unrelated parameter changed");continue;}
            if(!reg.Files.Single(x=>x.Name==f.Name).Bytes.SequenceEqual(f.Bytes))throw new Exception("Affix encryption roundtrip mismatch");
            var actual=PARAM.Read(f.Bytes);actual.ApplyParamdef(generated[name].AppliedParamdef);
            var old=PARAM.Read(before[f.Name]);old.ApplyParamdef(actual.AppliedParamdef);
            var rows=actual.Rows.ToDictionary(r=>r.ID);
            foreach(var r in old.Rows)foreach(var c in r.Cells)
                if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(c.Value,rows[r.ID][c.Def.InternalName].Value))throw new Exception("Original equipment or effect changed");
            if(name=="EquipParamWeapon")foreach(var r in actual.Rows.Where(r=>r.ID>=WeaponFirst)) {
                foreach(var c in r.Cells.Where(c=>c.Def.InternalName.StartsWith("originEquipWep")))if(Convert.ToInt32(c.Value)>=0&&!rows.ContainsKey(Convert.ToInt32(c.Value)))throw new Exception("Dangling affix reinforcement origin");
                if(new[]{"properStrength","properAgility","properMagic","properFaith","properLuck"}.Any(k=>I(r,k)!=0))throw new Exception("Affix reintroduced ability requirements");
            }
            if(name is "EquipParamWeapon" or "EquipParamProtector")foreach(var r in actual.Rows.Where(r=>r.Name?.StartsWith("Tower affix ")==true)) {
                var fields=name=="EquipParamWeapon"?new[]{"residentSpEffectId","residentSpEffectId1","residentSpEffectId2"}:new[]{"residentSpEffectId","residentSpEffectId2","residentSpEffectId3"};
                foreach(var k in fields)if(I(r,k)>=EffectFirst&&I(r,k)<EffectFirst+Names.Length*10&&!effectIds.Contains(I(r,k)))throw new Exception($"Dangling new affix effect {r.ID}:{k}:{I(r,k)}");
            }
        }
        var msgDir=Path.Combine(output,"msg/zhocn");Directory.CreateDirectory(msgDir);messages.Write(Path.Combine(msgDir,"item_dlc02.msgbnd.dcx"));
        foreach(var file in BND4.Read(Path.Combine(msgDir,"item_dlc02.msgbnd.dcx")).Files) {
            var entries=FMG.Read(file.Bytes).Entries.ToDictionary(e=>e.ID,e=>e.Text);
            foreach(var entry in originalText[file.ID])if(!entries.TryGetValue(entry.ID,out var text)||text!=entry.Text)throw new Exception("Original item text changed");
        }
        string Hash(string file)=>Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(File.ReadAllBytes(file)));
        File.WriteAllText(Path.Combine(output,advanced?"affix-v2-build.json":"affix-build.json"),System.Text.Json.JsonSerializer.Serialize(new {
            sourceRegulationSha256=Hash(Path.Combine(input,"regulation.bin")),sourceItemTextSha256=Hash(Path.Combine(input,"msg/zhocn/item_dlc02.msgbnd.dcx")),
            builtRegulationSha256=Hash(path),builtItemTextSha256=Hash(Path.Combine(msgDir,"item_dlc02.msgbnd.dcx")),
            variants=File.ReadAllLines(Path.Combine(output,advanced?"affix-v2-catalog.txt":"affix-catalog.txt")).Length,effects=Names.Length*4,
            originalParametersPreserved=true,originalTextPreserved=true,reinforcementOriginsVerified=true,newEffectReferencesVerified=true
        },new System.Text.Json.JsonSerializerOptions{WriteIndented=true}));
        Console.WriteLine($"Verified all original rows preserved, origins/effects valid, no requirements, regulation {new FileInfo(path).Length} bytes");
    }
}
