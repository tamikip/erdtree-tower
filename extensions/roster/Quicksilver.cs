using SoulsFormats;

partial class Roster {
 const uint Core=48040779, CoreRequest=45029985, Ready=45029986, Open=45029987,
  Five=45029988, Party=45029989, Solo=45029990, Broken=45029991, PositionBit=45029992,
  Hold=45029994, CoreLast=Hold;
 static readonly long[] CoreEventIds=[Core,Core+100000,Core+200000,Core+300000,Core+400000,Core+500000];
 int CoreEffect(int id)=>remap.GetValueOrDefault(("convergence","SpEffectParam",id),id);
 void CoreAssets(string dir,HashSet<string> files){
  foreach(var model in new[]{2105,2151}){
   int[] signals=model==2105?[10460,10461,10466]:[10464];
   if(signals.All(id=>CoreEffect(id)==id))continue;
   var rel=$"chr/c{model}.anibnd.dcx";
   var bundle=BND4.Read(Path.Combine(dir,rel));
   var seen=new HashSet<int>();
   foreach(var file in bundle.Files.Where(f=>f.Name.EndsWith(".tae"))){
    var tae=TAE.Read(file.Bytes);
    var changed=false;
    foreach(var e in tae.Animations.SelectMany(a=>a.Events).Where(e=>e.Type is 66 or 67)){
     var data=e.GetParameterBytes(false);
     int id=BitConverter.ToInt32(data);
     if(!signals.Contains(id))continue;
     seen.Add(id);
     if(id==CoreEffect(id))continue;
     BitConverter.TryWriteBytes(data,CoreEffect(id));
     e.SetParameterBytes(false,data,false);changed=true;
    }
    if(changed)file.Bytes=tae.Write();
   }
   Check(seen.SetEquals(signals),"Missing Quicksilver signals "+rel);
   bundle.Write(Dest(rel));files.Add(rel);
  }
  if(CoreEffect(10462)==10462)return;
  const string ai="script/210500_battle.luabnd.dcx";
  var battle=BND4.Read(Path.Combine(dir,ai));
  var lua=battle.Files.Single(f=>f.Name.EndsWith("210500_battle.lua"));
  var text=System.Text.Encoding.Latin1.GetString(lua.Bytes);
  const string key="TARGET_SELF, 10462)";
  Check(text.Split(key).Length==3,"Unexpected Quicksilver reset script");
  lua.Bytes=System.Text.Encoding.Latin1.GetBytes(text.Replace(key,$"TARGET_SELF, {CoreEffect(10462)})"));
  battle.Write(Dest(ai));files.Add(ai);
 }
 IEnumerable<EMEVD.Event> ActorEvents(Actor x,MSBE map,string name){
  if(x.Entity!=Core)return [PartyEnemyEvents.Create(x.Entity,(uint)x.Act),PartyEnemyEvents.Battle(x.Entity)];
  uint host=map.Parts.Enemies.Single(e=>e.ModelName=="c2105"&&e.ThinkParamID==21050000).EntityID;
  uint solo=name=="m45_00_00_00"?45000850u:45020850u;
  var result=new List<EMEVD.Event>();
  EMEVD.Event ev=null;
  void Start(){
   ev=new(CoreEventIds[result.Count],EMEVD.Event.RestBehaviorType.Restart);
   PersonalEvents.Local(ev);result.Add(ev);
  }
  void Add(int bank,int id,params object[] args)=>ev.Instructions.Add(new(bank,id,args));
  void Set(uint flag,bool on)=>Add(2003,66,(byte)0,flag,(byte)(on?1:0));
  void Wait(uint flag,bool on=true,sbyte group=0)=>Add(3,0,group,(byte)(on?1:0),(byte)0,flag);
  void Join(sbyte group)=>Add(0,0,(sbyte)0,(byte)1,group);
  void Restart()=>Add(1000,4,(byte)1);
  void Lock(uint id,bool on)=>Add(2004,50,id,220,(byte)(on?1:0));
  void Play(uint id,int anim,bool loop=false)=>Add(2003,18,id,anim,(byte)(loop?1:0),(byte)0,(byte)0,(sbyte)0,1f);
  Start();
  Set(Ready,false);Set(Five,false);
  Add(2004,1,Core,(byte)0);Add(2004,5,Core,(byte)0);Add(2004,29,Core,(byte)1);
  Wait(CoreRequest);
  Add(2004,35,Core,(byte)1);Add(2004,29,Core,(byte)0);Add(2004,5,Core,(byte)1);
  Add(4,7,(sbyte)-1,Core,(byte)1,(sbyte)0,1f);Wait(CoreRequest,false,-1);Join(-1);
  Add(1003,2,(byte)1,(byte)0,(byte)0,CoreRequest);
  Add(2004,1,Core,(byte)0);Add(2004,12,Core,(byte)1);Add(2004,30,Core,(byte)0);
  Add(2004,34,Core,(byte)1,(byte)0);Add(2011,1,Core,(byte)0);Lock(Core,false);
  for(int i=0;i<4;i++){
   uint region=PartyEnemyEvents.ExtendedRegion(3,(uint)(1+i*3));
   Check(map.Regions.GetEntries().Any(r=>r.EntityID==region),"Missing core landing "+name);
   sbyte group=(sbyte)(i+1);
   for(int bit=0;bit<2;bit++)Wait(PositionBit+(uint)bit,(i&(1<<bit))!=0,group);
   Add(1000,1,(byte)1,(byte)0,group);
   Add(2004,42,Core,(byte)1,region,-1,10000u);
  }
  Play(Core,3001);Set(Ready,true);
  Wait(Open,true,-2);Wait(CoreRequest,false,-2);Join(-2);
  Add(1003,2,(byte)1,(byte)0,(byte)0,CoreRequest);
  Add(2011,1,Core,(byte)1);Lock(Core,true);
  Wait(Open,false,-3);Wait(CoreRequest,false,-3);Join(-3);
  Add(2011,1,Core,(byte)0);Lock(Core,false);Play(Core,3000);
  Wait(CoreRequest,false);Restart();

  Start();Wait(Open);
  for(sbyte group=-1;group>=-5;group--){
   Wait(Open,false,group);Add(3,23,group,Core,20000u,(byte)0);Join(group);
   Add(1003,2,(byte)1,(byte)0,(byte)0,Open);
   if(group!=-5)Add(1001,1,1);
  }
  Set(Five,true);Wait(Open,false);Restart();

  foreach(var (body,mode) in new[]{(host,Party),(solo,Solo)}){
   Start();
   Wait(mode,true,1);
   foreach(int id in new[]{10461,10460})Add(4,5,(sbyte)-1,body,CoreEffect(id),(byte)1,(sbyte)0,1f);
   Add(0,0,(sbyte)1,(byte)1,(sbyte)-1);Join(1);
   Set(Broken,true);Wait(Broken,false);Restart();
   Start();
   Wait(mode,true,1);Wait(Hold,true,1);Join(1);
   Lock(body,false);Add(2004,1,body,(byte)0);Play(body,30000,true);
   Wait(Hold,false,-1);Wait(mode,false,-1);Join(-1);
   Lock(body,true);Add(2004,1,body,(byte)1);
   Add(1003,2,(byte)1,(byte)0,(byte)0,mode);
   Play(body,20020);Add(2004,8,body,CoreEffect(10462));Restart();
  }
  return result;
 }
}
