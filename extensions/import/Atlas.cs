using SoulsFormats;
using System.Xml.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
static class Atlas {
 public static void Build(string e,string dst){
 var ids=File.ReadLines(dst+"/extension-icons.txt").Select(int.Parse).ToHashSet();
 Directory.CreateDirectory(dst+"/atlas");
 Parallel.ForEach(new[]{"hi","low"}, res=>{
  var rel=$"/menu/{res}/01_common.";
  var layout=BND4.Read(dst+rel+"sblytbnd.dcx");var tpf=TPF.Read(dst+rel+"tpf.dcx");
  var source=BND4.Read(e+"/menu/hi/01_common."+"sblytbnd.dcx");var src=TPF.Read(e+"/menu/hi/01_common."+"tpf.dcx");
  int icon(XElement i)=>int.TryParse(Regex.Match((string)i.Attribute("name")??"","ItemIcon_(\\d+)").Groups[1].Value,out int n)?n:-1;
  XElement xml(BinderFile f)=>XElement.Parse(Encoding.UTF8.GetString(f.Bytes).Trim('\uFEFF','\0'));
  var have=layout.Files.Where(f=>f.Name.EndsWith(".layout")).SelectMany(f=>xml(f).Elements().Select(icon)).ToHashSet();
  var used=new HashSet<int>();int idx=layout.Files.Max(f=>f.ID)+1;
  using(var coords=new StreamWriter(Path.Combine(dst,"atlas",res+".tsv"))){
   foreach(var f in source.Files.Where(f=>f.Name.EndsWith(".layout"))){
    var l=xml(f);var entries=l.Elements().Where(i=>ids.Contains(icon(i))&&used.Add(icon(i))).ToList();if(entries.Count==0)continue;
    string atlas=Path.GetFileNameWithoutExtension((string)l.Attribute("imagePath"));
    var tex=src.Textures.Single(q=>q.Name.Equals(atlas,StringComparison.OrdinalIgnoreCase));
    File.WriteAllBytes(Path.Combine(dst,"atlas",$"{res}-{atlas}.dds"),tex.Bytes);
    foreach(var i in entries)coords.WriteLine($"{icon(i)}\t{atlas}\t{i.Attribute("x").Value}\t{i.Attribute("y").Value}\t{i.Attribute("width").Value}\t{i.Attribute("height").Value}");
    var add=entries.Where(i=>!have.Contains(icon(i))).ToList();if(add.Count==0)continue;
    string label="SB_Icon_Ext_"+idx;
    tex.Name=label;tpf.Textures.Add(tex);l.SetAttributeValue("imagePath",label+".png");l.ReplaceNodes(add);
    f.ID=idx++;f.Name=Path.GetDirectoryName(f.Name)+"\\"+label+".layout";f.Bytes=Encoding.UTF8.GetBytes(l.ToString());layout.Files.Add(f);
   }
  }
  Console.WriteLine($"{res}: {used.Count} present, {used.Count(i=>have.Contains(i))} reused; missing {string.Join(",",ids.Except(used))}");
  tpf.Compression=new DCX.DcxKrakCompressionInfo(1);
  tpf.Write(dst+rel+"tpf.dcx");layout.Write(dst+rel+"sblytbnd.dcx");
 });
 }
}
