using SoulsFormats;
using System.Text.RegularExpressions;
var root=args[0];var stage=args[1];var source=args[2];
var rel="/msg/zhocn/item_dlc02.msgbnd.dcx";
var input=BND4.Read(source+rel);
var official=new Dictionary<(int,int),string>();
foreach(var f in input.Files.Where(f=>f.Name.EndsWith(".fmg")))
 foreach(var r in FMG.Read(f.Bytes).Entries.Where(e=>!string.IsNullOrWhiteSpace(e.Text)))
 official[(f.ID,r.ID)]=r.Text;
var donor=File.ReadLines(root+"/convergence/changes.tsv").Select(l=>l.Split('|')).ToArray();
var clean=(string t)=>t.Replace("\r","").Replace("\n","\\n").Replace('\t',' ').Replace('|',' ').Trim();
foreach(var id in args.Skip(3)){
 var origin=root+"/"+id;
 var dir=stage+"/"+id+"/scene-assets";
 var dest=dir+rel;
 var b=BND4.Read(dest);
 var remap=new Dictionary<(string,int),int>();
 if(File.Exists(origin+"/remaps.tsv"))
 foreach(var p in File.ReadLines(origin+"/remaps.tsv").Select(l=>l.Split('\t')).Where(p=>p[0]=="convergence"))
 remap[(p[1],int.Parse(p[2]))]=int.Parse(p[3]);
 var rows=File.ReadAllLines(dir+"/reward-details.tsv").Select(l=>l.Split('\t')).ToDictionary(p=>int.Parse(p[0]));
 var cn=new Dictionary<(int,int),string>();
 int names=0,notes=0;
 foreach(var p in donor){
 var (category,tag,fmg,dlc)=p[0] switch{
 "weapon"=>("EquipParamWeapon",0,11,310),"armor"=>("EquipParamProtector",1,12,313),
 "talisman"=>("EquipParamAccessory",2,13,316),_=>("EquipParamGoods",4,10,319)};
 int old=int.Parse(p[1]),next=remap.GetValueOrDefault((category,old),old);
 var d=rows[(tag<<28)|next];
 string Read(int k,int alt)=>official.GetValueOrDefault((k,old))??official.GetValueOrDefault((alt,old))??"";
 string name=Read(fmg,dlc);
 if(clean(name)!=d[2])throw new Exception("Check name "+old+" "+d[2]+" "+name);
 cn[(fmg,next)]=name;names++;
 var info=Read(fmg+10,dlc+1);var note=Read(fmg+14,dlc+2);
 if(Regex.IsMatch(note,@"^\?\w+\?$"))note=info;
 if(info.Length>0){cn[(fmg+10,next)]=info;d[3]=clean(info);}
 if(note.Length>0){cn[(fmg+14,next)]=note;d[4]=clean(note);notes++;}
 }
 foreach(var f in b.Files.Where(f=>cn.Keys.Any(k=>k.Item1==f.ID))){
 var fm=FMG.Read(f.Bytes);
 fm.Entries.RemoveAll(e=>cn.ContainsKey((f.ID,e.ID)));
 foreach(var kv in cn.Where(kv=>kv.Key.Item1==f.ID))fm.Entries.Add(new FMG.Entry(kv.Key.Item2,kv.Value));
 fm.Entries.Sort((a,c)=>a.ID.CompareTo(c.ID));f.Bytes=fm.Write();
 }
 b.Write(dest);
 var pending=cn.Keys.ToHashSet();
 foreach(var f in BND4.Read(dest).Files.Where(f=>f.Name.EndsWith(".fmg")))
 foreach(var e in FMG.Read(f.Bytes).Entries)
 if(cn.TryGetValue((f.ID,e.ID),out var expected)&&e.Text==expected)pending.Remove((f.ID,e.ID));
 if(pending.Count!=0)throw new Exception("Chinese FMG readback "+pending.First());
 File.WriteAllLines(dir+"/reward-details.tsv",rows.Values.Select(p=>string.Join("\t",p)));
 Console.WriteLine($"{id} verified {names} names, {notes} descriptions; {rows[536880162][4]}");
}
