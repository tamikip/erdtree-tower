using SoulsFormats;
using System.Collections;
using System.Text;

/// 把其他 MOD 的 regulation.bin 合并进爬塔的 regulation（三方合并，以原版为基准）：
/// - 其他 MOD 改了、爬塔没改的字段：用其他 MOD 的值；
/// - 两边都改了且改得不一样：冲突，保留爬塔的值并写进报告；
/// - 其他 MOD 新增的行：编号爬塔没用过就加进去，爬塔已经用了（且内容不同）算冲突，保留爬塔的；
/// - 其他 MOD 删掉的原版行不删（爬塔可能要用），只记数量。
/// 不认识的参数表（没有匹配的 paramdef、行大小对不上）整张跳过并写进报告。
static class RegulationMerge {
    public sealed class Report {
        public string BaseVersion="",TowerVersion="",ModVersion="";
        public int Fields,AddedRows,Conflicts,RemovedByMod,ParamsMerged;
        public readonly List<string> Skipped=new();
        public readonly Dictionary<string,(int fields,int added,int conflicts)> PerParam=new();
        public readonly List<string> ConflictLines=new();
    }

    static readonly IEqualityComparer Same=StructuralComparisons.StructuralEqualityComparer;
    static bool Eq(object a,object b)=>Same.Equals(a,b);

    static string Name(BinderFile f)=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'));

    /// 行编号可能重复（少数参数表），按（编号，第几次出现）配对
    static Dictionary<(int,int),PARAM.Row> Keyed(PARAM p) {
        var seen=new Dictionary<int,int>();var map=new Dictionary<(int,int),PARAM.Row>();
        foreach(var row in p.Rows){seen[row.ID]=seen.TryGetValue(row.ID,out var n)?n+1:0;map[(row.ID,seen[row.ID])]=row;}
        return map;
    }

    /// 有对应的 paramdef 就按字段合并（报告里有字段名）；没有就按行大小生成「每 4 字节一格」的通用结构：
    /// 同一个 4 字节里两边都改了算冲突（保守，只会多报冲突不会拼出半个数值），发给玩家的工具不带 paramdef 也能用
    static readonly Dictionary<(string,long),PARAMDEF> Generic=new();
    internal static PARAMDEF WordDef(PARAM p) {
        lock(Generic) {
            if(Generic.TryGetValue((p.ParamType,p.DetectedSize),out var cached))return cached;
            var def=new PARAMDEF{ParamType=p.ParamType,DataVersion=p.ParamdefDataVersion,BigEndian=p.BigEndian,Unicode=true,FormatVersion=203,Fields=new()};
            for(int offset=0;offset<p.DetectedSize;) {
                bool word=p.DetectedSize-offset>=4;
                def.Fields.Add(new PARAMDEF.Field(def,word?PARAMDEF.DefType.u32:PARAMDEF.DefType.u8,$"偏移0x{offset:X}"));
                offset+=word?4:1;
            }
            return Generic[(p.ParamType,p.DetectedSize)]=def;
        }
    }
    static PARAM? Parse(byte[] bytes,Dictionary<string,PARAMDEF> defs) {
        var p=PARAM.Read(bytes);
        if(defs.TryGetValue(p.ParamType,out var def)&&(p.DetectedSize==-1||p.DetectedSize==def.GetRowSize())){p.ApplyParamdef(def);return p;}
        if(p.DetectedSize<=0)return null;
        p.ApplyParamdef(WordDef(p));return p;
    }

    public static Dictionary<string,PARAMDEF> LoadDefs(string? dir) {
        var defs=new Dictionary<string,PARAMDEF>();
        if(dir==null||!Directory.Exists(dir))return defs;
        foreach(var path in Directory.GetFiles(dir,"*.xml")) {
            try{var def=PARAMDEF.XmlDeserialize(path);defs.TryAdd(def.ParamType,def);}catch{}
        }
        return defs;
    }

    /// 合并单张参数表，返回是否有改动
    static bool MergeParam(string name,PARAM b,PARAM o,PARAM t,Report report) {
        var (bk,ok,tk)=(Keyed(b),Keyed(o),Keyed(t));
        int fields=0,added=0,conflicts=0;
        void Conflict(string text){conflicts++;if(report.ConflictLines.Count<2000)report.ConflictLines.Add($"{name} {text}");}
        var newRows=new List<PARAM.Row>();
        foreach(var (key,tr) in tk) {
            if(bk.TryGetValue(key,out var br)) {
                if(!ok.TryGetValue(key,out var or)){Conflict($"行 {key.Item1}：爬塔没有这一行，未合并");continue;}
                for(int i=0;i<tr.Cells.Count;i++) {
                    object tv=tr.Cells[i].Value,bv=br.Cells[i].Value,ov=or.Cells[i].Value;
                    if(Eq(tv,bv)||Eq(tv,ov))continue;
                    if(Eq(ov,bv)){or.Cells[i].Value=tv;fields++;}
                    else Conflict($"行 {key.Item1} 字段 {tr.Cells[i].Def.InternalName}：原版 {Show(bv)}，爬塔 {Show(ov)}，MOD {Show(tv)}，保留爬塔");
                }
                if(tr.Name!=br.Name&&or.Name==br.Name)or.Name=tr.Name;
            } else if(ok.TryGetValue(key,out var or)) {
                if(Enumerable.Range(0,tr.Cells.Count).Any(i=>!Eq(tr.Cells[i].Value,or.Cells[i].Value)))
                    Conflict($"行 {key.Item1}：MOD 新增的行编号爬塔已经在用，保留爬塔");
            } else {
                var row=new PARAM.Row(tr.ID,tr.Name,o.AppliedParamdef);
                for(int i=0;i<tr.Cells.Count;i++)row.Cells[i].Value=tr.Cells[i].Value;
                newRows.Add(row);added++;
            }
        }
        report.RemovedByMod+=bk.Keys.Count(k=>!tk.ContainsKey(k));
        if(newRows.Count>0)o.Rows=o.Rows.Concat(newRows).OrderBy(r=>r.ID).ToList();
        report.Fields+=fields;report.AddedRows+=added;report.Conflicts+=conflicts;
        if(fields+added+conflicts>0)report.PerParam[name]=(fields,added,conflicts);
        return fields+added>0;
    }

    static string Show(object v)=>v switch {byte[] a=>$"[{a.Length} 字节]",float f=>f.ToString("0.###",System.Globalization.CultureInfo.InvariantCulture),_=>v?.ToString()??"null"};

    /// 合并后的 BND；`report` 返回统计。三份都是解密后的 regulation。
    public static BND4 Merge(BND4 vanilla,BND4 tower,BND4 mod,Dictionary<string,PARAMDEF> defs,Report report) {
        report.BaseVersion=vanilla.Version;report.TowerVersion=tower.Version;report.ModVersion=mod.Version;
        var baseFiles=vanilla.Files.GroupBy(Name).ToDictionary(g=>g.Key,g=>g.First());
        var towerFiles=tower.Files.GroupBy(Name).ToDictionary(g=>g.Key,g=>g.First());
        foreach(var mf in mod.Files) {
            var name=Name(mf);
            if(!baseFiles.TryGetValue(name,out var bf)||!towerFiles.TryGetValue(name,out var tf)){report.Skipped.Add($"{name}：原版或爬塔里没有这张表");continue;}
            if(mf.Bytes.ToArray().AsSpan().SequenceEqual(bf.Bytes.ToArray().AsSpan()))continue;
            PARAM? b,o,t;
            try{b=Parse(bf.Bytes.ToArray(),defs);o=Parse(tf.Bytes.ToArray(),defs);t=Parse(mf.Bytes.ToArray(),defs);}
            catch(Exception e){report.Skipped.Add($"{name}：读取失败（{e.Message}）");continue;}
            if(b==null||o==null||t==null||b.AppliedParamdef!=o.AppliedParamdef||t.AppliedParamdef!=o.AppliedParamdef){report.Skipped.Add($"{name}：结构对不上（游戏版本不同或没有对应的 paramdef）");continue;}
            if(MergeParam(name,b,o,t,report)){tf.Bytes=o.Write();report.ParamsMerged++;}
        }
        return tower;
    }

    static string Hash(string path)=>Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(File.ReadAllBytes(path)));

    /// 命令行入口：原版、爬塔、其他 MOD 三份 regulation.bin，输出目录里写合并后的 regulation.bin 与报告
    public static void Run(string vanillaPath,string towerPath,string modPath,string? defsDir,string output) {
        foreach(var p in new[]{vanillaPath,towerPath,modPath})if(!File.Exists(p))throw new Exception($"找不到 {p}");
        if(Hash(modPath)==Hash(towerPath))throw new Exception("选的是爬塔自己的 regulation.bin");
        var defs=LoadDefs(defsDir);
        var decrypt=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation;
        var report=new Report();
        var tower=decrypt(towerPath);
        var untouched=tower.Files.ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());
        var merged=Merge(decrypt(vanillaPath),tower,decrypt(modPath),defs,report);
        Directory.CreateDirectory(output);
        var outPath=Path.Combine(output,"regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(outPath,merged);
        // 回读：没合并的表逐字节不变，合并过的表能按 paramdef 读回
        var check=decrypt(outPath);
        foreach(var f in check.Files) {
            if(!report.PerParam.ContainsKey(Name(f))&&!f.Bytes.ToArray().AsSpan().SequenceEqual(untouched[f.Name]))throw new Exception($"未合并的参数表被改动：{f.Name}");
            if(report.PerParam.ContainsKey(Name(f))&&Parse(f.Bytes.ToArray(),defs)==null)throw new Exception($"合并后的参数表读不回来：{f.Name}");
        }
        var text=new StringBuilder();
        text.AppendLine("爬塔 regulation 合并报告");
        text.AppendLine($"版本：原版 {report.BaseVersion}，爬塔 {report.TowerVersion}，MOD {report.ModVersion}");
        if(report.ModVersion!=report.BaseVersion)text.AppendLine("注意：MOD 的 regulation 版本和本机原版不同，MOD 制作时的旧版数值可能会被当成 MOD 的改动合进来。");
        text.AppendLine($"合并字段 {report.Fields} 个，新增行 {report.AddedRows} 行，冲突 {report.Conflicts} 处（保留爬塔），MOD 删掉的原版行 {report.RemovedByMod} 行（未删除）");
        foreach(var (name,(f,a,c)) in report.PerParam.OrderBy(p=>p.Key))text.AppendLine($"  {name}：字段 {f}，新增 {a}，冲突 {c}");
        if(report.Skipped.Count>0){text.AppendLine("跳过的参数表：");foreach(var s in report.Skipped)text.AppendLine("  "+s);}
        if(report.ConflictLines.Count>0){text.AppendLine("冲突明细：");foreach(var s in report.ConflictLines)text.AppendLine("  "+s);}
        File.WriteAllText(Path.Combine(output,"merge-report.txt"),text.ToString(),new UTF8Encoding(false));
        File.WriteAllText(Path.Combine(output,"regulation-merge.json"),System.Text.Json.JsonSerializer.Serialize(new{
            towerRegulationSha256=Hash(towerPath),modRegulationSha256=Hash(modPath),vanillaRegulationSha256=Hash(vanillaPath),
            regulationSha256=Hash(outPath),modFile=Path.GetFullPath(modPath),fields=report.Fields,addedRows=report.AddedRows,conflicts=report.Conflicts,skipped=report.Skipped.Count,
        },new System.Text.Json.JsonSerializerOptions{WriteIndented=true,Encoder=System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping}),new UTF8Encoding(false));
        Console.WriteLine($"Merged {report.Fields} fields and {report.AddedRows} rows from the mod into {report.ParamsMerged} params; {report.Conflicts} conflicts kept tower values; {report.Skipped.Count} params skipped");
    }

    static object? Bump(object v,int step)=>v switch {
        int x=>x+step,uint x=>x+(uint)step,float x=>x+step*1.25f,short x=>(short)(x+step),ushort x=>(ushort)(x+step),
        byte x=>(byte)(x+step),sbyte x=>(sbyte)(x+step),_=>null};

    /// 自测：用一份旧的 regulation 当「原版」，在它上面伪造一个 MOD（改爬塔没动的字段、改爬塔也改了的字段、新增行、占用爬塔编号的新增行），
    /// 分别用 paramdef 和通用 4 字节结构各跑一遍，检查合并结果
    public static void SelfTest(string basePath,string towerPath,string? defsDir) {
        var named=LoadDefs(defsDir);
        if(named.Count>0)SelfTestOnce(basePath,towerPath,named,"paramdef");
        SelfTestOnce(basePath,towerPath,new(),"generic");
    }

    static void SelfTestOnce(string basePath,string towerPath,Dictionary<string,PARAMDEF> defs,string label) {
        var decrypt=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation;
        var vanilla=decrypt(basePath);var tower=decrypt(towerPath);var mod=decrypt(basePath);
        PARAM Open(BND4 bnd,string name)=>Parse(bnd.Files.First(f=>Name(f)==name).Bytes.ToArray(),defs)!;
        void Save(BND4 bnd,string name,PARAM p)=>bnd.Files.First(f=>Name(f)==name).Bytes=p.Write();
        const string W="EquipParamWeapon";
        var (bw,tw,mw)=(Open(vanilla,W),Open(tower,W),Open(mod,W));
        var bRows=bw.Rows.ToDictionary(r=>r.ID);var tRows=tw.Rows.GroupBy(r=>r.ID).ToDictionary(g=>g.Key,g=>g.First());
        // 1. 爬塔没动的原版字段：MOD 改了要合进来
        var free=mw.Rows.First(r=>r.ID>=1000000&&r.ID<100000000&&tRows.ContainsKey(r.ID));
        int fi=Enumerable.Range(0,free.Cells.Count).First(i=>free.Cells[i].Def.BitSize==-1&&Bump(free.Cells[i].Value,1)!=null&&Eq(tRows[free.ID].Cells[i].Value,bRows[free.ID].Cells[i].Value));
        free.Cells[fi].Value=Bump(free.Cells[fi].Value,3)!;
        // 2. MOD 新增、编号没人用的行：加进去；3. MOD 新增、编号爬塔已用的行：冲突，保留爬塔
        int fresh=Enumerable.Range(1,1000).Select(i=>i*10000+50_000_000).First(id=>!tRows.ContainsKey(id)&&!bRows.ContainsKey(id));
        mw.Rows.Add(new PARAM.Row(free){ID=fresh,Name="merge test"});
        int taken=tw.Rows.Select(r=>r.ID).First(id=>!bRows.ContainsKey(id));
        var collide=new PARAM.Row(free){ID=taken};collide.Cells[fi].Value=Bump(tRows[taken].Cells[fi].Value,5)??collide.Cells[fi].Value;mw.Rows.Add(collide);
        mw.Rows=mw.Rows.OrderBy(r=>r.ID).ToList();Save(mod,W,mw);
        // 4. 爬塔改过的原版字段：MOD 改成第三个值，算冲突、保留爬塔
        (string param,int row,int cell,object tower)? clash=null;
        foreach(var tf in tower.Files.Where(f=>Name(f)!=W)) {
            var bf=vanilla.Files.FirstOrDefault(f=>f.Name==tf.Name);
            if(bf==null||tf.Bytes.ToArray().AsSpan().SequenceEqual(bf.Bytes.ToArray().AsSpan()))continue;
            PARAM? bp=Parse(bf.Bytes.ToArray(),defs),tp=Parse(tf.Bytes.ToArray(),defs);
            if(bp==null||tp==null||bp.AppliedParamdef!=tp.AppliedParamdef||bp.Rows.GroupBy(r=>r.ID).Any(g=>g.Count()>1))continue;
            var bmap=bp.Rows.ToDictionary(r=>r.ID);
            foreach(var tr in tp.Rows.Where(r=>bmap.ContainsKey(r.ID))) {
                int i=Enumerable.Range(0,tr.Cells.Count).FirstOrDefault(i=>tr.Cells[i].Def.BitSize==-1&&Bump(tr.Cells[i].Value,1)!=null&&!Eq(tr.Cells[i].Value,bmap[tr.ID].Cells[i].Value),-1);
                if(i>=0){clash=(Name(tf),tr.ID,i,tr.Cells[i].Value);break;}
            }
            if(clash!=null)break;
        }
        if(clash is not {} c)throw new Exception("no tower-changed vanilla field found for the conflict case");
        {
            var mp=Open(mod,c.param);var cell=mp.Rows.First(r=>r.ID==c.row).Cells[c.cell];
            var third=Enumerable.Range(7,20).Select(k=>Bump(c.tower,k)!).First(v=>!Eq(v,cell.Value));
            cell.Value=third;Save(mod,c.param,mp);
        }
        var report=new Report();
        var merged=Merge(vanilla,tower,mod,defs,report);
        var result=Open(merged,W);var rr=result.Rows.GroupBy(r=>r.ID).ToDictionary(g=>g.Key,g=>g.First());
        if(!Eq(rr[free.ID].Cells[fi].Value,free.Cells[fi].Value))throw new Exception($"{label}: free field not merged");
        if(!rr.ContainsKey(fresh)||Enumerable.Range(0,free.Cells.Count).Any(i=>!Eq(rr[fresh].Cells[i].Value,free.Cells[i].Value)))throw new Exception($"{label}: new row not added");
        if(Enumerable.Range(0,rr[taken].Cells.Count).Any(i=>!Eq(rr[taken].Cells[i].Value,tRows[taken].Cells[i].Value)))throw new Exception($"{label}: collision overwrote tower row");
        if(result.Rows.Count!=tw.Rows.Count+1)throw new Exception($"{label}: row count {result.Rows.Count} != {tw.Rows.Count}+1");
        if(!Eq(Open(merged,c.param).Rows.First(r=>r.ID==c.row).Cells[c.cell].Value,c.tower))throw new Exception($"{label}: field conflict did not keep tower value: {c.param} {c.row}");
        if(report.Fields!=1||report.AddedRows!=1||report.Conflicts!=2||report.Skipped.Count!=0)throw new Exception($"{label}: unexpected report fields={report.Fields} added={report.AddedRows} conflicts={report.Conflicts} skipped={string.Join(';',report.Skipped)}");
        // 其他表：MOD 没改，合并后和爬塔逐字节一致
        var towerAgain=decrypt(towerPath);
        foreach(var f in merged.Files.Where(f=>Name(f)!=W&&Name(f)!=c.param))if(!f.Bytes.ToArray().AsSpan().SequenceEqual(towerAgain.Files.First(x=>x.Name==f.Name).Bytes.ToArray().AsSpan()))throw new Exception($"{label}: unrelated param changed: {f.Name}");
        Console.WriteLine($"Regulation merge self-test ({label}) passed: field={W}:{free.ID}[{free.Cells[fi].Def.InternalName}] conflict={c.param}:{c.row}[{c}] report={report.Fields}/{report.AddedRows}/{report.Conflicts}");
    }
}
