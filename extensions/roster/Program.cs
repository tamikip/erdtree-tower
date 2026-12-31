using SoulsFormats;
using System.Text;
using System.Text.RegularExpressions;
using System.Security.Cryptography;

record Actor(string Pack,int Src,int Model,int Source,int Think,int Act,string Tier,int Hp,string Name,string En,int Slot) {
 public int Npc=>(Slot==720?988000000:987000000)+Model;
 public int Ai=>987000000+Model;
 public uint Entity=>(uint)(48040000+Slot);
 public string Label=>$"c{Model:D4}";
 public string Orig=>$"c{Src:D4}";
 public static Actor Parse(string line){
  var v=line.Split('|');int I(int n)=>int.Parse(v[n]);
  return new(v[0],I(1),I(2),I(3),I(4),I(5),v[6],I(7),v[8],v[9],I(10));
 }
}
partial class Roster {
 const uint MimicEntity=51040742,MimicCombat=45007997,MimicRequest=45023800,MimicReady=45023801,MimicPosBase=45023802,MimicCapFlag=45023804;
 const long MimicCreateId=51040742,MimicBattleId=51140742;
 static EMEVD.Event MimicCreateEvent(){
  var ev=new EMEVD.Event(MimicCreateId,EMEVD.Event.RestBehaviorType.Restart);
  PersonalEvents.Local(ev);
  ev.Instructions.Add(new(2004,1,new object[]{MimicEntity,(byte)0}));
  ev.Instructions.Add(new(2004,15,new object[]{MimicEntity,(byte)1}));
  ev.Instructions.Add(new(2004,5,new object[]{MimicEntity,(byte)0}));
  ev.Instructions.Add(new(2004,29,new object[]{MimicEntity,(byte)1}));
  ev.Instructions.Add(new(4,7,new object[]{(sbyte)0,MimicEntity,(byte)0,(sbyte)0,1f}));
  ev.Instructions.Add(new(2003,66,new object[]{(byte)0,MimicReady,(byte)0}));
  ev.Instructions.Add(new(3,0,new object[]{(sbyte)0,(byte)1,(byte)0,MimicRequest}));
  ev.Instructions.Add(new(2004,35,new object[]{MimicEntity,(byte)1}));
  ev.Instructions.Add(new(2004,29,new object[]{MimicEntity,(byte)0}));
  ev.Instructions.Add(new(2004,5,new object[]{MimicEntity,(byte)1}));
  ev.Instructions.Add(new(4,7,new object[]{(sbyte)0,MimicEntity,(byte)1,(sbyte)0,1f}));
  for(uint slot=0;slot<3;slot++){
   sbyte group=(sbyte)(slot+1);
   for(uint bit=0;bit<2;bit++)ev.Instructions.Add(new(3,0,new object[]{group,(byte)((slot>>((int)bit))&1),(byte)0,MimicPosBase+bit}));
   ev.Instructions.Add(new(1000,1,new object[]{(byte)1,(byte)0,group}));
   ev.Instructions.Add(new(2004,42,new object[]{MimicEntity,(byte)1,45019800u+slot*10u,-1,10000u}));
  }
  ev.Instructions.Add(new(2003,66,new object[]{(byte)0,MimicReady,(byte)1}));
  ev.Instructions.Add(new(3,0,new object[]{(sbyte)0,(byte)0,(byte)0,MimicRequest}));
  ev.Instructions.Add(new(2004,5,new object[]{MimicEntity,(byte)0}));
  ev.Instructions.Add(new(1000,4,new object[]{(byte)1}));
  return ev;
 }
 static EMEVD.Event MimicBattleEvent(){
  var ev=new EMEVD.Event(MimicBattleId,EMEVD.Event.RestBehaviorType.Restart);
  PersonalEvents.Local(ev);
  ev.Instructions.Add(new(2004,1,new object[]{MimicEntity,(byte)0}));
  ev.Instructions.Add(new(2004,15,new object[]{MimicEntity,(byte)1}));
  ev.Instructions.Add(new(3,0,new object[]{(sbyte)1,(byte)1,(byte)0,MimicRequest}));
  ev.Instructions.Add(new(3,0,new object[]{(sbyte)1,(byte)1,(byte)0,MimicCombat}));
  ev.Instructions.Add(new(0,0,new object[]{(sbyte)0,(byte)1,(sbyte)1}));
  ev.Instructions.Add(new(2004,1,new object[]{MimicEntity,(byte)1}));
  ev.Instructions.Add(new(2004,15,new object[]{MimicEntity,(byte)0}));
  ev.Instructions.Add(new(3,0,new object[]{(sbyte)-1,(byte)0,(byte)0,MimicRequest}));
  ev.Instructions.Add(new(3,0,new object[]{(sbyte)-1,(byte)0,(byte)0,MimicCombat}));
  ev.Instructions.Add(new(0,0,new object[]{(sbyte)0,(byte)1,(sbyte)-1}));
  ev.Instructions.Add(new(1000,4,new object[]{(byte)1}));
  return ev;
 }
 string root,src,dst,defs;
 readonly Dictionary<(string,string,int),int> remap=new();
 Actor[] actors;
 IEnumerable<Actor> Placements=>actors.Concat(actors.Where(x=>x.Model==8500&&x.Tier=="boss").Select(x=>x with {Slot=720,Hp=420,Tier="add"}));
 Dictionary<string,string> donors;
 static void Check(bool ok,string s){if(!ok)throw new InvalidDataException(s);}
 static int N(PARAM.Row r,string k)=>Convert.ToInt32(r[k].Value);
 static void Set(PARAM.Row r,string k,object v)=>r[k].Value=Convert.ChangeType(v,r[k].Value.GetType());
 string Dest(string rel){
  var p=Path.Combine(dst,rel);Directory.CreateDirectory(Path.GetDirectoryName(p));return p;
 }
 static void Main(string[] a){
  if(a is ["deacon-materials",var input,var dest]){DeaconMaterials(input,dest);return;}
  if(a is ["boss-effects",var definitions,var basis,var assets,var output]){
   BossEffects(definitions,basis,assets,output);
   DeaconMaterials(assets,output);
   return;
  }
  var p=new Roster{root=a[1],src=Path.Combine(a[1],"scene-assets"),dst=a[2],defs=a[3],
    donors=new(){{"erte",a[4]},{"convergence",a[5]}}};
  if(File.Exists(p.root+"/remaps.tsv"))foreach(var line in File.ReadLines(p.root+"/remaps.tsv")){
    var v=line.Split('\t');p.remap[(v[0],v[1],int.Parse(v[2]))]=int.Parse(v[3]);
  }
  if(a[6] is "convergence-bosses" or "erte-roster"){
   if(a[6]=="convergence-bosses"){
    using var reader=new StreamReader(typeof(Roster).Assembly.GetManifestResourceStream("actors.tsv"));
    p.actors=reader.ReadToEnd().Split('\n',StringSplitOptions.TrimEntries).Where(l=>l.StartsWith("convergence|"))
     .Select(Actor.Parse).Where(x=>x.Tier is "boss" or "phase" or "add" or "core").OrderBy(x=>x.Tier=="core").ToArray();
    Check(p.actors.Length==12&&p.actors.Count(x=>x.Tier=="boss")==8,"Unexpected Convergence boss set");
   }else p.actors=[];
   if(File.Exists(a[4]+"/roster.tsv")){
    var erte=File.ReadAllLines(a[4]+"/roster.tsv").Select(Actor.Parse).ToArray();
    Check(erte.Length>0&&erte.All(x=>x.Pack=="erte"),"Invalid ERTE roster");
    p.actors=erte.Concat(p.actors).ToArray();
   }
   if(File.Exists(p.src+"/roster.tsv")||File.Exists(p.src+"/roster-links.tsv"))
    Check(File.Exists(a[4]+"/roster.tsv")&&File.ReadLines(p.src+"/roster.tsv").SequenceEqual(File.ReadLines(a[4]+"/roster.tsv")),"Unexpected existing roster");
  }else p.actors=File.ReadAllLines(a[6]).Where(l=>l.Length>0&&!l.StartsWith('#')).Select(Actor.Parse).Where(x=>a[0].Split('-').Contains(x.Pack)).ToArray();
  Check(p.actors.Length>0&&p.actors.DistinctBy(x=>x.Model).Count()==p.actors.Length,"Duplicate model");
  var live=p.Placements.Where(x=>x.Slot>0).ToArray();
  Check(live.All(x=>x.Slot is >=618 and <779 || x.Slot==779&&x.Model==2151&&x.Tier=="core")&&live.DistinctBy(x=>x.Slot).Count()==live.Length&&p.actors.All(x=>(x.Slot==0)==(x.Tier=="debug")),"Invalid slots");
  Check(!Path.GetFullPath(p.dst).Equals(Path.GetFullPath(p.src),StringComparison.OrdinalIgnoreCase),"Separate stage required");
  Directory.CreateDirectory(p.dst);
  Console.WriteLine($"{a[0]}: total {p.actors.Length}, random {p.actors.Count(x=>x.Tier is "boss" or "weak" or "strong" or "elite")}, variants {p.actors.Count(x=>x.Tier=="variant")}, trials {p.actors.Count(x=>x.Tier=="trial")}, linked {p.Placements.Count(x=>x.Tier is "phase" or "add")}, test {p.actors.Count(x=>x.Slot==0)}");
  switch(a[7]){
   case "install":
    Check((a[6] is "convergence-bosses" or "erte-roster")&&!Directory.EnumerateFileSystemEntries(p.dst).Any(),"Fresh boss stage required");
    p.Maps();
    p.Parameters();
    p.Assets();
    foreach(var rel in File.ReadLines(p.Dest("roster-files.txt"))){
     var path=p.Dest(rel);
     if(!File.Exists(path))File.Copy(Path.Combine(p.src,rel),path);
    }
    p.Verify();
    break;
   case "maps":p.Maps();break;
   case "params":p.Parameters();break;
   case "assets":p.Assets();break;
   case "verify":p.Verify();break;
   default:throw new Exception("Unknown step");
  }
 }
 void Maps(){
  int total=0;
  Check(PartyEnemyEvents.Request(48040758)==45029850&&PartyEnemyEvents.Ready(48040758)==45029871&&PartyEnemyEvents.Position(48040758)==45029892,"3.0.0 extra flags");
  var priorEvents=new HashSet<long>();
  for(uint eid=48040618;eid<48040779;eid++){
   priorEvents.Add(PartyEnemyEvents.Create(eid,1).ID);
   priorEvents.Add(PartyEnemyEvents.Battle(eid).ID);
  }
  priorEvents.UnionWith(CoreEventIds);
  bool IsPriorRosterFlag(uint f)=>f is >=CoreRequest and <=CoreLast||(f>=45029218&&f<45029400)||(f>=45027600&&f<45027948)||(f>=45029850&&f<45029976);
  Check(PartyEnemyEvents.Request(48040750)==45027900&&PartyEnemyEvents.Ready(48040750)==45027908&&PartyEnemyEvents.Position(48040750)==45027916,"New actor flags");
  Check(PartyEnemyEvents.Request(48040700)==45027600&&PartyEnemyEvents.Ready(48040700)==45027650&&PartyEnemyEvents.Position(48040700)==45027700,"New flag range");
  Check(PartyEnemyEvents.Request(48040618)==45029218&&PartyEnemyEvents.Ready(48040618)==45029318&&PartyEnemyEvents.Position(48040618)==45029472,"Network flag range");
  foreach(string file in Directory.GetFiles(src+"/map/mapstudio","*.msb.dcx")){
   var map=MSBE.Read(file);
   var add=Placements.Where(x=>x.Slot>0&&map.Parts.Enemies.Any(e=>e.EntityID==48000000+x.Act*10000)).ToList();
   if(add.Count==0)continue;
   var name=Path.GetFileName(file).Split('.')[0];var events=$"event/{name}.emevd.dcx";
   var script=EMEVD.Read(Path.Combine(src,events));
   var init=script.Events.Single(e=>e.ID==0);int prefix=0;
   // Idempotent cleanup of any prior roster placements/events (slots 618..779)
   map.Parts.Enemies.RemoveAll(e=>e.Name!=null&&e.Name.StartsWith("tower_party_actor_")&&e.EntityID>=48040618&&e.EntityID<=48040779);
   script.Events.RemoveAll(e=>priorEvents.Contains(e.ID));
   init.Instructions.RemoveAll(ins=>
    (ins.Bank==2004&&ins.ID==5&&ins.ArgData.Length>=4&&BitConverter.ToUInt32(ins.ArgData,0) is >=48040618 and <=48040779)
    ||(ins.Bank==2000&&ins.ID==0&&ins.ArgData.Length>=8&&priorEvents.Contains(BitConverter.ToUInt32(ins.ArgData,4)))
    ||(ins.Bank==2003&&ins.ID==66&&ins.ArgData.Length>=8&&IsPriorRosterFlag(BitConverter.ToUInt32(ins.ArgData,4))));
   foreach(var i in script.Events.SelectMany(e=>e.Instructions))for(int k=0;k+4<=i.ArgData.Length;k+=4)
    Check(BitConverter.ToUInt32(i.ArgData,k) is not ((>=45027600 and <45027948) or (>=45029850 and <45029976) or (>=CoreRequest and <=CoreLast)),"Reserved flag used in "+name);
   foreach(var x in add){
    var id=x.Entity;
    Check(!map.Parts.GetEntries().Any(e=>e.EntityID==id),"Occupied entity "+id);
    var part=(MSBE.Part.Enemy)map.Parts.Enemies.First(e=>e.EntityID==48000000+x.Act*10000).DeepCopy();
    part.Name="tower_party_actor_"+id;part.EntityID=id;part.EntityGroupIDs=new uint[8];
    part.ModelName=x.Label;part.InstanceID=map.Parts.Enemies.Where(p=>p.ModelName==x.Label).Select(p=>p.InstanceID).DefaultIfEmpty(-1).Max()+1;
    part.NPCParamID=x.Npc;part.ThinkParamID=x.Ai;part.TalkID=-1;part.ChrActivateCondParamID=0;
    part.BackupEventAnimID=-1;part.WalkRouteName=null;part.PlatoonID=-1;Array.Clear(part.SpEffectSetParamID);
    part.TileLoad=new MSBE.Part.TileLoadConfig{MapID=[255,255,255,255],Unk04=0,Unk0C=-1,Unk10=0,CullingHeightBehavior=-1};
    part.MapStudioLayer=uint.MaxValue;part.Unk1.DisplayGroups=Enumerable.Repeat(uint.MaxValue,8).ToArray();part.Unk1.DrawGroups=Enumerable.Repeat(uint.MaxValue,8).ToArray();
    if(!map.Models.Enemies.Any(m=>m.Name==x.Label))map.Models.Enemies.Add(new MSBE.Model.Enemy{Name=x.Label});
    map.Parts.Enemies.Add(part);
    init.Instructions.Insert(prefix++,new(2004,5,new object[]{id,(byte)0}));
    foreach(uint flag in id==Core?Enumerable.Range((int)CoreRequest,(int)(CoreLast-CoreRequest+1)).Select(i=>(uint)i):new[]{PartyEnemyEvents.Request(id),PartyEnemyEvents.Ready(id)})init.Instructions.Insert(prefix++,new(2003,66,new object[]{(byte)0,flag,(byte)0}));
    foreach(var ev in ActorEvents(x,map,name)){
     Check(!script.Events.Any(e=>e.ID==ev.ID),"Event collision "+ev.ID);
     script.Events.Add(ev);init.Instructions.Insert(prefix++,new(2000,0,new object[]{0,(uint)ev.ID,0u}));
    }
    total++;
   }
   PartyModels.Prepare(map);
   map.Write(Dest($"map/mapstudio/{name}.msb.dcx"));script.Write(Dest(events));
  }
  var mimic=Placements.FirstOrDefault(x=>x.Model==8510);
  var evMapDst=Path.Combine(dst,"map/mapstudio/m45_01_00_00.msb.dcx");
  var evMapSrc=File.Exists(evMapDst)?evMapDst:Path.Combine(src,"map/mapstudio/m45_01_00_00.msb.dcx");
  if(mimic!=null&&File.Exists(evMapSrc)){
   var evMap=MSBE.Read(evMapSrc);
   var evScriptPath="event/m45_01_00_00.emevd.dcx";
   var evScriptDst=Path.Combine(dst,evScriptPath);
   var evScriptSrc=File.Exists(evScriptDst)?evScriptDst:Path.Combine(src,evScriptPath);
   var evScript=EMEVD.Read(evScriptSrc);
   var evInit=evScript.Events.Single(e=>e.ID==0);
   // Idempotent cleanup of prior mimic entity/events/flags
   evMap.Parts.Enemies.RemoveAll(e=>e.EntityID==MimicEntity);
   evScript.Events.RemoveAll(e=>e.ID is MimicCreateId or MimicBattleId);
   evInit.Instructions.RemoveAll(ins=>
    (ins.Bank==2004&&ins.ID==5&&ins.ArgData.Length>=4&&BitConverter.ToUInt32(ins.ArgData,0)==MimicEntity)
    ||(ins.Bank==2000&&ins.ID==0&&ins.ArgData.Length>=8&&BitConverter.ToUInt32(ins.ArgData,4) is (uint)MimicCreateId or (uint)MimicBattleId)
    ||(ins.Bank==2003&&ins.ID==66&&ins.ArgData.Length>=8&&BitConverter.ToUInt32(ins.ArgData,4) is >=45023800 and <=45023804));
   foreach(var i in evScript.Events.SelectMany(e=>e.Instructions))for(int k=0;k+4<=i.ArgData.Length;k+=4)
    Check(BitConverter.ToUInt32(i.ArgData,k) is not (>=45023800 and <=45023804),"Reserved mimic flag used in m45_01_00_00");
   Check(!evMap.Parts.GetEntries().Any(e=>e.EntityID==MimicEntity),"Occupied mimic entity "+MimicEntity);
   var part=(MSBE.Part.Enemy)evMap.Parts.Enemies.First(e=>e.EntityID==51010000).DeepCopy();
   part.Name="tower_guard_mimic_51040742";part.EntityID=MimicEntity;part.EntityGroupIDs=new uint[8];
   part.ModelName=mimic.Label;part.InstanceID=evMap.Parts.Enemies.Where(p=>p.ModelName==mimic.Label).Select(p=>p.InstanceID).DefaultIfEmpty(-1).Max()+1;
   part.NPCParamID=mimic.Npc;part.ThinkParamID=mimic.Ai;part.TalkID=-1;part.ChrActivateCondParamID=0;
   part.BackupEventAnimID=-1;part.WalkRouteName=null;part.PlatoonID=-1;Array.Clear(part.SpEffectSetParamID);
   part.TileLoad=new MSBE.Part.TileLoadConfig{MapID=[255,255,255,255],Unk04=0,Unk0C=-1,Unk10=0,CullingHeightBehavior=-1};
   part.MapStudioLayer=uint.MaxValue;part.Unk1.DisplayGroups=Enumerable.Repeat(uint.MaxValue,8).ToArray();part.Unk1.DrawGroups=Enumerable.Repeat(uint.MaxValue,8).ToArray();
   if(!evMap.Models.Enemies.Any(m=>m.Name==mimic.Label))evMap.Models.Enemies.Add(new MSBE.Model.Enemy{Name=mimic.Label});
   evMap.Parts.Enemies.Add(part);
   PartyModels.Prepare(evMap);
   int evPrefix=0;
   evInit.Instructions.Insert(evPrefix++,new(2004,5,new object[]{MimicEntity,(byte)0}));
   evInit.Instructions.Insert(evPrefix++,new(2003,66,new object[]{(byte)0,MimicRequest,(byte)0}));
   evInit.Instructions.Insert(evPrefix++,new(2003,66,new object[]{(byte)0,MimicReady,(byte)0}));
   evInit.Instructions.Insert(evPrefix++,new(2003,66,new object[]{(byte)0,MimicCapFlag,(byte)1}));
   foreach(var ev in new[]{MimicCreateEvent(),MimicBattleEvent()}){
    Check(!evScript.Events.Any(e=>e.ID==ev.ID),"Mimic event collision "+ev.ID);
    evScript.Events.Add(ev);evInit.Instructions.Insert(evPrefix++,new(2000,0,new object[]{0,(uint)ev.ID,0u}));
   }
   evMap.Write(Dest("map/mapstudio/m45_01_00_00.msb.dcx"));evScript.Write(Dest(evScriptPath));
   Console.WriteLine($"Wrote co-op mimic guard {MimicEntity} ({mimic.Label}) to m45_01_00_00");
  }
  var manifestPath=Path.Combine(src,"arenas-resources.txt");
  if(File.Exists(manifestPath)){
   var updated=new List<string>();
   foreach(var line in File.ReadAllLines(manifestPath)){
    var parts=line.Split('|');
    if(parts.Length!=3){updated.Add(line);continue;}
    var rel=parts[0];
    var filePath=File.Exists(Path.Combine(dst,rel))?Path.Combine(dst,rel):Path.Combine(src,rel);
    if(!File.Exists(filePath)){updated.Add(line);continue;}
    var bytes=File.ReadAllBytes(filePath);
    ulong h=14695981039346656037UL;
    foreach(byte b in bytes)h=(h^b)*1099511628211UL;
    updated.Add($"{rel}|{bytes.Length}|{h:x16}");
   }
   File.WriteAllLines(Dest("arenas-resources.txt"),updated,new UTF8Encoding(false));
  }
  Console.WriteLine($"Wrote {total} actors");
 }
 void Verify(){
  var count=new Dictionary<int,int>();
  foreach(var file in Directory.GetFiles(dst+"/map/mapstudio","*.msb.dcx")){
   var map=MSBE.Read(file);PartyModels.Verify(map);
   Check(!map.Parts.Enemies.Any(e=>e.ModelName is "c9301" or "c9711"),"Standalone emitter "+file);
   var script=EMEVD.Read(dst+"/event/"+Path.GetFileName(file).Replace(".msb.",".emevd."));
   var init=script.Events.Single(e=>e.ID==0).Instructions.Where(i=>i.Bank==2000&&i.ID==0).ToLookup(i=>BitConverter.ToUInt32(i.ArgData,4));
   var events=script.Events.ToLookup(e=>e.ID);
   foreach(var x in Placements.Where(x=>x.Slot>0&&map.Parts.Enemies.Any(e=>e.EntityID==48000000+x.Act*10000))){
    var p=map.Parts.Enemies.Single(e=>e.EntityID==x.Entity);
    Check(p.ModelName==x.Label&&p.ThinkParamID==x.Ai&&p.NPCParamID==x.Npc,"Placement "+x.Name);
    foreach(var ev in ActorEvents(x,map,Path.GetFileName(file).Split('.')[0])){
     var actual=events[ev.ID].Single();
     Check(init[(uint)ev.ID].Count()==1&&actual.Instructions.Count==ev.Instructions.Count&&actual.Instructions.Zip(ev.Instructions).All(pair=>pair.First.Bank==pair.Second.Bank&&pair.First.ID==pair.Second.ID&&pair.First.ArgData.SequenceEqual(pair.Second.ArgData)),"Event "+ev.ID);
    }
    count[x.Npc]=count.GetValueOrDefault(x.Npc)+1;
   }
  }
  var tables=new Tables(dst,defs);var npc=tables.Get("NpcParam");var think=tables.Get("NpcThinkParam");
  var modelSource=actors.Select(x=>x.Pack).Distinct().ToDictionary(pack=>pack,pack=>new Tables(donors[pack],defs,true).IDs("ChrModelParam"));
  var models=tables.IDs("ChrModelParam");var attacks=tables.IDs("AtkParam_Npc");attacks.UnionWith(tables.IDs("AtkParam_Pc"));
  var bullets=tables.IDs("Bullet");var effects=tables.IDs("SpEffectParam");
  var behavior=tables.Get("BehaviorParam").Rows.Values.ToLookup(r=>r.ID%100000000/1000);
  var nativeAI=new Tables(src,defs).Get("NpcThinkParam").Rows.Values;
  var goals=nativeAI.Select(r=>N(r,"battleGoalID")).ToHashSet();
  var logic=nativeAI.Select(r=>N(r,"logicId")).ToHashSet();
  int active=0,inactive=0;
  foreach(var asset in File.ReadLines(dst+"/roster-files.txt"))Check(new FileInfo(Path.Combine(dst,asset)).Length>0,"Empty asset "+asset);
  foreach(var x in Placements){
   Check(count.GetValueOrDefault(x.Npc)==(x.Slot==0?0:5+x.Act),"Map count "+x.Name);
   Check(N(npc[x.Npc],"hp")==x.Hp&&N(think[x.Ai],"battleGoalID")>1,"NPC/AI "+x.Name);
   Check(!modelSource[x.Pack].Contains(x.Src)||models.Contains(x.Model),"Missing model param "+x.Label);
   int goal=N(think[x.Ai],"battleGoalID"),brain=N(think[x.Ai],"logicId");
   Check(goals.Contains(goal)||File.Exists($"{dst}/script/{goal:D6}_battle.luabnd.dcx"),"Missing battle script "+goal);
   Check(logic.Contains(brain)||File.Exists($"{dst}/script/{brain:D6}_logic.luabnd.dcx"),"Missing logic script "+brain);
   var rows=behavior[N(npc[x.Npc],"behaviorVariationId")];
   int usable=0;
   foreach(var r in rows){
    int id=N(r,"refId"),kind=N(r,"refType");
    if(id<=0){inactive++;continue;}
    Check((kind switch{0=>attacks,1=>bullets,2=>effects,_=>throw new Exception("Behavior kind")}).Contains(id),"Unresolved behavior "+r.ID);
    if(kind is 0 or 1)usable++;
   }
   Check(x.Entity==Core||usable>0,"No damaging actions "+x.Name);active+=usable;
   if(x.Model is 9300 or 9710){
    var (animation,anchor,judge)=x.Model==9300?(3005,1,799):(3007,7,300);
    var file=BND4.Read($"{dst}/chr/{x.Label}.anibnd.dcx").Files.Single(f=>f.Name.EndsWith(".tae"));
    var shot=TAE.Read(file.Bytes).Animations.Single(a=>a.ID==animation).Events.Single(e=>e.Type==2).GetParameterBytes(false);
    Check(BitConverter.ToInt32(shot)==anchor&&BitConverter.ToInt32(shot,8)==judge&&
     rows.Any(r=>N(r,"behaviorJudgeId")==judge&&N(r,"refType")==1&&N(r,"refId")>0&&bullets.Contains(N(r,"refId"))),"Emitter "+x.Label);
   }
   if(x.Model is 5252 or 5253 or 3365 or 5835 or 1410 or 9401 or 7110 or 7111){
    var kind=x.Model==9401?1:0;
    var refs=rows.Where(r=>N(r,"refType")==kind&&N(r,"refId")>0).Select(r=>N(r,"behaviorJudgeId")).ToHashSet();
    var timelines=BND4.Read($"{dst}/chr/{x.Label}.anibnd.dcx").Files.Where(f=>f.Name.EndsWith(".tae"));
    var required=timelines.SelectMany(f=>TAE.Read(f.Bytes).Animations)
      .Where(a=>a.ID%1000000 is >=3000 and <5000).SelectMany(a=>a.Events)
      .Where(e=>e.Type==kind+1).Select(e=>BitConverter.ToInt32(e.GetParameterBytes(false),8)).ToHashSet();
    Check(required.Count!=0&&required.IsSubsetOf(refs),"Unresolved attack animations "+x.Name);
   }
   foreach(var f in new[]{"chr/"+x.Label+".chrbnd.dcx","chr/"+x.Label+".anibnd.dcx","chr/"+x.Label+".behbnd.dcx","action/script/"+x.Label+".hks"})
      Check(File.Exists(dst+"/"+f)&&new FileInfo(dst+"/"+f).Length>0,"Missing "+f);
  }
  Console.WriteLine($"Resolved attack / bullet actions: {active}; unused or missing references: {inactive}");
  Console.WriteLine($"Verified {actors.Length} actors, {count.Values.Sum()} placements, {count.Values.Sum()*2+count.GetValueOrDefault(987002151)*(CoreEventIds.Length-2)} events");
  var verifyMimic=Placements.FirstOrDefault(x=>x.Model==8510);
  var verifyEventMap=Path.Combine(dst,"map/mapstudio/m45_01_00_00.msb.dcx");
  if(verifyMimic!=null&&File.Exists(verifyEventMap)){
   var evMap=MSBE.Read(verifyEventMap);PartyModels.Verify(evMap);
   var p=evMap.Parts.Enemies.Single(e=>e.EntityID==MimicEntity);
   Check(p.ModelName==verifyMimic.Label&&p.NPCParamID==verifyMimic.Npc&&p.ThinkParamID==verifyMimic.Ai,"Mimic placement mismatch");
   var evScript=EMEVD.Read(Path.Combine(dst,"event/m45_01_00_00.emevd.dcx"));
   var evInit=evScript.Events.Single(e=>e.ID==0).Instructions.Where(i=>i.Bank==2000&&i.ID==0).ToLookup(i=>BitConverter.ToUInt32(i.ArgData,4));
   var evLookup=evScript.Events.ToLookup(e=>e.ID);
   foreach(var ev in new[]{MimicCreateEvent(),MimicBattleEvent()}){
    var actual=evLookup[ev.ID].Single();
    Check(evInit[(uint)ev.ID].Count()==1&&actual.Instructions.Count==ev.Instructions.Count&&actual.Instructions.Zip(ev.Instructions).All(pair=>pair.First.Bank==pair.Second.Bank&&pair.First.ID==pair.Second.ID&&pair.First.ArgData.SequenceEqual(pair.Second.ArgData)),"Mimic event "+ev.ID);
   }
   Console.WriteLine($"Verified co-op mimic guard {MimicEntity} ({verifyMimic.Label}) in m45_01_00_00");
  }
 }
}
