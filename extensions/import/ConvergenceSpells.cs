using SoulsFormats;
using Key = (string Table,int Id);

static class ConvergenceSpells
{
    const string M="Magic", B="Bullet", A="AtkParam_Pc", S="SpEffectParam", V="SpEffectVfxParam";
    static readonly Dictionary<string,string> Defs=new(){
        [M]="MagicParam",[B]="BulletParam",[A]="AtkParam",[S]="SpEffect",[V]="SpEffectVfx"
    };

    static IEnumerable<(string Field,Key Target)> Links(Key key,PARAM.Row row){
        foreach(var c in row.Cells){
            if(c.Value is not int id || id<=0)continue;
            string k=c.Def.InternalName;
            string table=key.Table switch{
                M when k.StartsWith("refId")=>Convert.ToInt32(row["refCategory"+k[5..]].Value) switch{0=>A,1=>B,2=>S,_=>null},
                M when k=="limitCancelSpEffectId"=>S,
                B when k=="atkId_Bullet"=>A,
                B when k is "HitBulletID" or "intervalCreateBulletId"=>B,
                B or A when k.StartsWith("spEffectId",StringComparison.OrdinalIgnoreCase)=>S,
                S when k.EndsWith("SpEffectId")=>S,
                S when k.StartsWith("vfxId")=>V,
                _=>null
            };
            if(table!=null)yield return (k,(table,id));
        }
    }

    public static void Repair(BND4 source,BND4 dest,string defs,string output,
        Dictionary<string,HashSet<int>> added,IEnumerable<string> clashes,IEnumerable<string> catalog){
        BinderFile FileOf(BND4 b,string n)=>b.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==n);
        var conflicts=clashes.Select(l=>l.Split('\t')).Select(v=>(v[0],int.Parse(v[1]))).ToHashSet();
        bool Private(Key k)=>added.TryGetValue(k.Table,out var ids)&&ids.Contains(k.Id);
        var src=new Dictionary<Key,PARAM.Row>();
        var occupied=new Dictionary<string,HashSet<int>>();
        foreach(var (name,xml) in Defs){
            var p=PARAM.Read(FileOf(source,name).Bytes);
            occupied[name]=PARAM.Read(FileOf(dest,name).Bytes).Rows.Select(r=>r.ID).ToHashSet();
            p.Rows.RemoveAll(r=>!Private((name,r.ID))&&!conflicts.Contains((name,r.ID)));
            p.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(defs,xml+".xml")));
            foreach(var r in p.Rows)src.Add((name,r.ID),r);
        }
        var report=new List<string>();
        var reachable=new HashSet<Key>();
        foreach(var line in catalog){
            var v=line.Split('|');
            if(v[0] is not ("sorcery" or "incantation"))continue;
            Key root=(M,int.Parse(v[1]));
            if(!Private(root)||!src.ContainsKey(root))throw new InvalidDataException(line);
            var visited=new HashSet<Key>();
            void Visit(Key k){
                if(!src.TryGetValue(k,out var r)||!visited.Add(k))return;
                foreach(var link in Links(k,r))Visit(link.Target);
            }
            Visit(root);
            // Common-event dependencies outside the param graph.
            if(root.Id==5050)foreach(int id in new[]{100875,1506004,1505002})Visit((S,id));
            if(root.Id==6370)foreach(int id in new[]{1637000,1637010})Visit((S,id));
            reachable.UnionWith(visited);
            report.Add($"{root.Id}\t{v[2]}\t"+string.Join(",",visited.Where(conflicts.Contains).Select(k=>$"{k.Table}:{k.Id}")));
        }
        var map=new Dictionary<Key,int>();
        foreach(var group in reachable.Where(conflicts.Contains).GroupBy(k=>k.Table)){
            int next=157000000;
            foreach(var k in group.OrderBy(k=>k.Id)){
                while(!occupied[k.Table].Add(next))next++;
                map.Add(k,next++);
            }
        }
        foreach(var group in reachable.GroupBy(k=>k.Table)){
            var changes=group.Where(k=>map.ContainsKey(k)||Links(k,src[k]).Any(l=>map.ContainsKey(l.Target))).ToArray();
            if(changes.Length==0)continue;
            var file=FileOf(dest,group.Key);
            var table=PARAM.Read(file.Bytes);
            table.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(defs,Defs[group.Key]+".xml")));
            var rows=table.Rows.ToDictionary(r=>r.ID);
            foreach(var k in changes){
                PARAM.Row row;
                if(map.TryGetValue(k,out int id)){
                    row=new PARAM.Row(src[k]){ID=id};
                    table.Rows.Add(row);
                    added[group.Key].Add(id);
                }else row=rows[k.Id];
                foreach(var (field,target) in Links(k,src[k]))
                    if(map.TryGetValue(target,out int replacement))row[field].Value=replacement;
            }
            if(table.Rows.Count>65535)throw new InvalidDataException(group.Key+" overflow");
            table.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));
            file.Bytes=table.Write();
        }
        File.WriteAllLines(Path.Combine(output,"convergence-spells.tsv"),report);
        File.WriteAllLines(Path.Combine(output,"convergence-spell-remaps.tsv"),map.Select(p=>$"{p.Key.Table}\t{p.Key.Id}\t{p.Value}"));
        Console.WriteLine($"Convergence spells: {report.Count} checked, {report.Count(l=>!l.EndsWith('\t'))} affected, {map.Count} rows relocated");
    }
}
