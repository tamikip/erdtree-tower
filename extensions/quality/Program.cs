using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Reflection;
string pack=args[0],dir=pack+"/scene-assets",defs=args[1];
List<string> ReadLinesOrEmbedded(string name){
 string path=dir+"/"+name;
 if(File.Exists(path))return File.ReadAllLines(path).ToList();
 using var s=Assembly.GetExecutingAssembly().GetManifestResourceStream(name);
 if(s==null)return new List<string>();
 using var r=new StreamReader(s);
 var lines=new List<string>();
 while(r.ReadLine() is string line)lines.Add(line);
 return lines;
}
var reg=RegulationDecryptor.DecryptERRegulation(dir+"/regulation.bin");
var file=reg.Files.Single(f=>Path.GetFileName(f.Name)=="EquipParamWeapon.param");
var weapons=PARAM.Read(file.Bytes);
weapons.ApplyParamdef(PARAMDEF.XmlDeserialize(defs+"/EquipParamWeapon.xml"));
var by=weapons.Rows.ToDictionary(r=>r.ID);
var kinds=File.ReadLines(dir+"/weapon-types.tsv").Where(l=>!string.IsNullOrWhiteSpace(l)).Select(l=>l.Split('\t')).ToDictionary(p=>int.Parse(p[0]),p=>int.Parse(p[1]));
var details=File.ReadLines(dir+"/reward-details.tsv").Where(l=>!string.IsNullOrWhiteSpace(l)).Select(l=>l.Split('\t')).ToDictionary(p=>int.Parse(p[0]));
var added=File.ReadLines(pack+"/changes.tsv").Where(l=>l.StartsWith("weapon|")).Select(l=>int.Parse(l.Split('|')[1])).Distinct().Order().ToArray();
var eligible=added.Where(id=>by.ContainsKey(id)&&details.ContainsKey(id)&&kinds.TryGetValue(id,out int wt)&&wt is not (81 or 83 or 85 or 86)).ToArray();
var groups=by.Keys.ToLookup(i=>i/10000*10000);
int I(PARAM.Row r,string k)=>Convert.ToInt32(r[k].Value);
if(args.Length==2){
 Console.WriteLine($"rows={by.Count} max={by.Keys.Max()} weapons={eligible.Length} family={eligible.Sum(i=>groups[i].Count())} extra space={65535-by.Count-4*eligible.Length}");
 Console.WriteLine(string.Join(" ",eligible.GroupBy(i=>groups[i].Count()).Select(g=>$"{g.Key}x{g.Count()}")));
 foreach(var id in new[]{19980000,160000000,160030000,1000000,2580000,9560000}){
 if(!by.TryGetValue(id,out var row))continue;
 Console.WriteLine($"{id}: "+string.Join(" ",new[]{"wepType","iconId","rarity","originEquipWep","originEquipWep1","originEquipWep16","swordArtsParamId","gemMountType","behaviorVariationId","residentSpEffectId"}.Select(k=>$"{k}={I(row,k)}")));
 }
 foreach(var f in BND4.Read(dir+"/msg/zhocn/item_dlc02.msgbnd.dcx").Files.Where(f=>f.ID is 11 or 21 or 25 or 310 or 311 or 312)){
 var entries=FMG.Read(f.Bytes).Entries;
 Console.WriteLine($"{f.ID}: "+string.Join(" ",entries.Where(r=>r.ID is 160030000 or 19980000).Select(r=>$"{r.ID}={r.Text?.Substring(0,Math.Min(80,r.Text.Length))}")));
 }
 var variants=ReadLinesOrEmbedded("affix-v2-catalog.txt").Where(l=>l.StartsWith("weapon|")).Select(l=>l.Split('|')).ToLookup(p=>int.Parse(p[2]));
 if(eligible.Any(i=>variants[i].Count()<4))throw new Exception($"Missing quality for {eligible.Count(i=>variants[i].Count()<4)} weapons");
 return;
}
var dst=args[2];
Directory.CreateDirectory(dst);
if(Path.GetFullPath(dst)==Path.GetFullPath(dir))throw new Exception("Use a staging directory");
string[] quality={"普通","稀有","史诗","传说"};
var colors=File.ReadLines(dir+"/equipment-colors.txt").Select(l=>l.Split('|')[1]).ToArray();
var current=ReadLinesOrEmbedded("affix-v2-catalog.txt").Where(l=>l.StartsWith("weapon|")).Select(l=>int.Parse(l.Split('|')[2])).ToHashSet();
var pending=eligible.Where(id=>!current.Contains(id)).ToArray();
if(pending.Length==0){Console.WriteLine($"{Path.GetFileName(pack)} already has quality variants for all {eligible.Length} weapons");return;}
var created=new List<(int id,int origin,int tier,int slots)>();
var output=new Dictionary<string,List<string>>();
void Add(string name,string text){
 if(!output.TryGetValue(name,out var lines))output[name]=lines=ReadLinesOrEmbedded(name);
 lines.Add(text);
}
void Set(PARAM.Row r,string k,double value)=>r[k].Value=Convert.ChangeType(value,r[k].Value.GetType());
string[] damage={"Physics","Magic","Fire","Thunder","Dark"};
string[] stat={"correctStrength","correctAgility","correctMagic","correctFaith","correctLuck"};
string[] resident={"residentSpEffectId","residentSpEffectId1","residentSpEffectId2"};
var validEffects=PARAM.Read(reg.Files.Single(f=>Path.GetFileName(f.Name)=="SpEffectParam.param").Bytes).Rows.Select(r=>r.ID).ToHashSet();
var ice=File.Exists(dir+"/weapon-instance-ice.tsv")?File.ReadLines(dir+"/weapon-instance-ice.tsv").Where(l=>!string.IsNullOrWhiteSpace(l)).Select(int.Parse).ToHashSet():new HashSet<int>();
int ordinal=0;
while(by.Keys.Any(k=>k>=200000000+ordinal*10000))ordinal=(by.Keys.Where(k=>k>=200000000).Max()-200000000)/10000+1;
int profiles = by.Count + 8 * pending.Length <= 65000 ? 2 : 1;
foreach(var origin in pending){
 var src=by[origin];var d=details[origin];
 if(I(src,"throwAtkRate")>=100)Set(src,"throwAtkRate",Math.Clamp(I(src,"throwAtkRate")-100,0,45));
 if(origin%10000!=0||d.Length!=7||!File.Exists($"{dir}/reward-icons/{d[1]}.rgba"))throw new Exception("Bad reward "+origin);
 for(int profile=0;profile<profiles;profile++)for(int tier=0;tier<4;tier++){
 int id=200000000+ordinal++*10000;
 if(groups[id].Any()||id>=0x10000000)throw new Exception("Reserved ID occupied "+id);
 var r=new PARAM.Row(src){ID=id};
 Set(r,"rarity",tier);
 foreach(var cell in r.Cells.Where(c=>c.Def.InternalName.StartsWith("originEquipWep") && Convert.ToInt32(c.Value)>=0))cell.Value=id;
 foreach(string type in damage){
 string k="attackBase"+type;
 Set(r,k,Math.Clamp(Math.Round(I(src,k)*(1+tier*0.08)),0,65535));
 }
 foreach(string k in stat)Set(r,k,Convert.ToDouble(src[k].Value)*(1+tier*0.06));
 var free=resident.Where(k=>I(src,k)<=0).Take(Math.Max(1,tier)).ToArray();
 var effects=Enumerable.Range(0,free.Length).Select(j=>9850000+((origin/10000+j*7+profile*3)%21)*10+tier).ToArray();
 for(int j=0;j<effects.Length;j++){
 if(!validEffects.Contains(effects[j]))throw new Exception("Missing passive "+effects[j]);
 Set(r,free[j],effects[j]);
 }
 weapons.Rows.Add(r);
 created.Add((id,origin,tier,free.Length));
 string title=quality[tier]+"·"+d[2];
 var marker="补正组合：原版";
 var info=marker+string.Concat(effects.Select(_=>"\\n随机附加词条"));
 string more=string.IsNullOrWhiteSpace(d[4])?info:d[4]+"\\n\\n"+info;
 Add("affix-v2-catalog.txt",$"weapon|{id}|{origin}|{tier}|{title}|{profile}");
 Add("affix-v2-audit.tsv",$"{id}\t{origin}\tweapon\t{tier}\t{profile}\t0\t0\t0\t{string.Join(',',effects)}");
 Add("affix-v2-rarities.tsv",$"{id}\t{tier}");
 Add("affix-v2-details.tsv",string.Join('\t',id,d[1],title,info,more,marker,d[6]));
 if(ice.Contains(origin))Add("weapon-instance-ice.tsv",id.ToString());
 }
}
if(created.Count==0||weapons.Rows.Count>65535)throw new Exception("Invalid weapon row count: "+weapons.Rows.Count);
weapons.Rows.Sort((x,y)=>x.ID.CompareTo(y.ID));
file.Bytes=weapons.Write();
RegulationDecryptor.EncryptERRegulation(dst+"/regulation.bin",reg);
var checkReg=RegulationDecryptor.DecryptERRegulation(dst+"/regulation.bin");
var check=PARAM.Read(checkReg.Files.Single(f=>Path.GetFileName(f.Name)=="EquipParamWeapon.param").Bytes);
check.ApplyParamdef(PARAMDEF.XmlDeserialize(defs+"/EquipParamWeapon.xml"));
var after=check.Rows.ToDictionary(r=>r.ID);
if(after.Count!=by.Count+created.Count)throw new Exception("Incomplete table");
foreach(var (id,origin,tier,slots) in created){
 var row=after[id];
 if(I(row,"rarity")!=tier||I(row,"originEquipWep1")>=0&&I(row,"originEquipWep1")!=id)throw new Exception("Bad tier or upgrade "+id);
 foreach(var k in new[]{"swordArtsParamId","behaviorVariationId","equipModelId","reinforceTypeId","iconId","gemMountType","spEffectBehaviorId0","spEffectBehaviorId1","spEffectBehaviorId2"})
 if(I(row,k)!=I(by[origin],k))throw new Exception("Unexpected change "+k+" "+id);
 foreach(var k in resident)if(I(by[origin],k)>0&&I(row,k)!=I(by[origin],k))throw new Exception("Lost passive "+origin);
}
foreach(string lang in new[]{"zhocn","zhotw","engus"}){
 var rel="/msg/"+lang+"/item_dlc02.msgbnd.dcx";
 var b=BND4.Read(dir+rel);
 var labels=lang=="engus"?new[]{"Common","Rare","Epic","Legendary"}:lang=="zhotw"?new[]{"普通","稀有","史詩","傳說"}:quality;
 foreach(int f in new[]{11,21,25}){
 var part=b.Files.Single(a=>a.ID==f);
 var fm=FMG.Read(part.Bytes);
 var texts=fm.Entries.GroupBy(e=>e.ID).ToDictionary(g=>g.Key,g=>g.First().Text);
 foreach(var (id,origin,tier,count) in created){
 if(texts.ContainsKey(id))throw new Exception("FMG collision "+id);
 string original=texts.GetValueOrDefault(origin)??"";
 if(f==11&&string.IsNullOrWhiteSpace(original))original=details[origin][2];
 string note=lang switch{"engus"=>$"Scaling: Original\nRandom affixes: {count}","zhotw"=>$"補正組合：原版\n隨機附加詞條 ×{count}",_=>$"补正组合：原版\n随机附加词条 ×{count}"};
 string text=f==11?labels[tier]+(lang=="engus"?" · ":"·")+original:note;
 text=$"<font color=\"#{colors[tier]}\">{text}</font>";
 if(f!=11&&original.Length>0)text+="\n\n"+original;
 fm.Entries.Add(new FMG.Entry(id,text));
 }
 fm.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));part.Bytes=fm.Write();
 }
 Directory.CreateDirectory(Path.GetDirectoryName(dst+rel)!);b.Write(dst+rel);
 foreach(var part in BND4.Read(dst+rel).Files.Where(e=>e.ID is 11 or 21 or 25)){
 var read=FMG.Read(part.Bytes).Entries.Where(e=>!string.IsNullOrWhiteSpace(e.Text)).Select(e=>e.ID).ToHashSet();
 if(created.Any(v=>!read.Contains(v.id)))throw new Exception("FMG readback "+lang);
 }
}
foreach(var (fileName,lines) in output)File.WriteAllLines(dst+"/"+fileName,lines);
Console.WriteLine($"{Path.GetFileName(pack)} weapons={eligible.Length} tiers={created.Count} total={after.Count} slots0={created.Count(v=>v.slots==0)}");
