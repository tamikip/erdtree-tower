using SoulsFormats;
using System.Text.RegularExpressions;
using System.Xml.Linq;
using System.Text;
using SoulsFormats.Cryptography;
if(args[0]=="atlas"){Atlas.Build(args[1],args[3]);return;}
string pack=args[0],source=args[1],game=args[2],dst=args[3],defs=args[4];
var regs=new[]{game,source,dst}.Select(root=>RegulationDecryptor.DecryptERRegulation(root+"/regulation.bin")).ToArray();
BinderFile FileOf(BND4 b,string n)=>b.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==n);
var tables="EquipParamWeapon EquipParamProtector EquipParamAccessory EquipParamGoods Magic EquipParamGem SwordArtsParam SpEffectParam SpEffectVfxParam SpEffectSetParam Bullet BulletCreateLimitParam AtkParam_Pc BehaviorParam_PC ReinforceParamWeapon ReinforceParamProtector EquipMtrlSetParam WepAbsorpPosParam AttackElementCorrectParam ThrowParam ResistCorrectParam NpcThinkParam".Split();
if(args.Length==6){
foreach(string n in tables){
 var p=regs.Select(b=>PARAM.Read(FileOf(b,n).Bytes)).ToArray();
 var old=p[0].Rows.Select(r=>r.ID).ToHashSet();
 var added=p[1].Rows.Select(r=>r.ID).Except(old).ToHashSet();
 var overlap=p[2].Rows.Select(r=>r.ID).Where(added.Contains).ToList();
 Console.WriteLine($"{n} {p[2].Rows.Count}+{added.Count} ({overlap.Count}) {string.Join(",",overlap.Take(10))}");
}
return;
}
var languages=new[]{"zhocn","zhotw","engus"};
var msg=new Dictionary<(string,int,int),string>();
foreach(var lang in languages){
 string dir=source+"/msg/"+lang;
 if(!Directory.Exists(dir))continue;
 foreach(string path in Directory.GetFiles(dir,"item*.dcx").OrderBy(f=>f)){
 foreach(var f in BND4.Read(path).Files.Where(f=>f.Name.EndsWith(".fmg")))
 foreach(var row in FMG.Read(f.Bytes).Entries)
 if(!string.IsNullOrWhiteSpace(row.Text))msg[(lang,f.ID,row.ID)]=row.Text;
 }
}
int Dlc(int f)=>f switch{11=>310,21=>311,25=>312,12=>313,22=>314,26=>315,13=>316,23=>317,27=>318,10=>319,20=>320,24=>321,35=>322,36=>323,37=>324,42=>331,43=>332,44=>333,_=>-1};
var chinese=new Dictionary<(int,int),string>();
string Text(int f,int id,string lang="zhocn") {
 if(lang=="zhocn" && chinese.TryGetValue((f,id),out var translated))return translated;
 foreach(var code in new[]{lang,"zhocn","engus"})
 foreach(int key in new[]{f,Dlc(f)})
 if(msg.TryGetValue((code,key,id),out var v))return v.Replace("\r","").Replace("\n","\\n").Replace('\t',' ').Replace('|',' ').Trim();
 return "";
}
int Get(PARAM.Row row,string key)=>Convert.ToInt32(row[key].Value);
var names=new Dictionary<string,string>{{"Magic","MagicParam"},{"Bullet","BulletParam"},{"SpEffectParam","SpEffect"},{"SpEffectVfxParam","SpEffectVfx"},{"AtkParam_Pc","AtkParam"},{"BehaviorParam_PC","BehaviorParam"}};
var extra=new Dictionary<string,List<string>>();
void Add(string file,string line){
 if(!extra.TryGetValue(file,out var list))extra[file]=list=new();
 list.Add(line);
}
var icons=new HashSet<int>();
var fmgs=new Dictionary<int,HashSet<int>>();
void Mark(int f,int id){
 if(!fmgs.TryGetValue(f,out var ids))fmgs[f]=ids=new();
 ids.Add(id);
}
var spells=new HashSet<int>();
var checkedIds=new Dictionary<string,HashSet<int>>();
var existing=File.ReadLines(dst+"/reward-details.tsv").Select(l=>int.Parse(l.Split('\t')[0])).ToHashSet();
var parts=new HashSet<int>();
var clashes=new List<string>();
foreach(var name in tables.OrderBy(n=>n=="Magic"?0:1)){
 if(name=="NpcThinkParam")continue;
 var files=regs.Select(b=>FileOf(b,name)).ToArray();
 var p=files.Select(f=>PARAM.Read(f.Bytes)).ToArray();
 var vanilla=p[0].Rows.Select(r=>r.ID).ToHashSet();
 var occupied=p[2].Rows.Select(r=>r.ID).ToHashSet();
 if(name=="SpEffectParam" && pack=="erte")foreach(var row in p[1].Rows.Where(r=>r.ID is 50000500 or 50000501))row.ID+=6000000;
 var add=p[1].Rows.Where(r=>!vanilla.Contains(r.ID)&&!occupied.Contains(r.ID)).ToList();
 if(add.Count==0)continue;
 if(p[1].DetectedSize!=p[2].DetectedSize)throw new Exception(name+" layout mismatch");
 string xml=defs+"/"+names.GetValueOrDefault(name,name)+".xml";
 PARAMDEF def;
 if(File.Exists(xml))def=PARAMDEF.XmlDeserialize(xml);
 else{
 var ep=p[1];
 def=new PARAMDEF{ParamType=ep.ParamType,DataVersion=ep.ParamdefDataVersion,BigEndian=false,Unicode=true,FormatVersion=203,Fields=new()};
 if(ep.DetectedSize%4!=0)throw new Exception("Missing "+xml);
 for(int i=0;i<ep.DetectedSize;i+=4)def.Fields.Add(new PARAMDEF.Field(def,PARAMDEF.DefType.u32,$"u{i}"));
 }
 p[1].ApplyParamdef(def);p[2].ApplyParamdef(def);
 // The tower keeps its own row when both use an ID. Items of the original mod that point there may misbehave.
 var tower=p[2].Rows.GroupBy(r=>r.ID).ToDictionary(g=>g.Key,g=>g.First());
 foreach(var r in p[1].Rows.Where(r=>!vanilla.Contains(r.ID)&&occupied.Contains(r.ID)))
 if(!r.Cells.Zip(tower[r.ID].Cells).All(c=>System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(c.First.Value,c.Second.Value)))clashes.Add($"{name}\t{r.ID}\t{r.Name}");
 var ids=new HashSet<int>();
 foreach(var row in add){
 int id=row.ID;
 if(name=="EquipParamGoods" && (!spells.Contains(id) || Get(row,"goodsType") is not (5 or 16 or 17 or 18)))continue;
 if(name=="EquipParamWeapon" && id%10000!=0 && vanilla.Contains(id/10000*10000))continue;
 if(!ids.Add(id))throw new Exception("Duplicate "+name+" "+id);
 if(name=="Magic")spells.Add(id);
 if(name is "Magic" or "EquipParamWeapon"){
 foreach(string k in name=="Magic"?new[]{"requirementFaith","requirementIntellect","requirementLuck"}:new[]{"properStrength","properAgility","properMagic","properFaith","properLuck"})
 row[k].Value=(byte)0;
 }
 if(name=="EquipParamWeapon"){
  int thr=Get(row,"throwAtkRate");
  if(thr>=100)row["throwAtkRate"].Value=(short)Math.Clamp(thr-100,0,45);
  foreach(string mk in new[]{"spEffectMsgId0","spEffectMsgId1","spEffectMsgId2"}){
   int mid=Get(row,mk);
   if(mid>0)Mark(44,mid);
  }
 }
 if(name=="SpEffectParam" && pack=="erte")foreach(var c in row.Cells)
 if(c.Value is int link && link is 50000500 or 50000501 && (c.Def.InternalName.Contains("Effect",StringComparison.OrdinalIgnoreCase)||c.Def.InternalName.Contains("spEff",StringComparison.OrdinalIgnoreCase)))c.Value=link+6000000;
 if(name=="EquipParamWeapon" || name=="EquipParamProtector")parts.Add(Get(row,"equipModelId"));
 p[2].Rows.Add(new PARAM.Row(row));
 var (f,kind,tag)=name switch{
 "EquipParamWeapon" when id%10000==0=>(11,"weapon",0),
 "EquipParamProtector"=>(12,"armor",0x10000000),
 "EquipParamAccessory"=>(13,"talisman",0x20000000),
 "EquipParamGoods"=>(10,Get(row,"goodsType") is 16 or 18?"incantation":"sorcery",0x40000000),
 "EquipParamGem"=>(35,"ash",0),
 "SwordArtsParam"=>(42,"art",0),
 _=>(0,"",0)};
 if(f==0)continue;
 if(f==11 && Get(row,"wepType")==0)continue;
 var title=Text(f,id);
 if(title.Length==0 || System.Text.RegularExpressions.Regex.IsMatch(title,@"(?i)dummy|test|error|^\?|^%|^<|^-$|^unarmed|测试|占位"))continue;
 int info=f==35?36:f==42?43:f+10,desc=f==35?37:f+14;
 string translatedArt=null;
 if(pack=="erte" && ErteChinese.Entries.TryGetValue((f,id),out var zh)){
   zh.CheckTitle(title);
   chinese[(f,id)]=title=zh.Name;
   if(zh.Info.Length>0)chinese[(info,id)]=zh.Info;
   if(zh.Description.Length>0)chinese[(desc,id)]=zh.Description;
   translatedArt=zh.Art;
 }
 Mark(f,id);Mark(info,id);if(f==42)continue;Mark(desc,id);
 int icon=Get(row,f==12?"iconIdM":"iconId");
 if(pack=="erte" && f==11 && id==42050000 && icon==45295){
    icon=11084;
    p[2].Rows[^1]["iconId"].Value=(ushort)icon;
 }
 icons.Add(icon);
 if(f==12)icons.Add(Get(row,"iconIdF"));
 if(f==35){Add("random-ash-details.tsv",$"{id}\t{title}\t{Text(desc,id)}");continue;}
 if(!existing.Add(tag|id))continue;
 if(f==11)Add("weapon-types.tsv",$"{id}\t{Get(row,"wepType")}");
 int art=f==11?Get(row,"swordArtsParamId"):-1;
 Add("reward-catalog.txt",$"{kind}|{id}|{title}");
 var artText=translatedArt??(art<0?"":Text(42,art)+" "+Text(43,art));
 Add("reward-details.tsv",string.Join("\t",tag|id,2000000+icon,title,Text(info,id),Text(desc,id),"",artText));
 }
 if(ids.Count==0)continue;
 p[2].Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));
 if(p[2].Rows.Count>65535)throw new Exception(name+" row overflow");
 files[2].Bytes=p[2].Write();checkedIds[name]=ids;
 Console.WriteLine($"{name} +{ids.Count}");
}
File.WriteAllLines(dst+"/import-clashes.tsv",clashes);
Console.WriteLine($"Different rows under the same ID, tower kept: {clashes.Count}");
if(pack=="convergence"){
 // 同步法魂对原版 ID 防具新增的专属被动（输出 convergence-armor-passives.tsv 供运行时挂载，不与爬塔 3 随机词条冲突）
 var gProt=PARAM.Read(FileOf(regs[0],"EquipParamProtector").Bytes);
 var cProt=PARAM.Read(FileOf(regs[1],"EquipParamProtector").Bytes);
 var protDef=PARAMDEF.XmlDeserialize(defs+"/EquipParamProtector.xml");
 gProt.ApplyParamdef(protDef);cProt.ApplyParamdef(protDef);
 var gProtMap=gProt.Rows.GroupBy(r=>r.ID).ToDictionary(g=>g.Key,g=>g.First());
 var cProtMap=cProt.Rows.GroupBy(r=>r.ID).ToDictionary(g=>g.Key,g=>g.First());
 var dstSpFile=FileOf(regs[2],"SpEffectParam");
 var dstSp=PARAM.Read(dstSpFile.Bytes);var spDef=PARAMDEF.XmlDeserialize(defs+"/SpEffect.xml");dstSp.ApplyParamdef(spDef);
 var dstSpSet=dstSp.Rows.Select(r=>r.ID).ToHashSet();
 var srcSp=PARAM.Read(FileOf(regs[1],"SpEffectParam").Bytes);srcSp.ApplyParamdef(spDef);
 var srcSpMap=srcSp.Rows.GroupBy(r=>r.ID).ToDictionary(g=>g.Key,g=>g.First());
 var dstVfxFile=FileOf(regs[2],"SpEffectVfxParam");
 var dstVfx=PARAM.Read(dstVfxFile.Bytes);var vfxDef=PARAMDEF.XmlDeserialize(defs+"/SpEffectVfx.xml");dstVfx.ApplyParamdef(vfxDef);
 var dstVfxSet=dstVfx.Rows.Select(r=>r.ID).ToHashSet();
 var srcVfx=PARAM.Read(FileOf(regs[1],"SpEffectVfxParam").Bytes);srcVfx.ApplyParamdef(vfxDef);
 var srcVfxMap=srcVfx.Rows.GroupBy(r=>r.ID).ToDictionary(g=>g.Key,g=>g.First());
 var baseCaps=new Dictionary<(string,int),HashSet<string>>();
 foreach(var lang in new[]{"zhocn","engus"}){
  var pth=dst+"/msg/"+lang+"/item_dlc02.msgbnd.dcx";
  if(!File.Exists(pth))continue;
  foreach(var f in BND4.Read(pth).Files.Where(f=>f.ID is 26 or 315))
   foreach(var r in FMG.Read(f.Bytes).Entries.Where(e=>!string.IsNullOrWhiteSpace(e.Text))){
    var paras=r.Text.Replace("\r","").Split("\n\n",StringSplitOptions.RemoveEmptyEntries).Select(s=>s.Trim()).ToHashSet();
    baseCaps[(lang,r.ID)]=paras;
   }
 }
 string DiffCaption(string lang,int id){
  string raw=msg.GetValueOrDefault((lang,26,id))??msg.GetValueOrDefault((lang,315,id))??"";
  if(string.IsNullOrWhiteSpace(raw))return "";
  var baseSet=baseCaps.GetValueOrDefault((lang,id));
  var paras=raw.Replace("\r","").Split("\n\n",StringSplitOptions.RemoveEmptyEntries).Select(s=>s.Trim()).Where(s=>s.Length>0).ToList();
  var addedParas=baseSet==null?new List<string>():paras.Where(s=>!baseSet.Contains(s)).ToList();
  if(addedParas.Count==0 && paras.Count>=2)addedParas.Add(paras[1]);
  return string.Join("\n",addedParas).Replace("\n","\\n").Replace('\t',' ').Trim();
 }
 var passiveLines=new List<string>();
 bool spDirty=false,vfxDirty=false;
 foreach(var (id,gr) in gProtMap.OrderBy(kv=>kv.Key)){
  if(!cProtMap.TryGetValue(id,out var cr))continue;
  var ge=new[]{"residentSpEffectId","residentSpEffectId2","residentSpEffectId3"}.Select(k=>Get(gr,k)).Where(v=>v>0).ToHashSet();
  var ce=new[]{"residentSpEffectId","residentSpEffectId2","residentSpEffectId3"}.Select(k=>Get(cr,k)).Where(v=>v>0 && !ge.Contains(v)).Distinct().ToArray();
  if(ce.Length==0)continue;
  // Corhyn's robe in 3.0.4.1 references a missing copy of the prophet robe passive.
  if(id==620100 && ce.SequenceEqual(new[]{6062010}) && !srcSpMap.ContainsKey(6062010)
     && srcSpMap.ContainsKey(6062110) && cProtMap.TryGetValue(621100,out var robe)
     && new[]{"residentSpEffectId","residentSpEffectId2","residentSpEffectId3"}.Any(k=>Get(robe,k)==6062110))
   ce[0]=6062110;
  foreach(int spId in ce){
   if(!dstSpSet.Contains(spId) && srcSpMap.TryGetValue(spId,out var spRow)){
    dstSp.Rows.Add(new PARAM.Row(spRow));dstSpSet.Add(spId);spDirty=true;
    foreach(var c in spRow.Cells.Where(x=>x.Def.InternalName.StartsWith("vfxId",StringComparison.OrdinalIgnoreCase))){
     int vid=Convert.ToInt32(c.Value);
     if(vid>0 && !dstVfxSet.Contains(vid) && srcVfxMap.TryGetValue(vid,out var vr)){dstVfx.Rows.Add(new PARAM.Row(vr));dstVfxSet.Add(vid);vfxDirty=true;}
    }
   }
  }
  if(!ce.All(dstSpSet.Contains))throw new InvalidDataException($"Missing armor passive for {id}: {string.Join(",",ce.Where(s=>!dstSpSet.Contains(s)))}");
  passiveLines.Add($"{id}\t{string.Join(",",ce)}\t{DiffCaption("zhocn",id)}\t{DiffCaption("engus",id)}");
 }
 if(spDirty){dstSp.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));dstSpFile.Bytes=dstSp.Write();}
 if(vfxDirty){dstVfx.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));dstVfxFile.Bytes=dstVfx.Write();}
 if(passiveLines.Count>0){
  File.WriteAllLines(dst+"/convergence-armor-passives.tsv",passiveLines,new UTF8Encoding(false));
  Console.WriteLine($"Convergence vanilla armor passives exported: {passiveLines.Count}");
 }
}
if(pack=="convergence")ConvergenceSpells.Repair(regs[1],regs[2],defs,dst,checkedIds,clashes,extra["reward-catalog.txt"]);
RegulationDecryptor.EncryptERRegulation(dst+"/regulation.bin",regs[2]);
var check=RegulationDecryptor.DecryptERRegulation(dst+"/regulation.bin");
foreach(var (name,ids) in checkedIds)
 if(!ids.IsSubsetOf(PARAM.Read(FileOf(check,name).Bytes).Rows.Select(r=>r.ID)))throw new Exception("Readback "+name);
foreach(var lang in languages){
 string path=dst+"/msg/"+lang+"/item_dlc02.msgbnd.dcx";var b=BND4.Read(path);
 foreach(var f in b.Files.Where(f=>fmgs.ContainsKey(f.ID))){
 var fm=FMG.Read(f.Bytes);
 var existingIds=f.ID==44?fm.Entries.Where(r=>!string.IsNullOrWhiteSpace(r.Text)).Select(r=>r.ID).ToHashSet():null;
 foreach(int id in fmgs[f.ID]){
 if(existingIds!=null && existingIds.Contains(id))continue;
 var text=Text(f.ID,id,lang);
 if(text.Length==0)continue;
 fm.Entries.RemoveAll(r=>r.ID==id);fm.Entries.Add(new FMG.Entry(id,text.Replace("\\n","\n")));
 }
 fm.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));f.Bytes=fm.Write();
 }
 b.Write(path);
}
foreach(var (file,list) in extra){
 string targetPath=dst+"/"+file;
 if(!File.Exists(targetPath)){
  using var rs=System.Reflection.Assembly.GetExecutingAssembly().GetManifestResourceStream(file);
  if(rs!=null){using var sr=new StreamReader(rs);File.WriteAllText(targetPath,sr.ReadToEnd());}
  else File.WriteAllText(targetPath,"");
 }
 var existingText=File.ReadAllText(targetPath);
 File.AppendAllText(targetPath,(existingText.Length==0||existingText.EndsWith('\n')?"":"\n")+string.Join("\n",list)+"\n");
}
foreach(var group in extra["reward-catalog.txt"].GroupBy(l=>l.Split('|')[0]))Console.WriteLine(group.Key+" "+group.Count());
void Copy(string path){
 var target=dst+"/"+path;
 Directory.CreateDirectory(Path.GetDirectoryName(target)!);
 File.Copy(source+"/"+path,target,true);
}
foreach(var path in Directory.GetFiles(source+"/parts","*.dcx")){
 var name=Path.GetFileName(path);
 var m=Regex.Match(name,@"^(?:wp|hd|bd|am|lg)_[amf]_(\d+)");
 if(m.Success && parts.Contains(int.Parse(m.Groups[1].Value)) && !File.Exists(dst+"/parts/"+name))Copy("parts/"+name);
}
foreach(var path in Directory.GetFiles(source+"/chr","c0000*.dcx")){
 string rel="chr/"+Path.GetFileName(path);
 if(rel is "chr/c0000.anibnd.dcx" or "chr/c0000_a00_hi.anibnd.dcx" && File.Exists(dst+"/"+rel)){
 var b=BND4.Read(path);var tower=BND4.Read(dst+"/"+rel);
 if(pack=="convergence" && rel=="chr/c0000.anibnd.dcx")HaloScythe.Repair(b);
 foreach(var f in tower.Files){
 var name=Path.GetFileName(f.Name);
 if(name is not ("a00.tae" or "a000_080720.hkx" or "a000_080721.hkx" or "a000_080722.hkx"))continue;
 var donor=b.Files.FirstOrDefault(v=>Path.GetFileName(v.Name)==name);
 if(donor==null){if(b.Files.All(v=>v.ID!=f.ID))b.Files.Add(f);continue;}
 if(name!="a00.tae"){donor.Bytes=f.Bytes;continue;}
 var t=TAE.Read(donor.Bytes);
 foreach(var a in TAE.Read(f.Bytes).Animations.Where(a=>a.ID is 80720 or 80721 or 80722)){
 t.Animations.RemoveAll(v=>v.ID==a.ID);t.Animations.Add(a);
 }
 t.Animations.Sort((x,y)=>x.ID.CompareTo(y.ID));donor.Bytes=t.Write();
 }
 b.Write(dst+"/"+rel);
 }else if(pack=="convergence" && rel=="chr/c0000.anibnd.dcx"){
 var b=BND4.Read(path);
 if(HaloScythe.Repair(b))b.Write(dst+"/"+rel);else Copy(rel);
 }else Copy(rel);
}
foreach(var rel in new[]{"action/eventnameid.txt","action/statenameid.txt","action/variablenameid.txt","action/script/c0000.hks"})Copy(rel);
if(Directory.Exists(source+"/action/script/modules"))
 foreach(var file in Directory.GetFiles(source+"/action/script/modules","*",SearchOption.AllDirectories))
 Copy(Path.GetRelativePath(source,file));
foreach(var path in Directory.GetFiles(source+"/sfx","sfxbnd_commoneffects*.dcx")){
 string rel="sfx/"+Path.GetFileName(path);
 if(!File.Exists(dst+"/"+rel)){Copy(rel);continue;}
 var b=BND4.Read(path);
 var present=b.Files.Select(f=>Path.GetFileName(f.Name)).ToHashSet(StringComparer.OrdinalIgnoreCase);
 var used=b.Files.Select(f=>f.ID).ToHashSet();
 foreach(var f in BND4.Read(dst+"/"+rel).Files.Where(f=>present.Add(Path.GetFileName(f.Name)))){
 while(!used.Add(f.ID))f.ID=checked(f.ID+20000);
 b.Files.Add(f);
 }
 b.Files.Sort((a,b)=>a.ID.CompareTo(b.ID));b.Write(dst+"/"+rel);
}
File.WriteAllLines(dst+"/extension-icons.txt",icons.Select(i=>i.ToString()));
