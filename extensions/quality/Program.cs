using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Reflection;
string pack=args[0],dir=pack+"/scene-assets",defs=args[1];
if(args.Length==5 && args[3]=="deathblight"){
 DeathblightAssets.Patch(dir,args[2],defs,args[4]);
 return;
}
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
bool MatchesTier(string[] p,int tier)=>int.Parse(p[3])==tier&&(p.Length<6||p[5]=="0")
 && by.TryGetValue(int.Parse(p[1]),out var row)&&I(row,"rarity")==tier;
var variants=ReadLinesOrEmbedded("affix-v2-catalog.txt").Where(l=>l.StartsWith("weapon|")).Select(l=>l.Split('|')).ToLookup(p=>int.Parse(p[2]));
var prices=new Dictionary<int,int>();
string[] resident={"residentSpEffectId","residentSpEffectId1","residentSpEffectId2"};
var passives=new List<(int id,string field,int original)>();
var audit=ReadLinesOrEmbedded("affix-v2-audit.tsv").Skip(1).Select(l=>l.Split('\t'))
 .Where(p=>p.Length>=9 && p[2]=="weapon" && int.Parse(p[0])>=200000000)
 .ToDictionary(p=>int.Parse(p[0]),p=>(origin:int.Parse(p[1]),effects:p[8].Split(',',StringSplitOptions.RemoveEmptyEntries).Select(int.Parse).ToArray()));
foreach(int origin in eligible){
 foreach(int basis in variants[origin].Select(p=>int.Parse(p[1])).Prepend(origin)){
  if(!by.TryGetValue(basis,out var root))continue;
  int price=WeaponSaleAssets.Price(I(root,"rarity"));
  if(basis>=200000000 && basis!=origin && (!audit.TryGetValue(basis,out var spec)||spec.origin!=origin))
   throw new Exception($"Missing weapon affix specification {basis}");
  foreach(int id in groups[basis]){
   var row=by[id];
   int old=I(row,"sellValue");
   if(old>0 && old!=price && I(row,"wepType") is not (81 or 83 or 85 or 86))prices[id]=price;
   if(basis==origin || !audit.TryGetValue(basis,out var roll))continue;
   // The audit sets roll count. Only undo the converter's old placeholder effects.
   foreach(var field in resident){
    int value=I(row,field),original=I(by[origin],field);
    if(original<=0 && value is >=9850000 and <9850210 && roll.effects.Contains(value))
     passives.Add((id,field,original));
   }
  }
 }
}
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
 int missing=eligible.Count(i=>!Enumerable.Range(0,4).All(t=>variants[i].Any(p=>MatchesTier(p,t))));
 if(missing>0)throw new Exception($"Missing quality for {missing} weapons");
 if(prices.Count>0)throw new Exception($"Incorrect sale prices for {prices.Count} weapon rows, first ID {prices.Keys.First()}");
 if(passives.Count>0)throw new Exception($"Static weapon affixes in {passives.Count} slots, first ID {passives[0].id}");
 return;
}
var packName=Path.GetFileName(Path.TrimEndingDirectorySeparator(pack));
var profileName=packName.Split(".partial-",2,StringSplitOptions.None)[0];
bool erte=profileName.Split('-').Contains("erte");
// Combined profiles already exceed the legacy trim threshold before any missing tiers are added.
int MaxSafeWeaponRows = !erte ? 59250 : profileName=="erte" ? 62064 : 65000;
bool repair = args.Length >= 3 && args[2] == "--repair";
bool trim = repair && weapons.Rows.Count > MaxSafeWeaponRows;
var dst = repair ? Path.Combine(pack, ".quality-repair") : args[2];
if(Path.GetFullPath(dst)==Path.GetFullPath(dir))throw new Exception("Use a staging directory");
foreach(var (id,price) in prices)Set(by[id],"sellValue",price);
foreach(var (id,field,original) in passives)Set(by[id],field,original);
void WriteRegulation(){
 file.Bytes=weapons.Write();
 RegulationDecryptor.EncryptERRegulation(dst+"/regulation.bin",reg);
}
void FinishExistingRows(){
 if(prices.Count==0 && passives.Count==0)return;
 Directory.CreateDirectory(dst);
 WriteRegulation();
 var readback=RegulationDecryptor.DecryptERRegulation(dst+"/regulation.bin");
 if(!file.Bytes.SequenceEqual(readback.Files.Single(f=>f.Name==file.Name).Bytes))throw new Exception("Weapon parameter readback mismatch");
 if(repair)File.Move(dst+"/regulation.bin",dir+"/regulation.bin",true);
 Console.WriteLine($"{packName} updated sale prices={prices.Count} removed static affixes={passives.Count}");
}
if (!repair && args.Length == 4 && args[3] == "--existing-only") {
 FinishExistingRows();
 return;
}
if (repair && !trim && !erte) {
 Console.WriteLine($"OK: {weapons.Rows.Count} <= {MaxSafeWeaponRows}");
 FinishExistingRows();
 return;
}
var removeIds = new HashSet<int>();
if (trim && erte) throw new Exception($"ERTE weapon rows exceed {MaxSafeWeaponRows}; refusing to remove existing IDs");
if (trim) {
 var addedSet = added.ToHashSet();
 foreach (var line in ReadLinesOrEmbedded("affix-v2-catalog.txt")) {
  if (!line.StartsWith("weapon|")) continue;
  var p = line.Split('|');
  if (p.Length >= 3 && int.TryParse(p[1], out int vid) && int.TryParse(p[2], out int orig) && vid >= 200000000 && addedSet.Contains(orig))
   removeIds.Add(vid);
 }
 if (weapons.Rows.Count - removeIds.Count > MaxSafeWeaponRows) {
  foreach (var row in weapons.Rows.Where(r => r.ID >= 200000000 && !removeIds.Contains(r.ID)).OrderByDescending(r => r.ID)) {
   removeIds.Add(row.ID);
   if (weapons.Rows.Count - removeIds.Count <= MaxSafeWeaponRows) break;
  }
 }
 if (removeIds.Count == 0) {
  Console.WriteLine($"OK: {Path.GetFileName(pack)} has no removable >=200M variant rows ({weapons.Rows.Count})");
  FinishExistingRows();
  return;
 }
 weapons.Rows.RemoveAll(r => removeIds.Contains(r.ID));
 by = weapons.Rows.ToDictionary(r => r.ID);
 groups = by.Keys.ToLookup(i => i / 10000 * 10000);
 Console.WriteLine($"Repairing {Path.GetFileName(pack)}: stripped {removeIds.Count} old variant rows -> base={by.Count}");
}
if (repair && Directory.Exists(dst)) Directory.Delete(dst, true);
string[] quality={"普通","稀有","史诗","传说"};
var colors=File.ReadLines(dir+"/equipment-colors.txt").Select(l=>l.Split('|')[1]).ToArray();
var removeIdStrings = removeIds.Select(i => i.ToString()).ToHashSet();
List<string> ReadBaseLines(string name) {
 var lines = ReadLinesOrEmbedded(name);
 if (!repair || removeIdStrings.Count == 0) return lines;
 int col = name == "affix-v2-catalog.txt" ? 1 : 0;
 char sep = name == "affix-v2-catalog.txt" ? '|' : '\t';
 return lines.Where(l => {
  if (string.IsNullOrWhiteSpace(l)) return false;
  var cols = l.Split(sep);
  return cols.Length <= col || !removeIdStrings.Contains(cols[col]);
 }).ToList();
}
var current=trim ? ReadBaseLines("affix-v2-catalog.txt").Where(l=>l.StartsWith("weapon|")).Select(l=>l.Split('|')).ToLookup(p=>int.Parse(p[2])) : variants;
bool HasTier(int id,int tier)=>current[id].Any(p=>MatchesTier(p,tier));
var pending=eligible.Where(id=>erte ? Enumerable.Range(0,4).Any(t=>!HasTier(id,t)) : !current.Contains(id)).ToArray();
const string diversions="/action/script/modules/convergence/Diversions.hks";
const string markerLine="    -- Tower quality forms";
bool convergence=packName=="convergence"||packName.StartsWith("convergence.partial-",StringComparison.Ordinal);
var script=convergence && !repair && File.Exists(dir+diversions) ? File.ReadAllText(dir+diversions) : "";
bool addForms=script.Length>0 && !script.Contains(markerLine);
if(!trim && pending.Length==0 && !addForms){
 Console.WriteLine($"{packName} already has quality variants for all {eligible.Length} weapons");
 FinishExistingRows();
 return;
}
Directory.CreateDirectory(dst);
var created=new List<(int id,int origin,int tier,int slots)>();
var output=new Dictionary<string,List<string>>();
void Add(string name,string text){
 if(!output.TryGetValue(name,out var lines))output[name]=lines=ReadBaseLines(name);
 lines.Add(text);
}
if (repair) {
 foreach (var name in new[] { "affix-v2-catalog.txt", "affix-v2-audit.tsv", "affix-v2-rarities.tsv", "affix-v2-details.tsv" })
  output[name] = ReadBaseLines(name);
 if (File.Exists(dir + "/weapon-instance-ice.tsv"))
  output["weapon-instance-ice.tsv"] = ReadBaseLines("weapon-instance-ice.tsv");
}
void Set(PARAM.Row r,string k,double value)=>r[k].Value=Convert.ChangeType(value,r[k].Value.GetType());
var validEffects=PARAM.Read(reg.Files.Single(f=>Path.GetFileName(f.Name)=="SpEffectParam.param").Bytes).Rows.Select(r=>r.ID).ToHashSet();
var ice=File.Exists(dir+"/weapon-instance-ice.tsv")?File.ReadLines(dir+"/weapon-instance-ice.tsv").Where(l=>!string.IsNullOrWhiteSpace(l)).Select(int.Parse).ToHashSet():new HashSet<int>();
int ordinal=0;
while(by.Keys.Any(k=>k>=200000000+ordinal*10000))ordinal=(by.Keys.Where(k=>k>=200000000).Max()-200000000)/10000+1;
int budget = Math.Max(0, MaxSafeWeaponRows - by.Count);
if(erte && pending.Sum(id=>Enumerable.Range(0,4).Count(t=>!HasTier(id,t)))>budget)
 throw new Exception($"ERTE quality variants exceed the {MaxSafeWeaponRows} row budget");
if (!erte && !repair && budget < 4) {
 Console.WriteLine($"{Path.GetFileName(pack)} weapon row budget reached ({by.Count}/{MaxSafeWeaponRows}); keeping base weapon rows for {pending.Length} pending weapons");
 FinishExistingRows();
 return;
}
int profiles = (!erte && 8 * pending.Length <= budget && by.Count + 8 * pending.Length <= 59000) ? 2 : 1;
if (!erte && budget < 4) {
 pending = Array.Empty<int>();
} else if (!erte && 4 * pending.Length > budget) {
 int origPending = pending.Length;
 pending = pending.Take(budget / 4).ToArray();
 Console.WriteLine($"Capped quality variants to {pending.Length}/{origPending} weapons to stay within engine param limit ({MaxSafeWeaponRows} rows)");
}
PARAM.Row QualityRow(PARAM.Row src,int id,int tier)=>QualityVariant.Build(src,id,tier,WeaponSaleAssets.Price(tier));
foreach(var origin in pending){
 var src=by[origin];var d=details[origin];
 if(I(src,"throwAtkRate")>=100)Set(src,"throwAtkRate",Math.Clamp(I(src,"throwAtkRate")-100,0,45));
 if(origin%10000!=0||d.Length!=7||!File.Exists($"{dir}/reward-icons/{d[1]}.rgba"))throw new Exception("Bad reward "+origin);
 for(int profile=0;profile<profiles;profile++)for(int tier=0;tier<4;tier++){
 if(erte && HasTier(origin,tier))continue;
 int id=200000000+ordinal++*10000;
 if(groups[id].Any()||id>=0x10000000)throw new Exception("Reserved ID occupied "+id);
 var r=QualityRow(src,id,tier);
 int slots=Math.Min(resident.Count(k=>I(src,k)<=0),Math.Max(1,tier));
 var effects=Enumerable.Range(0,slots).Select(j=>9850000+((origin/10000+j*7+profile*3)%21)*10+tier).ToArray();
 foreach(int effect in effects)if(!validEffects.Contains(effect))throw new Exception("Missing passive "+effect);
 weapons.Rows.Add(r);
 created.Add((id,origin,tier,slots));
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
var forms=new Dictionary<int,(int parent,int source)>();
if(addForms){
 const string init="function InitializeTrickWeapons()";
 if(!script.Contains(init))throw new Exception("Missing trick weapon initializer");
 var nl=script.Contains("\r\n")?"\r\n":"\n";
 var calls=new List<string>{markerLine};
 var rows=weapons.Rows.ToDictionary(r=>r.ID);
 foreach(var origin in new[]{10200000,11190000}){
  int[] offsets=origin==10200000 ? [0,5000] : [0,1000,2000,3000];
  var parents=current[origin].Select(p=>int.Parse(p[1])).Concat(created.Where(v=>v.origin==origin).Select(v=>v.id)).Distinct();
  foreach(int parent in parents){
   var baseRow=rows[parent];
   for(int i=0;i<offsets.Length;i++){
    int offset=offsets[i], next=offsets[(i+1)%offsets.Length];
    int trigger=origin==10200000 ? 4000210+i : 4000051;
    string cooldown=origin==10200000 ? "DKTwinblade_Cooldown" : "PerfumerMace_Cooldown";
    if(!script.Contains($"TrickWeaponHandler({trigger}, {origin+offset}, {origin+next}, {cooldown})"))
     throw new Exception("Unexpected trick weapon script "+origin);
    calls.Add($"    TrickWeaponHandler({trigger}, {parent+offset}, {parent+next}, {cooldown})");
    if(offset==0)continue;
    int id=parent+offset, source=origin+offset;
    if(rows.ContainsKey(id))throw new Exception("Form ID occupied "+id);
    var form=QualityRow(by[source],id,I(baseRow,"rarity"));
    foreach(var k in resident){
     if(I(form,k)>0 && I(form,k)!=I(baseRow,k))throw new Exception("Form passive conflict "+source);
     form[k].Value=baseRow[k].Value;
    }
    forms.Add(id,(parent,source));
    weapons.Rows.Add(form);
   }
  }
 }
 if(forms.Count>0){
  Directory.CreateDirectory(Path.GetDirectoryName(dst+diversions)!);
  var encoding=new System.Text.UTF8Encoding(File.ReadAllBytes(dir+diversions).AsSpan().StartsWith(System.Text.Encoding.UTF8.Preamble));
  File.WriteAllText(dst+diversions,script.Replace(init,init+nl+string.Join(nl,calls)),encoding);
 }
}
if(!repair && created.Count==0 && forms.Count==0){FinishExistingRows();return;}
if (weapons.Rows.Count > MaxSafeWeaponRows)
 throw new Exception("Invalid weapon row count: " + weapons.Rows.Count);
weapons.Rows.Sort((x,y)=>x.ID.CompareTo(y.ID));
WriteRegulation();
var checkReg=RegulationDecryptor.DecryptERRegulation(dst+"/regulation.bin");
var check=PARAM.Read(checkReg.Files.Single(f=>Path.GetFileName(f.Name)=="EquipParamWeapon.param").Bytes);
check.ApplyParamdef(PARAMDEF.XmlDeserialize(defs+"/EquipParamWeapon.xml"));
var after=check.Rows.ToDictionary(r=>r.ID);
if(after.Count!=by.Count+created.Count+forms.Count)throw new Exception("Incomplete table");
foreach(var (id,origin,tier,slots) in created){
 var row=after[id];
 if(I(row,"sellValue")!=WeaponSaleAssets.Price(tier))throw new Exception("Bad weapon sale price "+id);
 if(I(row,"rarity")!=tier||I(row,"originEquipWep1")>=0&&I(row,"originEquipWep1")!=id)throw new Exception("Bad tier or upgrade "+id);
 foreach(var k in new[]{"swordArtsParamId","behaviorVariationId","equipModelId","reinforceTypeId","iconId","gemMountType","spEffectBehaviorId0","spEffectBehaviorId1","spEffectBehaviorId2"})
 if(I(row,k)!=I(by[origin],k))throw new Exception("Unexpected change "+k+" "+id);
 foreach(var k in resident)if(I(row,k)!=I(by[origin],k))throw new Exception("Changed intrinsic passive "+origin);
}
foreach(var (id,(parent,source)) in forms){
 foreach(var k in resident.Append("rarity").Append("sellValue"))
  if(I(after[id],k)!=I(after[parent],k))throw new Exception("Form quality mismatch "+id);
 foreach(var k in new[]{"swordArtsParamId","behaviorVariationId","equipModelId","reinforceTypeId","wepType"})
  if(I(after[id],k)!=I(by[source],k))throw new Exception("Form behavior mismatch "+id);
}
foreach(string lang in new[]{"zhocn","zhotw","engus"}){
 var rel="/msg/"+lang+"/item_dlc02.msgbnd.dcx";
 var b=BND4.Read(dir+rel);
 var labels=lang=="engus"?new[]{"Common","Rare","Epic","Legendary"}:lang=="zhotw"?new[]{"普通","稀有","史詩","傳說"}:quality;
 foreach(int f in new[]{11,21,25}){
 var part=b.Files.Single(a=>a.ID==f);
 var fm=FMG.Read(part.Bytes);
 if (repair && removeIds.Count > 0) fm.Entries.RemoveAll(e => removeIds.Contains(e.ID));
 var texts=fm.Entries.GroupBy(e=>e.ID).ToDictionary(g=>g.Key,g=>g.First().Text);
 foreach(var (id,origin,tier,count) in created){
 if(texts.ContainsKey(id))throw new Exception("FMG collision "+id);
 string original=texts.GetValueOrDefault(origin)??"";
 if(f==11&&string.IsNullOrWhiteSpace(original))original=details[origin][2];
 string note=lang switch{"engus"=>$"Scaling: Original\nRandom affixes: {count}","zhotw"=>$"補正組合：原版\n隨機附加詞條 ×{count}",_=>$"补正组合：原版\n随机附加词条 ×{count}"};
 string text=f==11?labels[tier]+(lang=="engus"?" · ":"·")+original:note;
 text=$"<font color=\"#{colors[tier]}\">{text}</font>";
 if(f!=11&&original.Length>0)text+="\n\n"+original;
 texts.Add(id,text);
 fm.Entries.Add(new FMG.Entry(id,text));
 }
 foreach(var (id,form) in forms){
 if(texts.ContainsKey(id))throw new Exception("Form FMG collision "+id);
 fm.Entries.Add(new FMG.Entry(id,texts[form.parent]));
 }
 fm.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));part.Bytes=fm.Write();
 }
 Directory.CreateDirectory(Path.GetDirectoryName(dst+rel)!);b.Write(dst+rel);
 foreach(var part in BND4.Read(dst+rel).Files.Where(e=>e.ID is 11 or 21 or 25)){
 var read=FMG.Read(part.Bytes).Entries.Where(e=>!string.IsNullOrWhiteSpace(e.Text)).Select(e=>e.ID).ToHashSet();
 if(created.Any(v=>!read.Contains(v.id))||forms.Keys.Any(id=>!read.Contains(id)))throw new Exception("FMG readback "+lang);
 }
}
foreach(var (fileName,lines) in output)File.WriteAllLines(dst+"/"+fileName,lines);
if (repair) {
 foreach (var srcFile in Directory.GetFiles(dst, "*", SearchOption.AllDirectories)) {
  var relPath = Path.GetRelativePath(dst, srcFile);
  var dstFile = Path.Combine(dir, relPath);
  var parent = Path.GetDirectoryName(dstFile);
  if (!string.IsNullOrEmpty(parent)) Directory.CreateDirectory(parent);
  File.Move(srcFile, dstFile, true);
 }
 try { Directory.Delete(dst, true); } catch { }
 Console.WriteLine($"REPAIRED: {Path.GetFileName(pack)} removed={removeIds.Count} created={created.Count} total={after.Count}");
} else {
 Console.WriteLine($"{Path.GetFileName(pack)} weapons={eligible.Length} tiers={created.Count} forms={forms.Count} total={after.Count} slots0={created.Count(v=>v.slots==0)}");
}
