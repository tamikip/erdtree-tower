using SoulsFormats;
using SoulsFormats.Cryptography;
string main=args[0], packs=args[1], output=args[2], defs=args[3];
const string W="EquipParamWeapon", P="BehaviorParam_PC";
var mapping=File.ReadLines(output+"/remaps.tsv").Select(l=>l.Split('\t')).Where(a=>a[0]=="convergence")
 .ToDictionary(a=>(a[1],int.Parse(a[2])),a=>int.Parse(a[3]));
int Map(string n,int i)=>mapping.GetValueOrDefault((n,i),i);
int Int(PARAM.Row row,string name)=>Convert.ToInt32(row[name].Value);
var regs=new[]{main,packs+"/erte",packs+"/convergence",output}.Select(dir=>RegulationDecryptor.DecryptERRegulation(dir+"/scene-assets/regulation.bin")).ToArray();
BinderFile Table(BND4 reg,string key)=>reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==key);
PARAM Read(BND4 reg,string key){
 var p=PARAM.Read(Table(reg,key).Bytes);
 p.ApplyParamdef(PARAMDEF.XmlDeserialize(defs+"/"+(key==P?"BehaviorParam":key)+".xml"));
 return p;
}
int Var(int id)=>id%100000000/1000;
var common=PARAM.Read(Table(regs[0],P).Bytes).Rows.Select(r=>r.ID).ToHashSet();
var erte=PARAM.Read(Table(regs[1],P).Bytes).Rows.Select(r=>r.ID).ToHashSet();
var donor=Read(regs[2],P);
var target=Read(regs[3],P);
var weapons=Read(regs[3],W);
var baseWeapons=PARAM.Read(Table(regs[0],W).Bytes).Rows.Select(r=>r.ID).ToHashSet();
var owned=PARAM.Read(Table(regs[2],W).Bytes).Rows.Where(r=>!baseWeapons.Contains(r.ID)).Select(r=>Map(W,r.ID)).ToHashSet();
var variants=donor.Rows.Where(r=>!common.Contains(r.ID)&&erte.Contains(r.ID)).Select(r=>Var(r.ID)).Where(n=>n>0).ToHashSet();
var used=target.Rows.Select(r=>Var(r.ID)).Concat(weapons.Rows.Select(w=>Int(w,"behaviorVariationId"))).ToHashSet();
var moved=new Dictionary<int,int>();
var affected=new Dictionary<int,int>();
foreach(var w in weapons.Rows.Where(r=>owned.Contains(r.ID))){
 int old=Int(w,"behaviorVariationId");
 if(!variants.Contains(old))continue;
 if(!moved.TryGetValue(old,out int next)){
 next=Enumerable.Range(old/100*100+1,99).Reverse().First(i=>!used.Contains(i));
 moved.Add(old,next);used.Add(next);
 }
 w["behaviorVariationId"].Value=next;
 affected.Add(w.ID,next);
}
var copies=new List<PARAM.Row>();
foreach(var r in donor.Rows){
 int old=Var(r.ID);
 if(!moved.TryGetValue(old,out int next))continue;
 var copy=new PARAM.Row(r){ID=r.ID+(next-old)*1000};
 copy["variationId"].Value=next;
 if(!common.Contains(r.ID)){
 var table=Int(r,"refType") switch{0=>"AtkParam_Pc",1=>"Bullet",2=>"SpEffectParam",_=>""};
 copy["refId"].Value=Map(table,Int(r,"refId"));
 }
 copies.Add(copy);
}
target.Rows.AddRange(copies);target.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));
if(target.Rows.Count>65535 || target.Rows.Select(r=>r.ID).Distinct().Count()!=target.Rows.Count || copies.Count==0)throw new Exception("Invalid routing");
Table(regs[3],W).Bytes=weapons.Write();
Table(regs[3],P).Bytes=target.Write();
var path=output+"/scene-assets/regulation.bin";
var tmp=path+".routing-"+Guid.NewGuid().ToString("N");
RegulationDecryptor.EncryptERRegulation(tmp,regs[3]);
var final=RegulationDecryptor.DecryptERRegulation(tmp);
var behaviors=Read(final,P).Rows.ToDictionary(r=>r.ID);
foreach(var row in copies)
 if(Int(behaviors[row.ID],"refId")!=Int(row,"refId")||Int(behaviors[row.ID],"variationId")!=Var(row.ID))throw new Exception("Behavior readback");
var result=Read(final,W).Rows.ToDictionary(w=>w.ID,w=>Int(w,"behaviorVariationId"));
if(!affected.All(e=>result[e.Key]==e.Value))throw new Exception("Weapon readback");
File.Move(tmp,path,true);
File.WriteAllLines(output+"/weapon-routing.tsv",affected.Select(e=>$"{e.Key}\t{e.Value}"));
var note=$"Convergence: {affected.Count} weapon rows isolated in {moved.Count} groups, {copies.Count} behavior rows verified.";
File.AppendAllText(output+"/merge-report.txt",note+"\n");Console.WriteLine(note);
