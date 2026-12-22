using SoulsFormats;
using SoulsFormats.Cryptography;

var (input,output,defs)=(args[0],args[1],args[2]);
if(Path.GetFullPath(input)==Path.GetFullPath(output)) throw new ArgumentException("Separate output required");
Directory.CreateDirectory(output);
if(args.Length==5 && args[3]=="legendary"){
 Legendary.Apply(input,output,defs,args[4]);return;
}
if(args.Length==4 && args[3] is "icons" or "charm-icons" or "all-icons" or "melee-icons"){
 Parallel.ForEach(new[]{"hi","low"},res=>Blade.Menu(input,output,defs,res,args[3]=="charm-icons",args[3]=="all-icons",args[3]=="melee-icons"));return;
}
if(args.Length==4 && args[3] is "models" or "melee-models"){
 bool batch=args[3]=="melee-models";
 for(int i=0;i<(batch?Melee.Items.Length:3);i++)Blade.Model(input,output,defs,i,batch);
 return;
}
var reg=RegulationDecryptor.DecryptERRegulation(input+"/regulation.bin");
BinderFile Entry(BND4 archive,string name)=>archive.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==name);
var tables=new Dictionary<string,(string def,PARAM data)>();
PARAM Load(BND4 archive,string name,string def){
 var p=PARAM.Read(Entry(archive,name).Bytes);
 p.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(defs,def+".xml")));
 return p;
}
PARAM Open(string name,string def){
 var p=Load(reg,name,def);tables.Add(name,(def,p));return p;
}
int Get(PARAM.Row row,string name)=>Convert.ToInt32(row[name].Value);
void Set(PARAM.Row row,string key,object value)=>row[key].Value=Convert.ChangeType(value,row[key].Value.GetType());
PARAM.Row Add(PARAM p,PARAM.Row source,int id){
 if(p.Rows.Any(r=>r.ID==id))throw new InvalidDataException($"ID in use: {id}");
 var r=new PARAM.Row(source){ID=id,Name="Starblade trial "+id};
 p.Rows.Add(r);return r;
}
var weapons=Open("EquipParamWeapon","EquipParamWeapon");
var actions=Open("BehaviorParam_PC","BehaviorParam");
var bullets=Open("Bullet","BulletParam");
var attacks=Open("AtkParam_Pc","AtkParam");
var prototypes=new[]{
 (id:7990000,zh:"泰拉刃",tw:"泰拉刃",en:"Terra Blade",tip:"重攻击发出能贯穿敌人的宽幅剑气。",hant:"重攻擊發出能貫穿敵人的寬幅劍氣。",help:"Heavy attacks launch a wide piercing wave."),
 (id:7980000,zh:"星怒",tw:"星怒",en:"Starfury",tip:"重攻击抛出三颗星弹，沿弧线落向前方。",hant:"重攻擊拋出三顆星彈，沿弧線落向前方。",help:"Heavy attacks send three stars arcing down ahead of you."),
 (id:7970000,zh:"波涌之刃",tw:"波湧之刃",en:"Influx Waver",tip:"重攻击连续射出三道带有追踪能力的剑气。",hant:"重攻擊連續射出三道帶有追蹤能力的劍氣。",help:"Heavy attacks release three homing waves in succession.")
};
bool charms=args.Length==4&&args[3]=="charms";
bool batchMelee=args.Length==4&&args[3]=="melee";
if(batchMelee){
 Melee.Patch(weapons,Open("SpEffectParam","SpEffect"),actions,bullets,attacks);
 prototypes=Melee.Items.Select((m,i)=>(m.Id,m.Zh,m.Tw,m.En,m.Desc,m.Trad,m.Help)).ToArray();
}else if(charms){
 var ranged=bullets.Rows.Select(r=>Get(r,"atkId_Bullet")).ToHashSet();
 var melee=actions.Rows.Where(r=>r.ID is >=100000000 and <200000000 && Get(r,"refType")==0)
  .Select(r=>Get(r,"refId")).Where(id=>id>0&&!ranged.Contains(id)).Distinct().Order();
 File.WriteAllLines(Path.Combine(output,"melee.txt"),melee.Select(id=>id.ToString()));
 Charms.Patch(Open("EquipParamAccessory","EquipParamAccessory"),Open("SpEffectParam","SpEffect"),actions,bullets,attacks);
}else{
var source=weapons.Rows.Single(x=>x.ID==7070000);
var variants=actions.Rows.Where(x=>x.ID%100000000/1000==707).ToArray();
if(Get(source,"behaviorVariationId")!=707 || variants.Length!=28)throw new Exception("Unsupported base");
for(int i=0;i<prototypes.Length;i++){
 var spec=prototypes[i];int group=spec.id/10000;
 if(weapons.Rows.Any(r=>r.ID/10000==group || Get(r,"behaviorVariationId")==group) ||
    actions.Rows.Any(r=>r.ID%100000000/1000==group))throw new Exception("Variant already in use");
 var w=Add(weapons,source,spec.id);
 if(weapons.Rows.Any(r=>Get(r,"equipModelId")==9978-i||Get(r,"iconId")==49371+i))throw new Exception("Model or icon conflict");
 Set(w,"equipModelId",9978-i); Set(w,"iconId",49371+i);
 Set(w,"behaviorVariationId",group);
 Set(w,"sortId",Get(source,"sortId")+i+1);
 Set(w,"sellValue",0);
 foreach(var c in w.Cells.Where(c=>c.Def.InternalName.StartsWith("originEquipWep")&&Convert.ToInt32(c.Value)==source.ID))Set(w,c.Def.InternalName,spec.id);
 int count=0;
 foreach(var entry in variants){
  var move=Add(actions,entry,entry.ID+(group-707)*1000);
  Set(move,"variationId",group);
  int refId=Get(entry,"refId");
  if(Get(entry,"refType")!=1 || refId<2525 || refId>2536)continue;
  int k=i*20+refId-2525;
  var shot=Add(bullets,bullets.Rows.Single(b=>b.ID==refId),9700700+k);
  var atk=Add(attacks,attacks.Rows.Single(a=>a.ID==Get(shot,"atkId_Bullet")),9799000+k);
  Set(move,"refId",shot.ID);Set(shot,"atkId_Bullet",atk.ID);
  Set(atk,"atkMagCorrection",new[]{135,80,72}[i]);
  void B(string name,object val)=>Set(shot,name,val);
  foreach(string key in new[]{"initVellocity","minVellocity","maxVellocity"})B(key,new[]{36,16,27}[i]);
  B("life",new[]{0.48f,1.65f,0.64f}[i]);B("hitRadius",new[]{0.78f,0.46f,0.34f}[i]);
  if(i==0){B("isPenetrateChr",1);B("dmgHitRecordLifeTime",1f);}
  if(i==1){
   B("numShoot",3);B("shootAngle",-9);B("shootAngleInterval",9);B("shootAngleXZ",43);
   B("gravityInRange",26);B("gravityOutRange",26);B("sfxId_Bullet",450355);
  }
  if(i==2){
   B("numShoot",3);B("shootInterval",0.11f);B("homingAngle",5);
   B("homingBeginDist",1);B("isEnableAutoHoming",1);
  }
  count++;
 }
 if(count!=12)throw new Exception("Heavy attack routes missing");
 Console.WriteLine($"{spec.en} {w.ID} variant={group} shots={count}");
}
}
foreach(var (name,table) in tables){
 var p=table.data;
 if(p.Rows.Count>65535 || p.Rows.Select(r=>r.ID).Distinct().Count()!=p.Rows.Count)throw new Exception(name);
 p.Rows.Sort((l,r)=>l.ID.CompareTo(r.ID));
 Entry(reg,name).Bytes=p.Write();
}
RegulationDecryptor.EncryptERRegulation(output+"/regulation.bin",reg);
var check=RegulationDecryptor.DecryptERRegulation(output+"/regulation.bin");
foreach(var (name,table) in tables){
 var reread=Load(check,name,table.def);
 if(!reread.Rows.Select(r=>r.ID).SequenceEqual(table.data.Rows.Select(r=>r.ID)))throw new Exception(name);
 foreach(var original in table.data.Rows.Where(x=>x.Name?.StartsWith("Starblade trial ")==true)){
  var actual=reread.Rows.Single(x=>x.ID==original.ID);
   foreach(var (a,b) in actual.Cells.Zip(original.Cells))
    if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(a.Value,b.Value))throw new Exception(name+" "+a.Def.InternalName);
 }
 Console.WriteLine($"Checked {name}: {reread.Rows.Count} rows");
}
foreach(var lang in new[]{"zhocn","zhotw","engus"}){
 var rel="/msg/"+lang+"/item_dlc02.msgbnd.dcx";
 var b=BND4.Read(input+rel);
 if(charms)Charms.Messages(b,lang);else foreach(var key in new[]{11,21,25}){
  var f=b.Files.Single(f=>f.ID==key);var text=FMG.Read(f.Bytes);
  foreach(var spec in prototypes){
   if(text.Entries.Any(e=>e.ID==spec.id))throw new Exception("FMG conflict");
   var label=lang switch{"zhocn"=>spec.zh,"zhotw"=>spec.tw,_=>spec.en};
   var desc=lang switch{"zhocn"=>spec.tip,"zhotw"=>spec.hant,_=>spec.help};
   text.Entries.Add(new FMG.Entry(spec.id,key==11?label:desc));
  }
  text.Entries.Sort((l,r)=>l.ID.CompareTo(r.ID));f.Bytes=text.Write();
 }
 Directory.CreateDirectory(Path.GetDirectoryName(output+rel));b.Write(output+rel);
 var after=BND4.Read(output+rel);
 if(charms)Charms.Messages(after,lang,true);else foreach(var key in new[]{11,21,25})if(FMG.Read(after.Files.Single(f=>f.ID==key).Bytes).Entries.Count(e=>prototypes.Any(p=>p.id==e.ID))!=prototypes.Length)throw new Exception(lang);
 Console.WriteLine($"Verified {lang}");
}
