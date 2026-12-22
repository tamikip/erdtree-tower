using SoulsFormats;
using System.Reflection;

sealed record Encounter(string Pack,int Act,string Role,int Model,int Source,int Think,int Hp,bool Dlc,string Cn,string Tw,string En)
{
    public bool Boss=>Role=="boss";
    public string Name(string lang)=>lang switch{"engus"=>En,"zhotw"=>Tw,_=>Cn};
    public int Index,Slot;
    // ActRosterAssets reserves 950000344/345 for the existing Godskin Duo.
    public int Npc=>Boss?950000002+Index*2:900000000+Source;
    public int Copies=>Boss?1:Role=="weak"?4:3;
    public int Runes=>Role switch{"weak"=>new[]{0,650,1100,1800}[Act],"elite"=>new[]{0,1800,3200,5500}[Act],_=>new[]{0,9000,18000,30000}[Act]};
    public int Tier=>Role switch{"weak"=>0,"elite"=>1,_=>2};
    public string Label=>$"c{Model:D4}";
    public static Encounter Parse(string line){
        var v=line.Split('|');
        if(v.Length!=11)throw new InvalidDataException("Invalid encounter definition");
        return new(v[0],int.Parse(v[1]),v[2],int.Parse(v[3]),int.Parse(v[4]),int.Parse(v[5]),int.Parse(v[6]),v[7]=="1",v[8],v[9],v[10]);
    }
}

sealed partial class Pools
{
    List<Encounter> additions;
    List<Encounter> Additions=>additions??=ReadEncounters();
    List<Encounter> ReadEncounters(){
        using var f=Assembly.GetExecutingAssembly().GetManifestResourceStream("Pools.encounters.tsv");
        using var r=new StreamReader(f!);
        var list=r.ReadToEnd().Split('\n',StringSplitOptions.RemoveEmptyEntries|StringSplitOptions.TrimEntries)
            .Where(l=>!l.StartsWith('#')).Select(Encounter.Parse).Where(x=>pack.Split('-').Contains(x.Pack)).ToList();
        int index=Read(baseline,"boss-pool.txt").Length;
        int slot=Read(baseline,"party-pool-slots.tsv").Length;
        Require(index==172&&slot==540,"Unexpected tower enemy tables");
        var reserved=Read(baseline,"enemy-pools.txt").Select(l=>int.Parse(l.Split('|')[2]))
            .Concat(Read(baseline,"boss-pool.txt").Select(l=>int.Parse(l.Split('|')[3]))).ToHashSet();
        foreach(var x in list){
            Require(reserved.Add(x.Model)&&x.Model!=8132&&x.Source/10000==x.Model&&x.Think/100000==x.Source/100000
                &&x.Act is >=1 and <=3&&x.Role is "weak" or "elite" or "boss"&&x.Hp>0,"Unsafe actor "+x.Cn);
            if(x.Boss)x.Index=index++;
            x.Slot=slot;
            slot+=x.Copies;
        }
        Require(slot<=PartyEnemyEvents.ExtendedSlots&&index<=200,"Pool capacity exceeded");
        return list;
    }
    void BuildEnemies(){
        var ordinary=Read(baseline,"enemy-pools.txt").ToList();
        var bosses=Read(baseline,"boss-pool.txt").ToList();
        var names=Read(baseline,"enemy-pool-names.tsv").ToList();
        var slots=Read(baseline,"party-pool-slots.tsv").ToList();
        var npc=target.Get("NpcParam");
        var ai=target.Get("NpcThinkParam");
        var tiers=TowerScalingAssets.Tiers(baseline);
        if(hasConv)ImportConvergence(npc,ai);
        int group=bosses.Max(l=>int.Parse(l.Split('|')[1]))+1;
        foreach(var x in Additions){
            Require(ai.Rows.ContainsKey(x.Think)&&Number(ai[x.Think],"battleGoalID")>1,"No battle goal "+x.Cn);
            var original=npc[x.Source];
            Require(Number(original,"hp")>0&&Number(original,"teamType") is 6 or 7 or 33 or 48 or 66,"Non-hostile or invalid "+x.Cn);
            if(x.Boss){
                bosses.Add($"{x.Act}|{group++}|{x.Index}|{x.Model}|{x.Source}|{x.Think}|{x.Runes}|{x.Cn}|{x.Label}_{(x.Dlc?"dlc":"tower")}|1|pool");
            }else{
                ordinary.Add($"{x.Act}|{x.Role}|{x.Model}|{x.Runes}|{x.Cn}|{(x.Dlc?"dlc":"party")}|ext|{x.Source}|{x.Think}");
                names.Add($"{x.Cn}|{x.En}|{x.Tw}");
            }
            foreach(int i in Enumerable.Range(0,x.Copies)){
                slots.Add($"{x.Act}|{x.Npc}|{x.Model}|{x.Think}|{i}|{PartyEnemyEvents.ExtendedFirst+x.Slot+i}|0");
            }
            foreach(int extra in x.Boss?new[]{0,1}:new[]{0}){
                int id=x.Npc+extra;
                if(npc.Rows.TryGetValue(id,out var prior)){
                    Require(x.Pack=="erte"&&Number(prior,"behaviorVariationId")==Number(original,"behaviorVariationId")
                        &&Number(prior,"hp")==x.Hp&&Number(prior,"itemLotId_enemy")==-1,"Existing NPC conflict "+id);
                    continue;
                }
                var data=npc.Add(original,id,x.Cn);
                Set(data,"hp",BalanceAssets.ScaleHp(x.Hp));
                Set(data,"getSoul",BalanceAssets.Scale(extra==0?x.Runes:x.Runes/3));
                foreach(var field in new[]{"itemLotId_enemy","itemLotId_map","sleepCollectorItemLotId_enemy","sleepCollectorItemLotId_map"})Set(data,field,-1);
                Set(data,"isSoulGetByBoss",0);
                Set(data,"disableRespawn",0);
                TowerScalingAssets.Apply(data,tiers[x.Act][extra==1?1:x.Tier]);
            }
        }
        Write("enemy-pools.txt",ordinary);
        Write("boss-pool.txt",bosses);
        Write("enemy-pool-names.tsv",names);
        Write("party-pool-slots.tsv",slots);
        Write("expansion-encounters.tsv",Additions.Select(x=>$"{x.Model}|{x.Npc}|{x.Role}|{x.Cn}|{x.En}|{x.Tw}"));
        Console.WriteLine($"{pack}: {ordinary.Count-281} field and {bosses.Count-172} boss entries; {slots.Count}/600 multiplayer slots");
    }
    void VerifyEnemies(){
        var check=new Tables(output,defs);
        var npcs=check.Get("NpcParam",Additions.Select(r=>r.Npc).ToHashSet());
        var ai=check.IDs("NpcThinkParam");
        var models=check.IDs("ChrModelParam");
        var tiers=TowerScalingAssets.Tiers(baseline);
        foreach(var x in Additions){
            var n=npcs[x.Npc];
            int tier=TowerScalingAssets.TierEffect(tiers[x.Act][x.Tier]);
            Require(ai.Contains(x.Think)&&models.Contains(x.Model)&&Number(n,"hp")==x.Hp&&Number(n,"getSoul")==BalanceAssets.Scale(x.Runes)
                &&Number(n,"itemLotId_enemy")==-1&&Number(n,"itemLotId_map")==-1&&Number(n,"disableRespawn")==0
                &&n.Cells.Count(c=>c.Def.InternalName.StartsWith("spEffectID")&&Convert.ToInt32(c.Value)==tier)==1,"NPC verification: "+x.Cn);
            foreach(var suffix in new[]{".chrbnd",".behbnd",".anibnd","_h.texbnd","_l.texbnd"}){
                string file=$"chr/{x.Label}{suffix}.dcx";
                Require(File.Exists(Path.Combine(output,file))||File.Exists(Path.Combine(input,file)),"Missing "+file);
            }
            if(x.Pack=="convergence"){
                string action=$"action/script/{x.Label}.hks";
                var staged=Path.Combine(output,action);
                var script=new FileInfo(File.Exists(staged)?staged:Path.Combine(input,action));
                Require(script.Exists&&script.Length>0,"Missing actor script: "+action);
            }
        }
    }
}
