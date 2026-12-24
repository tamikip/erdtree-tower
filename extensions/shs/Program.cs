using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Security.Cryptography;
using System.Text;
string s=args[0],g=args[1],t=args[2],defs=args[3];
if(args.Length==5&&args[4]=="ui"){ShuraUI.Build(s,t,defs,g);return;}
var regs=new[]{g,s,t}.Select(dir=>RegulationDecryptor.DecryptERRegulation(dir+"/regulation.bin")).ToArray();
var tables=new Dictionary<string,string>{{"EquipParamWeapon","EquipParamWeapon"},{"EquipParamProtector","EquipParamProtector"},{"EquipParamAccessory","EquipParamAccessory"},{"SwordArtsParam","SwordArtsParam"},{"Bullet","BulletParam"},{"SpEffectParam","SpEffect"},{"SpEffectVfxParam","SpEffectVfx"},{"AtkParam_Pc","AtkParam"},{"BehaviorParam_PC","BehaviorParam"}};
BinderFile table(BND4 b,string n)=>b.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==n);
tables.Add("NpcThinkParam","NpcThinkParam");
var expected=new Dictionary<string,int>();
var weapons=new[]{2580000,4560000,9560000,9570000,9600000,9610000,9620000};
var icons=new Dictionary<int,int>();
var types=new Dictionary<int,int>();
var arts=new Dictionary<int,int>();
var displaced=80020704;
var fields=new HashSet<string>{"wepmotionOneHandId","wepmotionBothHandId","wepMotionCategory","spAtkcategory","swordArtsParamId","behaviorVariationId","residentSpEffectId","residentSpEffectId1","residentSpEffectId2"};
void Set(PARAM.Row r,string k,int i)=>r[k].Value=Convert.ChangeType(i,r[k].Value.GetType());
int Get(PARAM.Row r,string k)=>Convert.ToInt32(r[k].Value);
foreach(var (n,xml) in tables){
 var def=PARAMDEF.XmlDeserialize(defs+"/"+xml+".xml");
 var ps=regs.Select(b=>PARAM.Read(table(b,n).Bytes)).ToArray();
 foreach(var p in ps)p.ApplyParamdef(def);
 var orig=ps[0].Rows.ToDictionary(r=>r.ID);
 var target=ps[2].Rows.ToDictionary(r=>r.ID);
 int edits=0,added=0;
 if(n=="Bullet"){
 if(target.ContainsKey(displaced)||!target.ContainsKey(80000704))throw new Exception("Unexpected bullet IDs");
 target[80000704].ID=displaced;
 }
 foreach(var row in ps[2].Rows)
 foreach(var c in row.Cells)if((c.Value is int i&&i==80000704)||(c.Value is uint j&&j==80000704u)){
 var k=c.Def.InternalName;
 if(!k.Contains("bullet",StringComparison.OrdinalIgnoreCase)&&k!="refId")throw new Exception("Check reference "+n+" "+k);
 Set(row,k,displaced);Console.WriteLine($"Moved reference {n} {row.ID} {k}");
 }
 foreach(var r in ps[1].Rows){
 if(orig.TryGetValue(r.ID,out var old)){
 if(!target.TryGetValue(r.ID,out var dest))continue;
 for(int i=0;i<r.Cells.Count;i++){
 var c=r.Cells[i];var k=c.Def.InternalName;
 if(n=="NpcThinkParam"&&k!="TeamAttackEffectivity"||n=="EquipParamWeapon"&&!fields.Contains(k))continue;
 if(System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(c.Value,old.Cells[i].Value))continue;
 if(n=="SpEffectParam"&&!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(dest.Cells[i].Value,old.Cells[i].Value))continue;
 dest.Cells[i].Value=c.Value;edits++;
 }
 continue;
 }
 if(n=="SpEffectParam" && target.TryGetValue(r.ID,out var overlap)){
    Console.WriteLine($"SHS priority: {n} {r.ID}");
    ps[2].Rows.Remove(overlap);
 }else if(target.ContainsKey(r.ID)&&!(n=="Bullet"&&r.ID==80000704))throw new Exception("Collision "+n+" "+r.ID);
 if(n=="EquipParamWeapon"&&weapons.Contains(r.ID)){
 foreach(var key in new[]{"properStrength","properAgility","properFaith","properMagic","properLuck"})Set(r,key,0);
 icons[r.ID]=Get(r,"iconId");types[r.ID]=Get(r,"wepType");arts[r.ID]=Get(r,"swordArtsParamId");
 }
 if(n=="EquipParamAccessory")icons[r.ID]=Get(r,"iconId");
 if(n=="EquipParamProtector"&&r.ID>=5480000&&r.ID<=5480300)icons[r.ID]=Get(r,"iconIdM");
 ps[2].Rows.Add(new PARAM.Row(r));added++;
 }
 ps[2].Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));
 expected[n]=ps[2].Rows.Count;
 if(expected[n]>65535||ps[2].Rows.Select(r=>r.ID).Distinct().Count()!=expected[n])throw new Exception(n);
 table(regs[2],n).Bytes=ps[2].Write();
 Console.WriteLine($"{n} added={added} fields={edits}");
}
RegulationDecryptor.EncryptERRegulation(t+"/regulation.bin",regs[2]);
var final=RegulationDecryptor.DecryptERRegulation(t+"/regulation.bin");
foreach(var (n,count) in expected)if(PARAM.Read(table(final,n).Bytes).Rows.Count!=count)throw new Exception(n);
var index=t+"/spell-affix-bullets.tsv";
var lines=File.ReadAllLines(index);
if(lines.Count(l=>l.StartsWith("80000704\t"))!=1)throw new Exception("bullet mapping");
File.WriteAllLines(index,lines.Select(l=>l.StartsWith("80000704\t")?displaced+l[8..]:l).OrderBy(l=>int.Parse(l.Split('\t')[0])));
Contents.Build(s,t,icons,types,arts);
