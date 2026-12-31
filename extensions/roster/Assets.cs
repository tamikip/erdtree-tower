using SoulsFormats;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
partial class Roster {
 static void Rename(byte[] bytes,string from,string to){
  foreach(var encoding in new[]{Encoding.ASCII,Encoding.Unicode}){
   var old=encoding.GetBytes(from);var value=encoding.GetBytes(to);
   Span<byte> rest=bytes;
   while(true){
    int index=rest.IndexOf(old);if(index<0)break;
    value.CopyTo(rest[index..]);rest=rest[(index+old.Length)..];
   }
  }
 }
 static byte[] AdaptThink(byte[] data){
  string text=Encoding.Latin1.GetString(data);
  Check(text.Contains("93510000"),"Unexpected Gundyr script");
  return Encoding.Latin1.GetBytes(text.Replace("93510000","987009350"));
 }
 void Assets(){
  const string common="script/aicommon.luabnd.dcx";
  var bundle=BND4.Read(src+"/"+common);
  var file=bundle.Files.Single(f=>f.ID==1000);
  var bytes=file.Bytes;
  var goals=bytes[0]==27?Encoding.UTF8.GetString(bytes,30,checked((int)BitConverter.ToInt64(bytes,22)-1)):Encoding.UTF8.GetString(bytes);
  Check(goals.StartsWith("GOAL_")&&!goals.Contains('\0'),"Unknown AI register");
  var reg=new Regex(@"(?m)^(GOAL_\w+)\s*=\s*(\d+)");
  var defined=new Dictionary<string,int>();
  foreach(Match m in reg.Matches(goals))defined[m.Groups[1].Value]=int.Parse(m.Groups[2].Value);
  var original=defined.Count;
  var links=File.ReadLines(Dest("roster-links.tsv")).Select(l=>l.Split('|')).ToDictionary(l=>l[0]);
  var files=new HashSet<string>();var shared=new HashSet<string>();
  var priorFiles=File.Exists(src+"/roster-files.txt")?File.ReadAllLines(src+"/roster-files.txt").ToHashSet():new HashSet<string>();
  foreach(var group in actors.GroupBy(x=>x.Pack)){
   var dir=donors[group.Key];
   void Copy(string rel,string from="",string to=""){
    if(from==to)from=to="";
    var dest=from==""?rel:rel.Replace(from,to);var source=Path.Combine(dir,rel);
    if(!files.Add(dest))return;
    var path=Dest(dest);
    if(File.Exists(src+"/"+dest)&&!priorFiles.Contains(dest)){
     if(!SHA256.HashData(File.ReadAllBytes(src+"/"+dest)).SequenceEqual(SHA256.HashData(File.ReadAllBytes(source))))
      throw new Exception("Shared asset conflict "+dest);
     return;
    }
    if(rel=="chr/c8903.chrbnd.dcx")Duelist(dir,path);
    else if(rel=="chr/c9300.anibnd.dcx")MergeEmitter(dir,path,9300);
    else if(rel=="chr/c9710.anibnd.dcx")MergeEmitter(dir,path,9710);
    else if(rel is "script/935000_battle.luabnd.dcx" or "script/919000_battle.luabnd.dcx" or "script/940100_battle.luabnd.dcx"){
     var battle=BND4.Read(source);
     var script=battle.Files.Single(i=>i.Name.EndsWith(Path.GetFileName(rel).Replace(".luabnd.dcx",".lua")));
     if(rel.Contains("935000"))script.Bytes=AdaptThink(script.Bytes);
     else if(rel.Contains("940100")){
      var text=Encoding.Latin1.GetString(script.Bytes);
      const string marker="    probabilities[20] = 0";
      Check(text.Split(marker).Length==2,"Unexpected younger prince AI");
      const string weights="""
    if distanceEnemy > 36 or not ai:IsFinishTimer(2) then
        probabilities[20] = 100
    else
        probabilities[1] = distanceEnemy < 10 and 70 or 30
        probabilities[2] = 100 - probabilities[1]
        ai:SetTimer(2, 4)
    end
""";
      script.Bytes=Encoding.Latin1.GetBytes(text.Replace(marker,weights));
     }
     else{
      var text=Encoding.Latin1.GetString(script.Bytes);
      Check(text.Contains("GOAL_OldmanCrystal_919000_919000_AfterAttackAct"),"Crystal Sage script changed");
      script.Bytes=Encoding.Latin1.GetBytes(text.Replace("GOAL_OldmanCrystal_919000_919000_AfterAttackAct","GOAL_OldmanCrystal_919000_AfterAttackAct"));
     }
     battle.Write(path);
    }else if(from=="")File.Copy(source,path,true);
    else if(rel.EndsWith(".hks")){
     byte[] data=File.ReadAllBytes(source);Rename(data,from,to);File.WriteAllBytes(path,data);
    }else{
     var b=BND4.Read(source);
     foreach(var f in b.Files){f.Name=f.Name.Replace(from,to);Rename(f.Bytes,from,to);}
     b.Write(path);
     Check(BND4.Read(path).Files.All(f=>!f.Name.Contains(from)),dest);
    }
   }
   if(group.Key=="erte"&&File.Exists(dir+"/roster.tsv")){
    foreach(var rel in File.ReadLines(dir+"/roster-files.txt")){
     Check(Regex.IsMatch(rel,@"\A(?:chr|sfx|action/script|script)/[\w .-]+\.(?:dcx|hks)\z")&&!rel.Contains("..")&&rel!=common,"Unexpected roster asset "+rel);
     if(!files.Add(rel))continue;
     var source=Path.Combine(dir,rel);
     Check((File.GetAttributes(source)&FileAttributes.ReparsePoint)==0,"Linked roster file");
     File.Copy(source,Dest(rel));
    }
    continue;
   }
   var aiCommon=BND4.Read(dir+"/"+common);
   var sourceGoals=aiCommon.Files.Single(f=>f.ID==1000).Bytes;
   var wanted=group.Select(x=>int.Parse(links[x.Label][4])/100).ToHashSet();
   foreach(Match m in reg.Matches(Encoding.UTF8.GetString(sourceGoals))){
    var key=m.Groups[1].Value;int id=int.Parse(m.Groups[2].Value);
    if(!wanted.Contains(id/100))continue;
    if(defined.TryGetValue(key,out int old)){Check(old==id,"Conflicting GOAL "+key);continue;}
    defined.Add(key,id);goals+=$"\n{key} = {id}";
   }
   void Define(string key,int id){
    if(defined.TryGetValue(key,out var before)){Check(before==id,"Subgoal conflict "+key);return;}
    defined[key]=id;goals+=$"\n{key} = {id}";
   }
   void Alias(string key,string original)=>Define(key,defined[original]);
   if(group.Key=="convergence"){
    if(wanted.Contains(4435))Define("GOAL_TowerMatriarchSnake_Battle",443500);
    if(wanted.Contains(5835)){
     Define("GOAL_RoamArmyDLCAxe583500_Battle",583500);
     Define("GOAL_RoamArmyDLCAxe583500_AfterAttackAct",583501);
    }
    if(wanted.Contains(5252)){
     Define("GOAL_SoldierofGodrick525200_Battle",525200);
     Define("GOAL_SoldierofGodrick525200_AfterAttackAct",525201);
    }
    if(wanted.Contains(3301))Alias("GOAL_MarikaLineageWomanDagger330100_AfterAttackAct","GOAL_MarikaLineageWomanDagger330101_AfterAttackAct");
    if(wanted.Contains(3302))Alias("GOAL_MarikaLineageWomanDagger330200_AfterAttackAct","GOAL_MarikaLineageWomanDagger330201_AfterAttackAct");
   }
   if(group.Key=="erte"){
    Define("GOAL_TowerClawsSmall_Battle",711000);
    Define("GOAL_TowerClawsLarge_Battle",711100);
    Alias("GOAL_DarknessSmallBrother_525100_Battle","GOAL_DarknessSmallBrother_940100_Battle");
    Alias("GOAL_FullArmor_865000_AfterAttackAct","GOAL_Fullarmor_865000_AfterAttackAct");
    Alias("GOAL_YUPA867000_Battle_AfterAttackAct","GOAL_YUPA867000_AfterAttackAct");
    Alias("GOAL_HollowCorvian_Dagger_927000_AfterAttackAct","GOAL_HollowCorvian_Dagger_927001_AfterAttackAct");
    foreach(var suffix in new[]{"Battle","Battle_AfterAttackAct"})Alias("GOAL_DarknessDragon856000_"+suffix,"GOAL_DarknessDragon_856000_"+suffix);
    int privateGoal=990700;
    void Private(string key){
     if(defined.TryGetValue(key,out var prior)&&prior==privateGoal){privateGoal++;return;}
     Check(!defined.ContainsValue(privateGoal),"Occupied AI slot");Define(key,privateGoal++);
    }
    foreach(var key in new[]{"GOAL_CrowKnight_Claw_868010_AfterQuickStepAct","GOAL_CrowKnight_Claw_868010_AfterGuardBreakAct","GOAL_CrucifyTheDead_876000_StepAttack","GOAL_HumanWorm_Youngs_948000_AfterAttackAct","GOAL_HumanWorm_Adult_949000_AfterAttackAct"})Private(key);
    foreach(var suffix in new[]{"Right","Left","Back","LR","BLR","Front"})Private("GOAL_EnemyStep"+suffix);
    foreach(var extra in aiCommon.Files.Where(f=>f.ID is >=9112 and <=9146 or 9149 or 9151 or 9152)){
     bundle.Files.RemoveAll(b=>b.ID==extra.ID||b.Name==extra.Name);
     if(extra.ID==9149){
      var steps=Encoding.Latin1.GetString(extra.Bytes);
      var start=steps.IndexOf("RegisterTableGoal(GOAL_EnemyStepRight,",StringComparison.Ordinal);
      Check(start>0,"Unknown step helper layout");extra.Bytes=Encoding.Latin1.GetBytes(steps[start..]);
     }
     if(extra.ID is 9141 or 9142){
      var actual=extra.ID==9141?"GOAL_SkeletonKing_861000_Default_Battle":"GOAL_SkeletonKing_861000_HeatUp_Battle";
      extra.Bytes=Encoding.Latin1.GetBytes(Encoding.Latin1.GetString(extra.Bytes).Replace("GOAL_StormyKing501000_Battle",actual));
     }
     foreach(Match m in Regex.Matches(Encoding.UTF8.GetString(extra.Bytes),@"RegisterTableGoal\((GOAL_\w+)"))
      Check(defined.ContainsKey(m.Groups[1].Value),"Unregistered subgoal "+m.Groups[1].Value);
     if(extra.ID==9133)extra.Bytes=AdaptThink(extra.Bytes);
     bundle.Files.Add(extra);
    }
    Check(bundle.Files.Count(f=>f.ID is >=9112 and <=9146 or 9149 or 9151 or 9152)==38,"Unexpected shared AI version");
    bundle.Files.Sort((a,b)=>a.ID.CompareTo(b.ID));
   }
   foreach(var x in group){
    foreach(var f in Directory.EnumerateFiles(dir+"/chr",x.Orig+"*.dcx"))
     Copy("chr/"+Path.GetFileName(f),x.Orig,x.Label);
    var family=x.Src switch{
     8903=>2035,1410=>8730,3705 when x.Pack=="erte"=>3703,8861=>8860,9101 or 9102=>9100,
     9121 or 9230 or 9241 or 9242=>9240,9122=>9120,9181=>9180,9246=>9245,
     9385 or 9386 or 9387=>x.Src-4,_=>x.Src};
    var baseLabel=$"c{family:D4}";
    if(family!=x.Src)foreach(string ext in new[]{"anibnd","behbnd"}){
     if(!File.Exists($"{dir}/chr/{x.Orig}.{ext}.dcx"))
      foreach(var fileName in Directory.EnumerateFiles(dir+"/chr",baseLabel+"*."+ext+".dcx"))
       Copy("chr/"+Path.GetFileName(fileName),baseLabel,x.Label);
    }
    if(x.Model==8903)foreach(string level in new[]{"h","l"}){
     var rel=$"chr/c8903_{level}.texbnd.dcx";
     var bundleTex=BND4.Read($"{dir}/chr/c2030_{level}.texbnd.dcx");
     foreach(var item in bundleTex.Files)item.Name=item.Name.Replace("c2030","c8903");
     Check(files.Add(rel)&&!File.Exists(src+"/"+rel),"Duelist texture conflict");
     bundleTex.Write(Dest(rel));
    }
    var h=File.Exists($"{dir}/action/script/{x.Orig}.hks")?x.Orig:baseLabel;
    Copy($"action/script/{h}.hks",h,x.Label);
    var sfx=$"sfx/sfxbnd_{x.Orig}.ffxbnd.dcx";
    if(File.Exists(dir+"/"+sfx)&&!(x.Model==7510&&File.Exists(src+"/"+sfx)))Copy(sfx,x.Orig,x.Label);
    var link=links[x.Label];int goal=int.Parse(link[4]),logic=int.Parse(link[3]);
    Check(defined.ContainsValue(goal)||x.Model is 5662 or 5861 or 4494 or 3709 or 5253,"Unknown GOAL "+goal);
    foreach(var (id,kind) in new[]{(goal,"battle"),(logic,"logic")}){
     var script=$"script/{id:D6}_{kind}.luabnd.dcx";
     if(kind=="logic"&&id==10000)continue;
     if(kind=="battle"&&x.Model is 8540 or 4435 or 7110 or 7111){
      Check((!File.Exists(src+"/"+script)||priorFiles.Contains(script))&&files.Add(script),"Trial script conflict");
      TrialAi(dir+"/script/"+(group.Key=="erte"?"853000":"210500")+"_battle.luabnd.dcx",Dest(script),id);
     }else if(File.Exists(dir+"/"+script))Copy(script);
     else shared.Add(script);
    }
   }
  }
  if(actors.Any(x=>x.Model is 9385 or 9386 or 9387))DeaconMaterials(dst,dst);
  if(actors.Any(x=>x.Entity==Core))CoreAssets(donors["convergence"],files);
  file.Bytes=Encoding.UTF8.GetBytes(goals.EndsWith('\n')?goals:goals+"\n");bundle.Write(Dest(common));
  var verified=BND4.Read(Dest(common));
  Check(bundle.Files.All(f=>verified.Files.Single(r=>r.ID==f.ID).Bytes.SequenceEqual(f.Bytes)),"GOAL readback");
  File.WriteAllLines(Dest("roster-files.txt"),files.Order());
  Console.WriteLine($"Checked {files.Count} assets; {defined.Count-original} new AI constants. Game scripts: {string.Join(", ",shared.Order())}");
 }
}
