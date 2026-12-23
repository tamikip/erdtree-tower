using SoulsFormats;
using System.Reflection;

// Main ships its own cast motions (behavior graph + c0000 animation tables). An expansion replaces them with
// the original mod's player files, so main spells cast with those motions would do nothing.
// Option A: remap unavailable main spells' Magic.refType to verified vanilla cast motions present in the pack
// (compacting empty leading refId1 slots so the vanilla TAE fires their primary bullets/attacks/buffs),
// keeping all 66 spells playable in expansion packs without touching Havok behavior graphs.
static class Motions
{
    const string Player="chr/c0000.anibnd.dcx",Catalog="reward-catalog.txt",AffixCatalog="spell-affix-catalog.txt";
    static HashSet<int> Extra(){
        using var f=Assembly.GetExecutingAssembly().GetManifestResourceStream("Pools.motions.txt");
        using var r=new StreamReader(f!);
        return r.ReadToEnd().Split('\n',StringSplitOptions.RemoveEmptyEntries|StringSplitOptions.TrimEntries)
            .Where(l=>!l.StartsWith('#')).Select(int.Parse).ToHashSet();
    }
    static Dictionary<int,byte[]> Tables(string dir){
        var found=new Dictionary<int,byte[]>();
        foreach(var f in BND4.Read(Path.Combine(dir,Player)).Files){
            string name=f.Name.Split('\\','/')[^1];
            if(name.Length>5&&name[0]=='a'&&name.EndsWith(".tae")&&int.TryParse(name[1..^4],out int id))found[id]=f.Bytes;
        }
        return found;
    }

    static int PickFallbackRefType(int spellId,string name,int ez,List<(int cat,int id)> refs,Func<int,bool> usable){
        int[] candidates;
        bool hasMelee=refs.Any(r=>r.cat==0);
        bool hasBullet=refs.Any(r=>r.cat==1);
        bool onlyBuff=refs.Count>0&&refs.All(r=>r.cat==2);
        bool hasBuff=refs.Any(r=>r.cat==2);

        if(ez==0){
            // Sorceries: celestial/AoE -> Meteorite (15), beams/projectiles -> Comet (2) / Glintstone Pebble (1)
            candidates=spellId is 4702 or 4822
                ? new[]{15,2,1}
                : new[]{2,1,15};
        }else if(hasMelee){
            // Weapon-conjuring incantations: if both bullet+melee -> Lansseax's Glaive (45), melee-only -> Carian Greatsword (9) or (45)
            candidates=hasBullet ? new[]{45,9,25,17} : new[]{9,45,25,17};
        }else if(onlyBuff || (hasBuff && name.Contains("防护") || name.Contains("祷告") && !name.Contains("召唤"))){
            // Buff/aura incantations: Golden Vow (35) / Wrath of Gold (29) / Flame Cleanse Me (31)
            candidates=hasBullet ? new[]{29,31,35,17} : new[]{35,31,29};
        }else if(name.Contains("咆哮") || name.Contains("之声")){
            candidates=new[]{55,29,24,17};
        }else if(name.Contains("雷") || name.Contains("雨") || name.Contains("暴") || name.Contains("星河") || name.Contains("云闪")){
            candidates=name.Contains("枪") ? new[]{36,44,42,17} : new[]{42,24,29,17};
        }else if(name.Contains("箭") || name.Contains("弧") || name.Contains("光环") || name.Contains("枪")){
            candidates=new[]{36,27,17,42};
        }else if(refs.Count>=4 || name.Contains("陨") || name.Contains("毁灭") || name.Contains("终曲") || name.Contains("殿堂") || name.Contains("花园") || name.Contains("绽放") || name.Contains("漩涡") || name.Contains("登神") || name.Contains("摇篮") || name.Contains("灾厄") || name.Contains("裂隙") || name.Contains("蜕变")){
            candidates=new[]{24,29,42,17};
        }else{
            candidates=new[]{17,25,29,42};
        }

        foreach(int rt in candidates)if(usable(400+rt))return rt;
        // Ultimate fallback: any standard cast table present in the pack
        foreach(int rt in new[]{17,2,1,24,29,36,42})if(usable(400+rt))return rt;
        return -1;
    }

    static bool FillFallbackSlots(PARAM.Row row,int rt){
        int r1=Convert.ToInt32(row["refId1"].Value);
        if(r1<=0)return false;
        int c1=Convert.ToInt32(row["refCategory1"].Value);
        int r2=Convert.ToInt32(row["refId2"].Value);
        int c2=Convert.ToInt32(row["refCategory2"].Value);
        int r3=Convert.ToInt32(row["refId3"].Value);
        int c3=Convert.ToInt32(row["refCategory3"].Value);
        int s2r=r2>0?r2:r1, s2c=r2>0?c2:c1;
        bool changed=false;
        void Fill(int slot,int cat,int id){
            if(id<=0 || Convert.ToInt32(row[$"refId{slot}"].Value)>0)return;
            var cCell=row[$"refCategory{slot}"];
            cCell.Value=Convert.ChangeType(cat,cCell.Value.GetType());
            var idCell=row[$"refId{slot}"];
            idCell.Value=Convert.ChangeType(id,idCell.Value.GetType());
            changed=true;
        }
        switch(rt){
            case 9:
                Fill(2,c1,r1); Fill(3,c1,r1); Fill(4,c1,r1); Fill(5,c1,r1); Fill(6,s2c,s2r);
                break;
            case 15:
                Fill(4,s2c,s2r);
                break;
            case 17:
            case 36:
                Fill(2,c1,r1);
                break;
            case 24:
                Fill(4,c1,r1); Fill(5,c2,r2); Fill(6,c3,r3);
                break;
            case 42:
                Fill(3,c1,r1); Fill(4,c2,r2);
                break;
            case 45:
                Fill(3,c2,r2);
                break;
        }
        return changed;
    }

    static bool ApplyFallbackMotion(PARAM.Row row,int fallbackRt){
        bool changed=false;
        int curRt=Convert.ToInt32(row["refType"].Value);
        if(curRt!=fallbackRt){
            var activeRefs=new List<(int cat,int id)>();
            for(int i=1;i<=10;i++){
                int rid=Convert.ToInt32(row[$"refId{i}"].Value);
                int rcat=Convert.ToInt32(row[$"refCategory{i}"].Value);
                if(rid>0)activeRefs.Add((rcat,rid));
            }
            // Align active refId slots when refId1 is empty or when mapping to Lansseax's Glaive (r1=bullet, r2/r3=melee)
            bool needRepack=Convert.ToInt32(row["refId1"].Value)<=0;
            if(fallbackRt==45 && activeRefs.Any(r=>r.cat==1) && activeRefs.Any(r=>r.cat==0)){
                activeRefs=activeRefs.Where(r=>r.cat==1).Take(1)
                    .Concat(activeRefs.Where(r=>r.cat==0))
                    .Concat(activeRefs.Where(r=>r.cat==1).Skip(1))
                    .Concat(activeRefs.Where(r=>r.cat!=0 && r.cat!=1))
                    .ToList();
                needRepack=true;
            }else if(fallbackRt==29 && activeRefs.Any(r=>r.cat==2) && activeRefs.Any(r=>r.cat==1)){
                // Wrath of Gold (29): r1=bullet, r2=bullet, r3=SpEffect
                int b1Idx=activeRefs.FindIndex(r=>r.cat==1);
                int spIdx=activeRefs.FindIndex(r=>r.cat==2);
                var b1=activeRefs[b1Idx];
                var sp=activeRefs[spIdx];
                var ordered=new List<(int,int)>{b1,b1,sp};
                for(int i=0;i<activeRefs.Count;i++)if(i!=b1Idx && i!=spIdx)ordered.Add(activeRefs[i]);
                activeRefs=ordered;
                needRepack=true;
            }
            if(needRepack && activeRefs.Count>0){
                for(int i=1;i<=10;i++){
                    if(i<=activeRefs.Count){
                        var cCell=row[$"refCategory{i}"];
                        cCell.Value=Convert.ChangeType(activeRefs[i-1].cat,cCell.Value.GetType());
                        var idCell=row[$"refId{i}"];
                        idCell.Value=Convert.ChangeType(activeRefs[i-1].id,idCell.Value.GetType());
                    }else{
                        var cCell=row[$"refCategory{i}"];
                        cCell.Value=Convert.ChangeType(0,cCell.Value.GetType());
                        var idCell=row[$"refId{i}"];
                        idCell.Value=Convert.ChangeType(-1,idCell.Value.GetType());
                    }
                }
            }
            var rtCell=row["refType"];
            rtCell.Value=Convert.ChangeType(fallbackRt,rtCell.Value.GetType());
            changed=true;
        }
        if(FillFallbackSlots(row,fallbackRt))changed=true;
        return changed;
    }

    public static void Build(string input,string main,string defs,string output){
        if(Path.GetFullPath(input).Equals(Path.GetFullPath(output),StringComparison.OrdinalIgnoreCase))throw new InvalidDataException("Use a separate stage");
        var extra=Extra();
        var own=Tables(main);
        int present=extra.Count(own.ContainsKey);
        if(present!=0&&present!=extra.Count)throw new InvalidDataException("Outdated motions.txt");
        var staged=Tables(input);
        bool Usable(int table)=>staged.TryGetValue(table,out var bytes)&&(!extra.Contains(table)||bytes.AsSpan().SequenceEqual(own[table]));

        var targetTables=new Tables(input,defs);
        var targetMagic=targetTables.Get("Magic");
        var mainMagic=new Tables(main,defs).Get("Magic");

        var remapped=new List<string>();
        var remappedBase=new Dictionary<int,int>();
        var dropped=new Dictionary<string,int>();
        foreach(var line in File.ReadAllLines(Path.Combine(main,Catalog))){
            var v=line.Split('|');
            if(v[0] is not ("sorcery" or "incantation"))continue;
            int id=int.Parse(v[1]);
            int origRt=Convert.ToInt32(mainMagic[id]["refType"].Value);
            int origTable=400+origRt;
            if(Usable(origTable))continue;

            if(!targetMagic.Rows.TryGetValue(id,out var row)){
                dropped.Add(line,origTable);
                continue;
            }
            int curRt=Convert.ToInt32(row["refType"].Value);
            // Already remapped to a usable vanilla motion in an earlier single-pack build
            if(Usable(400+curRt)){
                if(FillFallbackSlots(row,curRt))targetMagic.Touch();
                remappedBase[id]=curRt;
                remapped.Add($"{id}\t{v[2]}\ta{origTable}\t->\ta{400+curRt}\t(preserved)");
                continue;
            }

            int ez=Convert.ToInt32(row["ezStateBehaviorType"].Value);
            var activeRefs=new List<(int cat,int id)>();
            for(int i=1;i<=10;i++){
                int rid=Convert.ToInt32(row[$"refId{i}"].Value);
                int rcat=Convert.ToInt32(row[$"refCategory{i}"].Value);
                if(rid>0)activeRefs.Add((rcat,rid));
            }
            int fallbackRt=PickFallbackRefType(id,v[2],ez,activeRefs,Usable);
            if(fallbackRt<0){
                dropped.Add(line,origTable);
                continue;
            }

            if(ApplyFallbackMotion(row,fallbackRt))targetMagic.Touch();
            remappedBase[id]=fallbackRt;
            remapped.Add($"{id}\t{v[2]}\ta{origTable}\t->\ta{400+fallbackRt}");
        }

        // Propagate every remapped base spell's fallback cast motion (and slot alignment) to all affixed variants
        int affixRemapped=0;
        string affixPath=Path.Combine(main,AffixCatalog);
        if(remappedBase.Count>0 && File.Exists(affixPath)){
            foreach(var line in File.ReadAllLines(affixPath)){
                if(string.IsNullOrWhiteSpace(line))continue;
                var v=line.Split('|');
                if(v.Length<3)continue;
                if(!int.TryParse(v[1],out int affixId) || !int.TryParse(v[2],out int baseId))continue;
                if(!remappedBase.TryGetValue(baseId,out int targetRt))continue;
                if(!targetMagic.Rows.TryGetValue(affixId,out var affixRow))continue;
                if(ApplyFallbackMotion(affixRow,targetRt)){
                    targetMagic.Touch();
                    affixRemapped++;
                }
            }
        }

        var rows=File.ReadAllLines(Path.Combine(input,Catalog));
        var kept=rows.Where(l=>!dropped.ContainsKey(l)).ToArray();
        Directory.CreateDirectory(output);
        if(targetMagic.Dirty)targetTables.Save(Path.Combine(output,"regulation.bin"));
        File.WriteAllText(Path.Combine(output,Catalog),string.Join('\n',kept)+"\n");
        File.WriteAllText(Path.Combine(output,"dropped-spells.tsv"),string.Concat(dropped.Select(d=>$"{d.Key.Split('|')[1]}\t{d.Key.Split('|')[2]}\ta{d.Value}\n")));
        File.WriteAllText(Path.Combine(output,"remapped-spells.tsv"),string.Join('\n',remapped)+(remapped.Count>0?"\n":""));
        Console.WriteLine($"Cast motions: {remapped.Count} main spells (+{affixRemapped} affixed variants) remapped to vanilla motions, {dropped.Count} unavailable, {rows.Length-kept.Length} removed, {kept.Length} rewards kept.");
    }
}
