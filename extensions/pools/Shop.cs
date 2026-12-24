using SoulsFormats;
using System.Reflection;

sealed partial class Pools
{
    static string[] ReadAshDetails(string dir)
    {
        string path = Path.Combine(dir, "random-ash-details.tsv");
        if (File.Exists(path)) return File.ReadAllLines(path).Where(l => !string.IsNullOrWhiteSpace(l)).ToArray();
        using var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("random-ash-details.tsv");
        if (s == null) return Array.Empty<string>();
        using var r = new StreamReader(s);
        return r.ReadToEnd().Split(new[] { '\r', '\n' }, StringSplitOptions.RemoveEmptyEntries);
    }
    static string AshName(string lang)=>lang switch{"engus"=>"Flame Sweep","zhotw"=>"火焰橫掃",_=>"火焰横扫"};
    static string AshLabel(string lang)=>lang switch{"engus"=>"Ash of War: ","zhotw"=>"戰灰：",_=>"战灰："}+AshName(lang);
    static string AshSkill(string lang)=>lang switch{"engus"=>"Skill: ","zhotw"=>"戰技：",_=>"战技："}+AshName(lang);
    IEnumerable<(int id,string name,string group)> ShopWeapons()
    {
        var records=Read(root,"changes.tsv").Select(l=>l.Split('|')).Where(v=>v[0]=="weapon")
            .ToDictionary(v=>int.Parse(v[1]),v=>v[2]);
        var table=target.Get("EquipParamWeapon",records.Keys.ToHashSet());
        foreach(var(id,name) in records){
            var row=table[id];
            int type=Number(row,"wepType");
            // ERTE 180000 is a projectile placeholder with no equippable model.
            if(id==180000&&type==0&&Number(row,"equipModelId")==0)continue;
            Require(type>0&&!string.IsNullOrWhiteSpace(name),"Invalid weapon: "+id);
            yield return (id,name,type switch{57=>"staff",61=>"seal",81=>"arrow",83=>"greatarrow",85=>"bolt",_=>""});
        }
    }
    static int SkillType(PARAM.Row row)
    {
        var cell = row.Cells.FirstOrDefault(c => c.Def.InternalName == "swordArtsTypeDlc")
                ?? row.Cells.FirstOrDefault(c => c.Def.InternalName == "swordArtsTypeNew")
                ?? row.Cells.First(c => c.Def.InternalName == "swordArtsType");
        return Convert.ToInt32(cell.Value);
    }
    IEnumerable<(int id,string name)> ShopGems()
    {
        var old=new Tables(baseline,defs).IDs("EquipParamGem");
        var skills=target.Get("SwordArtsParam");
        var labels=ReadAshDetails(input).Select(l=>l.Split('\t')).ToDictionary(v=>int.Parse(v[0]),v=>v[1]);
        foreach(var (id,row) in target.Get("EquipParamGem").Rows.OrderBy(v=>v.Key)){
            if(old.Contains(id))continue;
            int skill=Number(row,"swordArtsParamId");
            Require(skills.Rows.ContainsKey(skill)&&SkillType(skills[skill])!=255&&
                row.Cells.Any(c=>c.Def.InternalName.StartsWith("canMountWep_")&&Convert.ToInt32(c.Value)==1),"Unusable ash: "+id);
            if(id==Map("EquipParamGem",80600)&&hasConv){
                Require(skill==Map("SwordArtsParam",831)&&SkillType(skills[skill])==291,"Unexpected Flame Sweep");
                yield return (id,AshLabel("zhocn"));
            }else{
                Require(labels.TryGetValue(id,out var text)&&!string.IsNullOrWhiteSpace(text)&&!text.Contains("[ERROR]"),"Unlabelled ash: "+id);
                yield return (id,text);
            }
        }
    }
    void BuildShop()
    {
        var catalog=Read(baseline,"shop-catalog.txt").ToList();
        var extras=Read(baseline,"shop-extras.txt").ToList();
        foreach(var(id,name,group) in ShopWeapons()){
            if(group=="")catalog.Add($"0|{id}|1800|{name}");
            else if(group is "staff" or "seal")extras.Add($"{group}|0|{id}|2400|1|{name}");
            else extras.Add($"{group}|0|{id}|{(group=="greatarrow"?100:60)}|-1|{name}");
        }
        foreach(var(id,name) in ShopGems())catalog.Add($"4|{id}|1200|{name}");
        Write("shop-catalog.txt",catalog);
        Write("shop-extras.txt",extras);
        if(hasConv){
            var text=ReadAshDetails(input).ToList();
            int id=Map("EquipParamGem",80600);
            if(!text.Any(line=>line.StartsWith(id+"\t")))text.Add($"{id}\t{AshLabel("zhocn")}\t{AshSkill("zhocn")}");
            Write("random-ash-details.tsv",text);
        }
    }
    void VerifyShop()
    {
        var offers=Read(output,"shop-catalog.txt").Select(l=>l.Split('|')).ToDictionary(v=>(v[0],int.Parse(v[1])));
        var extras=Read(output,"shop-extras.txt").Select(l=>l.Split('|')).ToDictionary(v=>(v[0],int.Parse(v[2])));
        foreach(var(id,_,group) in ShopWeapons()){
            Require(group==""?offers.ContainsKey(("0",id)):extras.ContainsKey((group,id)),"Missing shop weapon "+id);
        }
        foreach(var(id,_) in ShopGems())Require(offers.ContainsKey(("4",id)),"Missing shop gem "+id);
        Require(ShopGems().Count()==(hasErte?17:0)+(hasConv?8:0),"Ash count");
        Console.WriteLine($"{pack}: shop includes {ShopWeapons().Count()} extension weapons/ammo and {ShopGems().Count()} ashes");
    }
}
