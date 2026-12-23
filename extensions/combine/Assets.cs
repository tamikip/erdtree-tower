using SoulsFormats;
using System.Collections.Concurrent;
using System.Xml.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;

static class Assets {
 public static void Merge(string src,string dst,Action<string> report){
  var icons=File.ReadLines(dst+"/merge-icons.tsv").Select(x=>x.Split('\t')).ToDictionary(p=>int.Parse(p[0]),p=>int.Parse(p[1]));
  var iconReports=new ConcurrentBag<string>();
  Parallel.ForEach(new[]{"hi","low"}, mode=>{
   string rel="/menu/"+mode+"/01_common.";
   var layouts=BND4.Read(dst+rel+"sblytbnd.dcx");
   var textures=TPF.Read(dst+rel+"tpf.dcx");
   var donor=TPF.Read(src+rel+"tpf.dcx");
   XElement Xml(BinderFile f)=>XElement.Parse(Encoding.UTF8.GetString(f.Bytes).Trim('\uFEFF','\0'));
   int Icon(XElement el)=>int.TryParse(Regex.Match((string)el.Attribute("name")??"","ItemIcon_(\\d+)").Groups[1].Value,out int id)?id:-1;
   var present=layouts.Files.Where(f=>f.Name.EndsWith(".layout")).SelectMany(f=>Xml(f).Elements().Select(Icon)).ToHashSet();
   int idx=layouts.Files.Max(f=>f.ID)+1;
   foreach(var f in BND4.Read(src+rel+"sblytbnd.dcx").Files.Where(f=>f.Name.EndsWith(".layout"))){
    var l=Xml(f);
    var entries=l.Elements().Where(i=>icons.TryGetValue(Icon(i),out int next)&&present.Add(next)).ToArray();
    if(entries.Length==0)continue;
    var atlas=Path.GetFileNameWithoutExtension((string)l.Attribute("imagePath"));
    var tex=donor.Textures.Single(t=>t.Name.Equals(atlas,StringComparison.OrdinalIgnoreCase));
    string key="SB_Icon_Combined_"+idx;
    tex.Name=key;textures.Textures.Add(tex);
    foreach(var el in entries)el.SetAttributeValue("name",Regex.Replace((string)el.Attribute("name"),@"ItemIcon_\d+","ItemIcon_"+icons[Icon(el)].ToString("D5")));
    l.SetAttributeValue("imagePath",key+".png");l.ReplaceNodes(entries);
    f.ID=idx++;f.Name=Path.GetDirectoryName(f.Name)+"\\"+key+".layout";f.Bytes=Encoding.UTF8.GetBytes(l.ToString());layouts.Files.Add(f);
   }
   if(icons.Values.Except(present).Any())throw new Exception("Missing "+mode+" icons");
   textures.Compression=new DCX.DcxKrakCompressionInfo(1);
   layouts.Write(dst+rel+"sblytbnd.dcx");textures.Write(dst+rel+"tpf.dcx");
   iconReports.Add($"{mode}: verified {icons.Count} icon entries");
  });
  foreach(var line in iconReports.OrderBy(s=>s))report(line);
  Console.WriteLine("PACK_STEP motions");
  var jobs=new[]{"chr","sfx"}.SelectMany(folder=>Directory.GetFiles(src+"/"+folder,folder=="chr"?"c0000*.anibnd.dcx":"sfxbnd_commoneffects*.dcx").Select(file=>(folder,file))).ToArray();
  var motionReports=new ConcurrentBag<string>();
  Parallel.ForEach(jobs, job=>{
   var (folder,file)=job;
   var path=dst+"/"+folder+"/"+Path.GetFileName(file);
   if(!File.Exists(path)){File.Copy(file,path);return;}
   var target=BND4.Read(path);
   var ids=target.Files.Select(f=>f.ID).ToHashSet();
   var byName=target.Files.GroupBy(f=>Path.GetFileName(f.Name),StringComparer.OrdinalIgnoreCase).ToDictionary(g=>g.Key,g=>g.First(),StringComparer.OrdinalIgnoreCase);
   int added=0,skipped=0;
   foreach(var f in BND4.Read(file).Files){
    var name=Path.GetFileName(f.Name);
    if(!byName.TryGetValue(name,out var first)){
     if(!ids.Add(f.ID)){
      if(folder=="chr"){skipped++;continue;}
      do{f.ID=checked(f.ID+20000);}while(!ids.Add(f.ID));
     }
     target.Files.Add(f);byName[name]=f;added++;continue;
    }
    if(first.Bytes.AsSpan().SequenceEqual(f.Bytes))continue;
    if(!name.EndsWith(".tae")){skipped++;continue;}
    var tae=TAE.Read(first.Bytes);
    var known=tae.Animations.Select(a=>a.ID).ToHashSet();
    var other=TAE.Read(f.Bytes).Animations.Where(a=>known.Add(a.ID)).ToList();
    if(other.Count==0){skipped++;continue;}
    tae.Animations.AddRange(other);tae.Animations.Sort((a,b)=>a.ID.CompareTo(b.ID));
    first.Bytes=tae.Write();TAE.Read(first.Bytes);added+=other.Count;
   }
   if(added>0){
    target.Files.Sort((a,b)=>a.ID.CompareTo(b.ID));
    target.Compression=new DCX.DcxKrakCompressionInfo(1);
    target.Write(path);
    if(BND4.Read(path).Files.Count!=target.Files.Count)throw new Exception("Invalid "+path);
   }
   motionReports.Add($"{Path.GetFileName(path)}: {added} additions, {skipped} retained by priority");
  });
  foreach(var line in motionReports.OrderBy(s=>s))report(line);
  report("Player HKS and behavior graph retained from primary pack");
 }
}
