using SoulsFormats;

static partial class AffixTextFix {
    public const int PoolNameFirst=9610000,BarNameFirst=9700000,BarNameStride=200,BossNameFirst=9600000,BarMarker=9620099;
    // 新增 8 种 Boss 词条后的组合：接在最早的 111 个组合之后，编号区间与标记见 src/boss_affixes.rs
    public const int LegacyCombos=111,BarNameSecond=9722200,BarNameSecondStride=144,BarMarkerV2=9620098,BarTagTest=9799999;
    // 之后追加的 Boss（名称序号 140 起，追忆与 DLC）：序号 144 起的新组合名称放在第三段，写好后加入第三个标记（见 src/boss_affixes.rs）
    public const int LateBossFirst=140,BarNameThird=9740000,BarNameThirdStride=64,BarMarkerV3=9620097;
    // 怪池名字第 256 个以后放第二段（与 src/boss_affixes.rs 的 pool_bar_name 一致）
    public const int PoolBarNameSecond=99000000,PoolBarNameSecondStride=64;
    public static int PoolBarName(int combo,int index)=>index<PoolBarNameStride?PoolBarNameFirst+combo*PoolBarNameStride+index
        :index<PoolBarNameStride+PoolBarNameSecondStride?PoolBarNameSecond+combo*PoolBarNameSecondStride+index-PoolBarNameStride
        :throw new ArgumentOutOfRangeException(nameof(index),"Enemy name index exceeds affix bar ranges");
    public const int PoolBarNameFirst=98000000,PoolBarNameStride=256,BarMarkerV4=9620100;
    public const int PreAdaptiveCombos=215,BarNameAdaptive=9750000,BarNameAdaptiveStride=256,BarMarkerV5=9620101,BarMarkerV6=9620102,BarMarkerV7=9620103;
    // 物品名颜色标签测试：把爬塔里用不到的原版道具“饶舌头颅”（2207）的名字换成带颜色标签的文字，调试菜单可以发放，用来确认原版菜单是否支持标签
    public const int TagTestGoods=2207;
    public const string TagTestGoodsName="<font color=\"#F2C85C\">传说</font>·<font color=\"#68CC92\">灵巧</font>/<font color=\"#EECE6C\">信仰</font>·颜色标签测试";
    // 与 src/boss_affixes.rs 的 bar_name 相同：最早的组合 9700000 + 组合序号 × 200 + Boss 名称序号，之后的 9722200 + (组合序号 − 111) × 144 + Boss 名称序号，
    // 名称序号 144 起放在第三段 9740000 + (组合序号 − 111) × 64 + (Boss 名称序号 − 144)
    static IEnumerable<(int id,string text)> AffixBarNames(string input,Dictionary<int,string> names,Dictionary<string,string> prefixes=null) {
        string Title(string key,string name)=>(prefixes==null?key:prefixes[key])+" "+name;
        var combos=File.ReadAllLines(Path.Combine(input,"boss-affix-combos.txt")).Select(l=>l.Split('|')).ToArray();
        var majors=File.ReadAllLines(Path.Combine(input,"boss-pool.txt")).Select(l=>l.Split('|')).Select(p=>int.Parse(p[2])).Distinct();
        foreach(var index in majors) {
            if(index>=BarNameSecondStride+BarNameThirdStride||index>=BarNameStride)throw new Exception("Boss name index exceeds affix bar stride");
            var boss=names.GetValueOrDefault(BossNameFirst+index)??throw new Exception($"Missing boss name {BossNameFirst+index}");
            foreach(var combo in combos) {
                int number=int.Parse(combo[0]);
                int id=number>=PreAdaptiveCombos?BarNameAdaptive+(number-PreAdaptiveCombos)*BarNameAdaptiveStride+index
                    :number<LegacyCombos?BarNameFirst+number*BarNameStride+index
                    :index<BarNameSecondStride?BarNameSecond+(number-LegacyCombos)*BarNameSecondStride+index
                    :BarNameThird+(number-LegacyCombos)*BarNameThirdStride+index-BarNameSecondStride;
                yield return (id,Title(combo[1],boss));
            }
        }
        var pool=PoolNames(input);
        if(pool.Count>PoolBarNameStride+PoolBarNameSecondStride)throw new Exception("Enemy name index exceeds affix bar ranges");
        for(int index=0;index<pool.Count;index++)foreach(var combo in combos)
            yield return (PoolBarName(int.Parse(combo[0]),index),Title(combo[1],prefixes==null?pool[index]:names[PoolNameFirst+index]));
        // 调试菜单“血条颜色标签测试”用的文字：确认 Boss 血条是否支持 <font color> 标签（与 native boss_affixes::BAR_TAG_TEST_NAME 相同）
        yield return (BarTagTest,"<font color=\"#E04A3A\">狂暴的</font>·<font color=\"#F2C85C\">黄金律法的</font>·<font color=\"#5CDECC\">迅猛的</font> 颜色标签测试");
    }
    static bool AddMarker(string input,string output,bool allLocales=false) {
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        var file=reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))=="SpEffectParam");
        var effects=PARAM.Read(file.Bytes);
        bool cloneMarker=effects.Rows.Any(r=>r.ID==BarMarkerV6);
        var def=cloneMarker?RegulationMerge.WordDef(effects):PARAMDEF.XmlDeserialize(Path.Combine(Environment.GetEnvironmentVariable("TOWER_PARAMDEFS")??"work/SoulsRandomizers/diste/Defs","SpEffect.xml"));
        effects.ApplyParamdef(def);
        // 第一个标记：最早的组合已有名称；第二个标记：新增词条后的全部组合都已有名称
        var missing=new[]{(BarMarker,"Tower boss affix bar names marker"),(BarMarkerV2,"Tower boss affix bar names marker v2"),(BarMarkerV3,"Tower boss affix bar names marker v3"),(BarMarkerV4,"Tower elite affix bar names marker v4"),(BarMarkerV5,"Tower adaptive affix bar names marker v5"),(BarMarkerV6,"Tower cost-v6 affix bar names marker v6")}.Where(m=>!effects.Rows.Any(r=>r.ID==m.Item1)).ToList();
        if(allLocales&&!effects.Rows.Any(r=>r.ID==BarMarkerV7))missing.Add((BarMarkerV7,"Tower destined death affix bar names marker v7"));
        if(missing.Count==0)return false;
        foreach(var (id,name) in missing) {
            var marker=new PARAM.Row(effects.Rows.Single(r=>r.ID==(cloneMarker?BarMarkerV6:BossAffixAssets.First+95))){ID=id,Name=name};
            if(!cloneMarker){marker["effectEndurance"].Value=0f;marker["vfxId"].Value=-1;}
            effects.Rows.Add(marker);
        }
        effects.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));
        var others=reg.Files.Where(f=>f!=file).ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());file.Bytes=effects.Write();
        Directory.CreateDirectory(output);var path=Path.Combine(output,"regulation.bin");SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(path,reg);
        var check=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(path);
        foreach(var f in check.Files.Where(f=>f.Name!=file.Name))if(!f.Bytes.SequenceEqual(others[f.Name]))throw new Exception($"Unrelated param changed: {f.Name}");
        var actual=PARAM.Read(check.Files.Single(f=>f.Name==file.Name).Bytes);actual.ApplyParamdef(def);
        if(actual.Rows.Count!=effects.Rows.Count||missing.Any(m=>!actual.Rows.Any(r=>r.ID==m.Item1)))throw new Exception("Bar name marker not written");
        var rows=actual.Rows.ToDictionary(r=>r.ID);
        foreach(var row in effects.Rows)
            if(row.Cells.Zip(rows[row.ID].Cells).Any(pair=>!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(pair.First.Value,pair.Second.Value)))
                throw new Exception($"Unexpected effect change: {row.ID}");
        return true;
    }
    // 与 native/src/enemies.rs 的 POOL_NAMES 相同：按 enemy-pools.txt 行序去重
    public static List<string> PoolNames(string input) {var names=new List<string>();foreach(var p in File.ReadAllLines(Path.Combine(input,"enemy-pools.txt")).Select(l=>l.Split('|')))if(!names.Contains(p[4]))names.Add(p[4]);return names;}

    // 只有三语血条全部回读通过，才允许 DLL 使用命定之死的组合编号。
    public static void PatchBarNames(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging output required");
        var combos=File.ReadLines(Path.Combine(input,"boss-affix-combos.txt")).Select(l=>l.Split('|')).ToArray();
        const string death="命定之死的";
        if(!combos.Any(p=>p[1]==death))throw new Exception("Missing Destined Death combo");
        var pool=PoolNames(input);
        var bases=File.ReadLines(Path.Combine(input,"boss-pool.txt")).Select(l=>int.Parse(l.Split('|')[2])).Distinct()
            .Select(i=>BossNameFirst+i).Concat(Enumerable.Range(PoolNameFirst,pool.Count)).ToArray();
        foreach(var lang in new[]{"zhocn","zhotw","engus"}) {
            var relative=Path.Combine("msg",lang,"item_dlc02.msgbnd.dcx");
            var binder=BND4.Read(Path.Combine(input,relative));
            var file=binder.Files.First(f=>f.Name.Contains("NpcName"));
            var fmg=FMG.Read(file.Bytes);
            var entries=fmg.Entries.ToDictionary(e=>e.ID);
            var names=entries.ToDictionary(p=>p.Key,p=>p.Value.Text);
            var terms=new Dictionary<string,string>{{death,lang=="engus"?"Destined":death}};
            foreach(var p in combos.Where(p=>!p[1].Contains('·')&&p[1]!=death)) {
                string sample=names[PoolBarName(int.Parse(p[0]),0)],suffix=" "+names[PoolNameFirst];
                if(!sample.EndsWith(suffix,StringComparison.Ordinal))throw new Exception($"Invalid prefix: {lang}/{p[0]}");
                terms.Add(p[1],sample[..^suffix.Length]);
            }
            var prefixes=combos.ToDictionary(p=>p[1],p=>string.Join(lang=="engus"?" · ":"·",p[1].Split('·').Select(t=>terms[t])));
            foreach(var id in bases)if(string.IsNullOrWhiteSpace(names.GetValueOrDefault(id)))throw new Exception($"Missing name: {lang}/{id}");
            var expected=new Dictionary<int,string>();
            foreach(var (id,text) in AffixBarNames(input,names,prefixes)) {
                if(id==BarTagTest)continue;
                expected.Add(id,text);
                if(!entries.TryGetValue(id,out var e))fmg.Entries.Add(new FMG.Entry(id,text));
                else if(e.Text!=text) {
                    if(!string.IsNullOrEmpty(e.Text)&&!prefixes.Values.Any(p=>text.StartsWith(p+" ",StringComparison.Ordinal)&&e.Text.StartsWith(p+" ",StringComparison.Ordinal)))throw new Exception($"Name collision: {lang}/{id}");
                    e.Text=text;
                }
            }
            if(expected.Count!=combos.Length*bases.Length)throw new Exception("Incomplete affix coverage");
            fmg.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));
            file.Bytes=fmg.Write();
            var path=Path.Combine(output,relative);Directory.CreateDirectory(Path.GetDirectoryName(path)!);binder.Write(path);
            var written=BND4.Read(path);
            var actual=FMG.Read(written.Files.Single(f=>f.ID==file.ID).Bytes).Entries.ToDictionary(e=>e.ID,e=>e.Text);
            foreach(var (id,text) in expected)if(actual.GetValueOrDefault(id)!=text)throw new Exception($"Missing title: {lang}/{id}");
            foreach(var (id,text) in names)if(!expected.ContainsKey(id)&&actual[id]!=text)throw new Exception($"Unrelated NPC changed: {lang}/{id}");
            foreach(var other in binder.Files.Where(f=>f.ID!=file.ID))
                if(!written.Files.Single(f=>f.ID==other.ID).Bytes.SequenceEqual(other.Bytes))throw new Exception($"Unrelated FMG changed: {other.ID}");
            Console.WriteLine($"{lang}: {expected.Count} verified, {actual.Count-names.Count} added");
        }
        AddMarker(input,output,true);
    }
}
