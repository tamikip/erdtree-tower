using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Xml.Linq;

if(args.Length==3 && args[0] is "check-icons" or "repair-icons"){
 ProfileIcons.Apply(args[1],args[2],args[0]=="repair-icons");
 return;
}
if(args.Length>=4 && args[0] is "profile-check" or "profile-repair"){
 ProfileAssets.Run(args[1],args[2],args[0]=="profile-repair",args[3],args.Skip(4));
 return;
}
if(args.Length is 2 or 3 && args[0] is "erte-enemies" or "erte-enemies-release"){
 ErteEnemies.Apply(args[1],args.ElementAtOrDefault(2)??Environment.GetEnvironmentVariable("TOWER_ERTE_SOURCE"),args[0]=="erte-enemies-release");
 return;
}
if(args.Length==3 && args[0]=="classic-combat"){
 ClassicCombat.Apply(args[1],args[2]);
 return;
}
if(args.Length==2 && args[0]=="repair-erte-roll"){
 ErteRoll.Repair(args[1]);
 return;
}
if(args.Length is 3 or 4 && args[0]=="compact-icons"){
 IconAtlas.Run(args[1],args[2],args.ElementAtOrDefault(3));
 return;
}
if(args.Length>=3 && args[0]=="goals"){
 var dest=args[1];
 var bundle=BND4.Read(args[2]);
 var registry=bundle.Files.Single(f=>f.ID==1000);
 var known=new Dictionary<string,string>();
 var additions=new StringBuilder();
 foreach(var path in args.Skip(2).Distinct()){
  var input=path==args[2]?bundle:BND4.Read(path);
  if(input!=bundle)foreach(var helper in input.Files.Where(f=>f.ID is >=9112 and <=9146 or 9149 or 9151 or 9152)){
   bundle.Files.RemoveAll(f=>f.ID==helper.ID||f.Name==helper.Name);
   bundle.Files.Add(helper);
  }
  var bytes=input.Files.Single(f=>f.ID==1000).Bytes;
  var text=bytes[0]==27?Encoding.UTF8.GetString(bytes,30,checked((int)BitConverter.ToInt64(bytes,22)-1)):Encoding.UTF8.GetString(bytes);
  if(!text.StartsWith("GOAL_")||text.Contains('\0'))throw new InvalidDataException("Invalid AI registry "+path);
  foreach(Match m in Regex.Matches(text,@"(?m)^(GOAL_\w+)\s*=\s*(\d+)")){
   var key=m.Groups[1].Value;var value=m.Groups[2].Value;
   if(known.TryGetValue(key,out var old)){
    if(old!=value)throw new InvalidDataException("Conflicting AI goal "+key);
   }else{
    known.Add(key,value);
    if(path!=args[2])additions.Append($"\n{key} = {value}");
   }
  }
  if(path==args[2])additions.Append(text);
 }
 registry.Bytes=Encoding.UTF8.GetBytes(additions.Append('\n').ToString());
 bundle.Files.Sort((a,b)=>a.ID.CompareTo(b.ID));
 bundle.Write(dest);
 if(!BND4.Read(dest).Files.Single(f=>f.ID==1000).Bytes.SequenceEqual(registry.Bytes))throw new IOException("AI registry readback failed");
 Console.WriteLine($"Verified {known.Count} AI constants");
 return;
}
if(args.Length==3 && args[0]=="hound"){
 HoundAssault.Apply(args[1],args[2]);
 return;
}
if(args.Length==2 && args[0]=="delta-batch"){
 DeltaRestore.RunBatch(args[1]);
 return;
}
string main=args[0], src=args[1], dst=args[2], defs=args[3];
var audit=Path.Combine(dst,"../merge-report.txt");
void Report(string line){Console.WriteLine(line);File.AppendAllText(audit,line+"\n");}
if(args.Length==5){
 Assets.Merge(src,dst,Report);
 if(Path.GetFileName(Path.GetDirectoryName(src))=="convergence"){
  HoundAssault.Apply(src,dst);
  BloodTransit.Apply(src,dst);
  Report("Hound Assault: Convergence startup and isolated follow-up");
 }
 return;
}

const string W="EquipParamWeapon",A="EquipParamProtector",T="EquipParamAccessory",G="EquipParamGoods",M="Magic",S="SpEffectParam",V="SpEffectVfxParam",B="Bullet",H="AtkParam_Pc",R="SwordArtsParam",J="EquipParamGem",P="BehaviorParam_PC";
var tables=new[]{W,A,T,G,M,J,R,S,V,"SpEffectSetParam",B,"BulletCreateLimitParam",H,P,"ReinforceParamWeapon","ReinforceParamProtector","EquipMtrlSetParam","WepAbsorpPosParam","AttackElementCorrectParam","ThrowParam","ResistCorrectParam"};
var regs=new[]{main,src,dst}.Select(dir=>RegulationDecryptor.DecryptERRegulation(dir+"/regulation.bin")).ToArray();
BinderFile Table(BND4 b,string n)=>b.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==n);
var newIds=new Dictionary<string,HashSet<int>>();
var used=new Dictionary<string,HashSet<int>>();
var collisions=new Dictionary<string,HashSet<int>>();
var move=new Dictionary<(string,int),int>();
int Map(string n,int id)=>move.GetValueOrDefault((n,id),id);
foreach(string n in tables){
 var ids=regs.Select(b=>PARAM.Read(Table(b,n).Bytes).Rows.Select(r=>r.ID).Where(id=>n!=W||id<200000000).ToHashSet()).ToArray();
 newIds[n]=ids[1].Except(ids[0]).ToHashSet();
 collisions[n]=newIds[n].Intersect(ids[2]).ToHashSet();
 used[n]=ids[1].Union(ids[2]).ToHashSet();
}
foreach(int group in collisions[W].Select(id=>id/10000).Distinct().Order()){
 int family=group/100;
 int next=Enumerable.Range(family*100,100).Reverse().First(k=>!used[W].Any(i=>i/10000==k));
 foreach(int id in newIds[W].Where(i=>i/10000==group)){
 int to=next*10000+id%10000;move[(W,id)]=to;used[W].Add(to);
 }
}
foreach(int id in collisions[M].Union(collisions[G]).Order()){
 int free=Enumerable.Range(24000,7000).First(k=>!used[M].Contains(k)&&!used[G].Contains(k));
 foreach(var n in new[]{M,G})if(newIds[n].Contains(id)){move[(n,id)]=free;used[n].Add(free);}
}
foreach(string n in new[]{A,T,J,R,S,V,B,H,"WepAbsorpPosParam","BulletCreateLimitParam"}){
 int free=n switch{A=>85000000,T=>59000,J=>1700000,R=>20000,"WepAbsorpPosParam"=>500,"BulletCreateLimitParam"=>120,_=>160000000};
 foreach(var id in collisions[n].Order()){
 while(used[n].Contains(free))free++;
 if(n=="BulletCreateLimitParam"&&free>254)throw new Exception(n);
 move[(n,id)]=free;used[n].Add(free++);
 }
}
var icons=File.ReadAllLines(src+"/extension-icons.txt").Select(int.Parse).ToHashSet();
var taken=new HashSet<int>();
int Icon(XElement el)=>int.TryParse(Regex.Match((string)el.Attribute("name")??"","ItemIcon_(\\d+)").Groups[1].Value,out int id)?id:-1;
XElement Xml(BinderFile f)=>XElement.Parse(Encoding.UTF8.GetString(f.Bytes).Trim('\uFEFF','\0'));
foreach(var file in new[]{src,dst}.SelectMany(d=>new[]{"hi","low"}.Select(r=>d+"/menu/"+r+"/01_common.sblytbnd.dcx")))
 foreach(var f in BND4.Read(file).Files.Where(f=>f.Name.EndsWith(".layout")))taken.UnionWith(Xml(f).Elements().Select(Icon));
int nextIcon=56000;
foreach(int i in icons.Order()){
 var file="/reward-icons/"+(2000000+i)+".rgba";
 if(!File.Exists(dst+file)||File.ReadAllBytes(src+file).SequenceEqual(File.ReadAllBytes(dst+file)))continue;
 while(taken.Contains(nextIcon))nextIcon++;
 if(nextIcon>=65000)throw new Exception("Icon capacity");
 move[("icon",i)]=nextIcon;taken.Add(nextIcon++);
}
var models=new HashSet<int>();
foreach(string file in Directory.GetFiles(src+"/parts","*.dcx")){
 string name=Path.GetFileName(file);
 var m=Regex.Match(name,@"^(wp|hd|bd|am|lg)_[amf]_(\d+)");
 if(m.Success)models.Add(int.Parse(m.Groups[2].Value));
}
foreach(var f in Directory.GetFiles(dst+"/parts","*.dcx")){
 var m=Regex.Match(Path.GetFileName(f),@"^[a-z]+_[amf]_(\d+)");
 if(m.Success)models.Add(int.Parse(m.Groups[1].Value));
}
int nextModel=9600;
foreach(string file in Directory.GetFiles(src+"/parts","*.dcx")){
 string name=Path.GetFileName(file),to=dst+"/parts/"+name;
 if(!File.Exists(to)||File.ReadAllBytes(file).SequenceEqual(File.ReadAllBytes(to)))continue;
 var m=Regex.Match(name,@"^(wp|hd|bd|am|lg)_[amf]_(\d+)");
 if(!m.Success)continue;
 var key=(m.Groups[1].Value=="wp"?"weaponModel":"armorModel",int.Parse(m.Groups[2].Value));
 if(move.ContainsKey(key))continue;
 while(models.Contains(nextModel))nextModel++;
 move[key]=nextModel;models.Add(nextModel++);
}
foreach(var file in Directory.GetFiles(src+"/parts","*.dcx")){
 var name=Path.GetFileName(file);
 name=Regex.Replace(name,@"^(wp|hd|bd|am|lg)_[amf]_(\d+)",m=>m.Value.Replace(m.Groups[2].Value,Map(m.Groups[1].Value=="wp"?"weaponModel":"armorModel",int.Parse(m.Groups[2].Value)).ToString("D4")));
 if(!File.Exists(dst+"/parts/"+name))File.Copy(file,dst+"/parts/"+name);
}
var aliases=new Dictionary<string,string>{{M,"MagicParam"},{B,"BulletParam"},{S,"SpEffect"},{V,"SpEffectVfx"},{H,"AtkParam"},{P,"BehaviorParam"}};
string Ref(int type)=>type switch{0=>H,1=>B,2=>S,_=>""};
string Link(string n,PARAM.Row r,string k){
 if(k.StartsWith("originEquipWep")||k=="refVirtualWepId")return W;
 if(k.StartsWith("originEquipPro"))return A;
 if(k=="swordArtsParamId"||n==R&&k=="textId")return R;
 if(k=="equipModelId")return n==W?"weaponModel":n==A?"armorModel":"";
 if(k is "iconId" or "iconIdM" or "iconIdF" && n is W or A or G or T or J)return "icon";
 if(k=="absorpParamId")return "WepAbsorpPosParam";
 if(k=="replaceMagicId")return M;
 if(n==M&&k.StartsWith("refId"))return Ref(Convert.ToInt32(r["refCategory"+k.Substring(5)].Value));
 if(n==P&&k=="refId")return Ref(Convert.ToInt32(r["refType"].Value));
 if(n==T&&k=="refId")return S;
 if(n==G&&k=="refId_default")return M;
 if(n==B&&k=="atkId_Bullet")return H;
 if(n==B&&k is "HitBulletID" or "intervalCreateBulletId")return B;
 if(n==B&&k=="createLimitGroupId")return "BulletCreateLimitParam";
 if(n==S&&k.StartsWith("vfxId"))return V;
 if(k.Contains("spEffectId",StringComparison.OrdinalIgnoreCase)||k.StartsWith("spEffectBehaviorId"))return S;
 return "";
}

int refs=0;
foreach(string n in tables){
 if(newIds[n].Count==0)continue;
 var incoming=PARAM.Read(Table(regs[1],n).Bytes);
 var target=Table(regs[2],n);var dest=PARAM.Read(target.Bytes);
 string xml=defs+"/"+aliases.GetValueOrDefault(n,n)+".xml";
 PARAMDEF def;
 if(File.Exists(xml))def=PARAMDEF.XmlDeserialize(xml);
 else{
 def=new PARAMDEF{ParamType=incoming.ParamType,DataVersion=incoming.ParamdefDataVersion,BigEndian=false,Unicode=true,FormatVersion=203,Fields=new()};
 if(incoming.DetectedSize%4!=0)throw new Exception(n);
 for(int i=0;i<incoming.DetectedSize;i+=4)def.Fields.Add(new PARAMDEF.Field(def,PARAMDEF.DefType.u32,"u"+i));
 }
 incoming.ApplyParamdef(def);dest.ApplyParamdef(def);
 int kept=0;
 foreach(var r in incoming.Rows.Where(r=>newIds[n].Contains(r.ID))){
 if(collisions[n].Contains(r.ID)&&Map(n,r.ID)==r.ID){kept++;continue;}
 foreach(var c in r.Cells){
 if(c.Value is not (int or short or ushort or byte or sbyte))continue;
 int old=Convert.ToInt32(c.Value);
 if(old<=0)continue;
 var table=Link(n,r,c.Def.InternalName);
 if(table==""||!move.TryGetValue((table,old),out int replacement))continue;
 c.Value=Convert.ChangeType(replacement,c.Value.GetType());refs++;
 }
 r.ID=Map(n,r.ID);dest.Rows.Add(new PARAM.Row(r));
 }
 dest.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));
 if(n==M && Path.GetFileName(Path.GetDirectoryName(src))=="convergence")BloodTransit.Route(dest);
 if(dest.Rows.Count>65535 || dest.Rows.Select(r=>r.ID).Distinct().Count()!=dest.Rows.Count)throw new Exception("Invalid "+n);
 target.Bytes=dest.Write();
 if(kept!=0)Report($"{n}: priority retained for {kept} shared rows");
}
Report($"Remaps {move.Count}, references {refs}");
File.AppendAllLines(dst+"/../remaps.tsv",move.Select(x=>$"{Path.GetFileName(Path.GetDirectoryName(src))}\t{x.Key.Item1}\t{x.Key.Item2}\t{x.Value}"));
RegulationDecryptor.EncryptERRegulation(dst+"/regulation.bin",regs[2]);
var check=RegulationDecryptor.DecryptERRegulation(dst+"/regulation.bin");
foreach(string n in tables){
 var actual=PARAM.Read(Table(check,n).Bytes).Rows.Select(r=>r.ID).ToHashSet();
 if(!newIds[n].All(id=>actual.Contains(Map(n,id))))throw new Exception(n+" readback");
}
string Category(int value)=>value switch{0=>W,1=>A,2=>T,4=>G,_=>""};
string Fmg(int f)=>f switch{11 or 21 or 25=>W,12 or 22 or 26=>A,13 or 23 or 27=>T,10 or 20 or 24=>G,35 or 36 or 37=>J,42 or 43=>R,_=>""};
foreach(string lang in new[]{"zhocn","zhotw","engus"}){
 var path="/msg/"+lang+"/item_dlc02.msgbnd.dcx";var output=BND4.Read(dst+path);var donor=BND4.Read(src+path);
 foreach(var file in output.Files){
 if(file.ID==44){
  var fm44=FMG.Read(file.Bytes);
  var have44=fm44.Entries.Where(e=>!string.IsNullOrWhiteSpace(e.Text)).Select(e=>e.ID).ToHashSet();
  var donor44=donor.Files.FirstOrDefault(f=>f.ID==44);
  if(donor44!=null){
   bool changed44=false;
   foreach(var row in FMG.Read(donor44.Bytes).Entries.Where(r=>!string.IsNullOrWhiteSpace(r.Text)&&!have44.Contains(r.ID))){
    fm44.Entries.RemoveAll(e=>e.ID==row.ID);fm44.Entries.Add(new FMG.Entry(row.ID,row.Text));have44.Add(row.ID);changed44=true;
   }
   if(changed44){fm44.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));file.Bytes=fm44.Write();}
  }
  continue;
 }
 string table=Fmg(file.ID);if(table=="")continue;
 var fm=FMG.Read(file.Bytes);
 var added=FMG.Read(donor.Files.Single(f=>f.ID==file.ID).Bytes).Entries.Where(r=>newIds[table].Contains(r.ID)&&!string.IsNullOrWhiteSpace(r.Text)).ToList();
 var replace=added.Select(r=>Map(table,r.ID)).ToHashSet();
 fm.Entries.RemoveAll(e=>replace.Contains(e.ID));
 foreach(var row in added)fm.Entries.Add(new FMG.Entry(Map(table,row.ID),row.Text));
 fm.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));file.Bytes=fm.Write();
 }
 output.Write(dst+path);
}
var delta=new List<string>();
var expected=new HashSet<int>();
foreach(string line in File.ReadLines(src+"/../changes.tsv")){
 var v=line.Split('|');int id=int.Parse(v[1]);
 var (table,tag)=v[0] switch{"weapon"=>(W,0),"armor"=>(A,1),"talisman"=>(T,2),"sorcery" or "incantation"=>(G,4),_=>throw new Exception(line)};
 if(!newIds[table].Contains(id))throw new Exception("Missing donor row "+line);
 expected.Add(id|(tag<<28));v[1]=Map(table,id).ToString();delta.Add(string.Join("|",v));
}
File.AppendAllLines(dst+"/../changes.tsv",delta);
File.AppendAllLines(dst+"/reward-catalog.txt",delta);
string[] ReadTableOrEmbedded(string folder,string file){
 string p=folder+"/"+file;
 if(File.Exists(p))return File.ReadAllLines(p);
 using var s=System.Reflection.Assembly.GetExecutingAssembly().GetManifestResourceStream(file);
 if(s==null)return Array.Empty<string>();
 using var r=new StreamReader(s);
 return r.ReadToEnd().Split(new[]{'\r','\n'},StringSplitOptions.RemoveEmptyEntries);
}
foreach(string file in new[]{"reward-details.tsv","weapon-types.tsv","random-ash-details.tsv"}){
 if(!File.Exists(dst+"/"+file)){
  var seeded=ReadTableOrEmbedded(dst,file);
  File.WriteAllLines(dst+"/"+file,seeded);
 }
 var existing=ReadTableOrEmbedded(dst,file).Where(l=>l.Length>0).Select(l=>int.Parse(l.Split('\t')[0])).ToHashSet();
 var lines=new List<string>();
 foreach(var line in ReadTableOrEmbedded(src,file).Where(l=>l.Length>0)){
 var v=line.Split('\t');int raw=int.Parse(v[0]),id=raw&0xfffffff;
 var table=file=="random-ash-details.tsv"?J:Category(raw>>28);
 if(table==""||!newIds[table].Contains(id))continue;
 if(file=="reward-details.tsv"&&!expected.Contains(raw))continue;
 var next=Map(table,id)|(raw&unchecked((int)0xf0000000));
 if(!existing.Add(next))throw new Exception(file+" duplicate "+next);
 v[0]=next.ToString();
 if(file=="reward-details.tsv"){
 int icon=int.Parse(v[1]);int destIcon=icon>=2000000?2000000+Map("icon",icon-2000000):icon;
 var to=dst+"/reward-icons/"+destIcon+".rgba";
 if(!File.Exists(to))File.Copy(src+"/reward-icons/"+icon+".rgba",to);
 v[1]=destIcon.ToString();
 }
 lines.Add(string.Join("\t",v));
 }
 if(file=="reward-details.tsv"&&lines.Count!=delta.Count)throw new Exception("Missing details");
 File.AppendAllLines(dst+"/"+file,lines);
}
if(File.Exists(src+"/convergence-spell-remaps.tsv")){
 var spellMap=File.ReadLines(src+"/convergence-spell-remaps.tsv").Select(l=>l.Split('\t'))
  .Select(v=>$"{v[0]}\t{v[1]}\t{Map(v[0],int.Parse(v[2]))}").ToList();
 foreach(int effect in new[]{1506004,5832})
  if(Map(S,effect)!=effect)spellMap.Add($"{S}\t{effect}\t{Map(S,effect)}");
 File.WriteAllLines(dst+"/convergence-spell-remaps.tsv",spellMap);
}
if(File.Exists(src+"/convergence-armor-passives.tsv")){
 var mapped=new List<string>();
 foreach(var line in File.ReadLines(src+"/convergence-armor-passives.tsv").Where(l=>!string.IsNullOrWhiteSpace(l))){
  var p=line.Split('\t');
  if(p.Length<2)continue;
  p[1]=string.Join(",",p[1].Split(',').Select(s=>Map(S,int.Parse(s)).ToString()));
  mapped.Add(string.Join("\t",p));
 }
 File.WriteAllLines(dst+"/convergence-armor-passives.tsv",mapped,new UTF8Encoding(false));
}
File.WriteAllLines(dst+"/merge-icons.tsv",icons.Select(i=>$"{i}\t{Map("icon",i)}"));
Report($"Added {delta.Count} rewards");
