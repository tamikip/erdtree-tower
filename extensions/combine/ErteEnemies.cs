using SoulsFormats;
using System.Text;
using System.Text.RegularExpressions;

static class ErteEnemies {
 static void Require(bool ok,string message){
  if(!ok)throw new InvalidDataException(message);
 }
 static void Save(string path,BND4 bundle,Action<BND4> verify){
  var tmp=path+"."+Guid.NewGuid().ToString("N")+".tmp";
  try{
   bundle.Write(tmp);
   verify(BND4.Read(tmp));
   File.Move(tmp,path,true);
  }finally{File.Delete(tmp);}
 }

 public static void Apply(string assets,string donor,bool release){
  var chr=Path.Combine(assets,"chr");
  var script=Path.Combine(assets,"script");
  const string mat="material/allmaterial.matbinbnd.dcx";
  var path=Path.Combine(assets,mat);
  var bundle=BND4.Read(path);
  var names=StringComparer.OrdinalIgnoreCase;
  string Key(BinderFile file)=>Path.GetFileNameWithoutExtension(file.Name);
  var required=new HashSet<string>(names);
  foreach(var id in new[]{3709,4021,4349,4961,7700,7710,7711,7712,7720,7800,7810,7820,7900,7910,7920,7930,8600}){
   var model=BND4.Read($"{chr}/c{id}.chrbnd.dcx");
   foreach(var f in model.Files.Where(f=>f.Name.EndsWith(".flver")))
    foreach(var m in FLVER2.Read(f.Bytes).Materials)required.Add(Path.GetFileNameWithoutExtension(m.MTD));
  }
  required.ExceptWith(bundle.Files.Select(Key));
  if(required.Count>0){
   var source=string.IsNullOrEmpty(donor)?null:BND4.Read(Path.Combine(donor,mat));
   if(source==null||!required.IsSubsetOf(source.Files.Select(Key))){
    var warning=$"Missing {required.Count} ERTE materials. Set TOWER_ERTE_SOURCE to the original ERTE SOTE directory or use a repaired scene-assets profile.";
    Require(!release,warning);
    Console.Error.WriteLine(warning);
   }else{
    var entries=source.Files.Where(f=>required.Contains(Key(f))&&!f.Name.Contains("@Backup",StringComparison.OrdinalIgnoreCase)).ToDictionary(Key,names);
    Require(required.SetEquals(entries.Keys),"Missing ERTE materials: "+string.Join(", ",required.Except(entries.Keys,names)));
    int next=bundle.Files.Max(f=>f.ID)+1;
    foreach(var f in entries.Values){
     MATBIN.Read(f.Bytes);
     f.ID=next++;
     bundle.Files.Add(f);
    }
    Save(path,bundle,b=>Require(b.Files.Count==bundle.Files.Count&&required.IsSubsetOf(b.Files.Select(Key)),"Material readback failed"));
    Console.WriteLine($"ERTE materials added: {entries.Count}");
   }
  }

  int textures=0;
  foreach(var (target,source,prefix,count) in new[]{
   (9121,9120,"c9129_",24),(9122,9120,"c9129_",24),(9452,9450,"c9459_",3),
   (8750,9180,"c9180_light_",3),(9180,9181,"c9181_1404_",3),(7910,7900,"c7900_",8)
  })foreach(var level in new[]{"h","l"}){
   string FileName(int id)=>$"{chr}/c{id}_{level}.texbnd.dcx";
   BinderFile Tpf(BND4 b)=>b.Files.Single(f=>f.Name.EndsWith(".tpf"));
   var dest=BND4.Read(FileName(target));
   var entry=Tpf(dest);
   var data=TPF.Read(entry.Bytes);
   int before=data.Textures.Count;
   var known=data.Textures.Select(t=>t.Name).ToHashSet(names);
   var from=TPF.Read(Tpf(BND4.Read(FileName(source))).Bytes);
   var shared=from.Textures.Where(t=>t.Name.StartsWith(prefix,StringComparison.OrdinalIgnoreCase)
    &&(target!=9452||Regex.IsMatch(t.Name,@"^c9459_[amn](_l)?$"))).ToArray();
   Require(shared.Length==count&&shared.All(t=>t.Name.EndsWith("_l")== (level=="l")),"Unexpected textures: "+FileName(source));
   foreach(var t in shared)if(known.Add(t.Name))data.Textures.Add(t);
   if(target==8750&&level=="l"){
    var originals=TPF.Read(entry.Bytes).Textures.ToDictionary(t=>t.Name,names);
    foreach(var part in new[]{"body2","cloth2","eye2","skirt","tunic","vest","wepon_wood","zubon"}){
     var alias=$"c8750_{part}_m_l";
     if(!known.Add(alias))continue;
     var texture=originals[$"c8750_{part}_r_l"];
     texture.Name=alias;
     data.Textures.Add(texture);
    }
   }
   if(before==data.Textures.Count)continue;
   Require(known.Count==data.Textures.Count,"Duplicate textures: "+FileName(target));
   entry.Bytes=data.Write();
   Save(FileName(target),dest,b=>Require(known.SetEquals(TPF.Read(Tpf(b).Bytes).Textures.Select(t=>t.Name)),"Texture readback failed"));
   textures++;
  }
  Console.WriteLine($"ERTE texture bundles updated: {textures}");
  RepairModels(chr);
  RepairAI(script);
 }

 static void RepairModels(string chr){
  int updated=0;
  foreach(var id in new[]{8670,8790,7820,8861}){
   var path=$"{chr}/c{id}.chrbnd.dcx";
   var bundle=BND4.Read(path);
   BinderFile Model(BND4 b)=>b.Files.Single(f=>f.Name.EndsWith(".flver"));
   var file=Model(bundle);
   var model=FLVER2.Read(file.Bytes);
   var changed=false;
   HashSet<string> Names(string level){
    var b=BND4.Read($"{chr}/c{id}_{level}.texbnd.dcx");
    var tpf=TPF.Read(b.Files.Single(f=>f.Name.EndsWith(".tpf")).Bytes);
    return tpf.Textures.Select(t=>t.Name).ToHashSet(StringComparer.OrdinalIgnoreCase);
   }
   var high=Names("h");
   var low=Names("l");
   bool Available(string key)=>high.Contains(key)&&low.Contains(key+"_l");
   void Redirect(string old,string replacement){
    if(high.Contains(old)||low.Contains(old+"_l"))return;
    foreach(var t in model.Materials.SelectMany(m=>m.Textures)){
     if(!string.Equals(t.Path,old+".tif",StringComparison.OrdinalIgnoreCase))continue;
     Require(Available(replacement),"Missing replacement texture: "+replacement);
     t.Path=replacement+".tif";
     changed=true;
    }
   }
   switch(id){
    case 8670:Redirect("c8670_Body_r","c8670_Body_m");break;
    case 8790:Redirect("c8790_goldBody_m","c8790_Body_m");break;
    case 7820:
     Redirect("c7820_em2","c7820_em");
     Redirect("c7820_wp_em2","c7820_WP_em");
     break;
    case 8861:
     var head=model.Materials.SingleOrDefault(m=>m.Name=="#16# head04");
     if(head==null||!head.MTD.EndsWith("C[ARSN][cinder].mtd"))break;
     var source=model.Materials.Single(m=>m.Name=="#14# head03");
     Require(source.MTD=="C[c2500]_Arts_claw.matbin"&&source.GXIndex==head.GXIndex
      &&source.Textures.Any(t=>t.Path=="c8861_head_m.tif")&&Available("c8861_head_m")
      &&head.Textures.Any(t=>Path.GetFileName(t.Path)=="c1211_head_r.tif"),"Unexpected c8861 head materials");
     head.MTD=source.MTD;
     head.Textures=source.Textures.ToList();
     changed=true;
     break;
   }
   if(!changed)continue;
   file.Bytes=model.Write();
   Save(path,bundle,b=>{
    var result=FLVER2.Read(Model(b).Bytes);
    Require(result.Write().SequenceEqual(file.Bytes),"Model readback failed: "+path);
   });
   updated++;
  }
  Console.WriteLine($"ERTE models updated: {updated}");
 }

 static string AddGoalAlias(string text){
  const string source="GOAL_CrimsonBatBitS_793200_AfterAttackAct";
  const string alias="GOAL_CrimsonBat_Bit_S_793200_AfterAttackAct";
  string[] Values(string key)=>Regex.Matches(text,@"(?m)^\s*"+key+@"\s*=\s*(\d+)\b").Select(m=>m.Groups[1].Value).ToArray();
  var current=Values(alias);
  Require(Values(source).SequenceEqual(new[]{"793291"})&&current.All(v=>v=="793291"),"Unexpected 793200 AI registry");
  return current.Length>0?text:text+"\n"+alias+" = 793291\n";
 }

 static string InsertBefore(string text,string marker,string block){
  block=block.ReplaceLineEndings("\n");
  if(text.Contains(block))return text;
  var index=text.IndexOf(marker,StringComparison.Ordinal);
  Require(index>=0&&index==text.LastIndexOf(marker,StringComparison.Ordinal),"Unexpected AI marker: "+marker);
  return text.Insert(index,block+"\n");
 }

 static void RepairAI(string script){
  const string bridge="""
    if ai:GetNpcThinkParamID() == 987008560 and math.abs(distanceYEnemy) < 8 and distanceEnemy <= 100 and ai:IsVisibleTarget(TARGET_ENE_0) then
        local empty = true
        for _, weight in pairs(probabilities) do
            if weight > 0 then empty = false break end
        end
        if empty then
            probabilities[31] = 50
            probabilities[32] = SetCoolTime(ai, goal, 3002, 60, 20, 0)
            probabilities[33] = 30
        end
    end
""";
  const string angel="""
    if ai:GetNpcThinkParamID() == 987009490 then
        hpTarget = TARGET_ENE_0
        if not ai:IsVisibleTarget(hpTarget) or ai:GetDist(hpTarget) > 60 then
            HumanWorm_Adult_949000_Battle_Act03(ai, goal)
        elseif ai:GetRandam_Int(1, 100) <= 50 then
            HumanWorm_Adult_949000_Battle_Act01(ai, goal)
            goal:AddSubGoal(GOAL_COMMON_Wait, 2, TARGET_NONE, 0, 0, 0)
        else
            HumanWorm_Adult_949000_Battle_Act02(ai, goal)
        end
        return
    end
""";
  const string spaceCheck="""
local function SpaceCheckBeforeAct(ai, goal, angle, distance, weight)
    if weight and weight > 0 and SpaceCheck(ai, goal, angle, distance) then return weight end
    return 0
end

""";
  int updated=0;
  void Patch(string name,params int[] ids){
   var path=Path.Combine(script,name+".luabnd.dcx");
   var bundle=BND4.Read(path);
   var edits=new Dictionary<int,byte[]>();
   foreach(var id in ids){
    var file=bundle.Files.Single(f=>id<10000?f.ID==id:f.Name.EndsWith(name+".lua"));
    Require(file.Bytes[0]!=27,"Unexpected compiled ERTE script "+file.Name);
    var original=Encoding.Latin1.GetString(file.Bytes);
    var text=id is 856000 or 949000?original.ReplaceLineEndings("\n"):original;
    text=Regex.Replace(text,@"\bAI_EXCEL_THINK_PARAM_TYPE__thinkattr_doAdmirer\b","AI_EXCEL_THINK_PARAM_TYPE__thinkAttr_doAdmirer");
    if(id is 874010 or 882000 or 946000 or 9127 or 9128){
     if(!text.Contains("function SpaceCheckBeforeAct("))text=spaceCheck+text;
    }
    if(id is 858000 or 9117 or 9123 or 9130)
     text=text.Replace("GOAL_COMMON_ApproachTarget_AlwaysGuard","GOAL_COMMON_ApproachTarget");
    if(id is 881000 or 882000 or 887000 or 9141 or 9142 or 9145 or 9146)
     text=Regex.Replace(text,@"local actAfter = REGIST_FUNC\(ai, goal, (\w+_ActAfter_AdjustSpace)\)",
      m=>original.Contains("function "+m.Groups[1].Value+"(")?m.Value:"local actAfter = function() return 0 end");
    text=id switch{
     1000=>AddGoalAlias(text),
     856000=>InsertBefore(text,"    acts[1] = REGIST_FUNC(ai, goal, GOAL_856000_DarknessDragon_Act01)",bridge),
     9145=>text.Replace("elseif thinkParam == 91600020 then","elseif thinkParam == 91600020 or thinkParam == 987009160 then"),
     910000=>text.Replace("GOAL_KingCastleKight910000_Battle","GOAL_KingCastleKight_910000_Battle"),
     9123=>text.Replace("KingCastleKight_sword_ActAfter_AdjustSpace","KingCastleKight_sword_AdjustSpace"),
     9124=>text.Replace("function DragonGuardianKnight_316000_Act21(","function GreaterDemon_Battle_Act21("),
     9127=>text.Replace("            SpearSilverKnight_StartObserveArea(ai)","            if SpearSilverKnight_StartObserveArea then SpearSilverKnight_StartObserveArea(ai) end"),
     883000=>text.Replace("probabilities[6] = 1","probabilities[6] = 0"),
     925010=>text.Replace("return Gargoyle_925010_ComboBackStep(ai, goal)","return Gargoyle_925010_ComboBackStep and Gargoyle_925010_ComboBackStep(ai, goal) or false")
      .Replace("probabilities[10] = 20","probabilities[10] = 0"),
     949000=>InsertBefore(text,"    HumanWorm_Adult_949000_eventTargetChange(ai)\n    local distance =",angel)
      .Replace("Goal.Interrupt = function (self, ai, goal)\n    HumanWorm_Adult_949000_eventTargetChange(ai)",
       "Goal.Interrupt = function (self, ai, goal)\n    if ai:GetNpcThinkParamID() == 987009490 then return false end\n    HumanWorm_Adult_949000_eventTargetChange(ai)")
      .Replace("probabilities[54] = 100","probabilities[53] = 100"),
     975000=>text.Replace("probabilities[30] = 100","probabilities[20] = 100"),
     926000=>text.Replace("Sandworm_926000_AdjustSpace","Sandworm_926000_ActAfter_AdjustSpace"),
     945100 or 945200=>text.Replace("BossFather_ActAfter_AdjustSpace",$"Shadow_{id}_ActAfter_AdjustSpace"),
     868010=>text.Replace("GOAL_COMMON_EndureAttack","GOAL_COMMON_Attack"),
     9140=>text.Replace("GOAL_COMMON_StabCounterAttack","GOAL_COMMON_Attack"),
     _=>text
    };
    if(id==9145)Require(text.Contains("thinkParam == 91600020 or thinkParam == 987009160 then"),"Missing 9160 tower AI branch");
    if(id==949000)Require(text.Contains("if ai:GetNpcThinkParamID() == 987009490 then return false end"),"Missing 9490 tower interrupt guard");
    if(text==original)continue;
    edits[file.ID]=file.Bytes=Encoding.Latin1.GetBytes(text);
   }
   if(edits.Count==0)return;
   Save(path,bundle,b=>Require(edits.All(e=>b.Files.Single(f=>f.ID==e.Key).Bytes.SequenceEqual(e.Value)),"AI readback failed: "+name));
   updated+=edits.Count;
  }
  Patch("aicommon",1000,9112,9113,9116,9117,9118,9119,9121,9122,9123,9124,9127,9128,9130,9131,9132,9140,9141,9142,9145,9146);
  foreach(var id in new[]{853000,856000,856100,858000,866000,867000,867100,868010,870000,874010,881000,882000,883000,
   884000,887000,910000,917099,925010,926000,927000,945000,945100,945200,946000,949000,975000,980000})
   Patch(id+"_battle",id);
  Console.WriteLine($"ERTE AI scripts updated: {updated}");
 }
}
