using SoulsFormats;
using System.Reflection;
using System.Text;
using System.Xml.Linq;
partial class Blade {
 const int Icon=49371;
 public static byte[] Dds(byte[] header,byte[] pixels,int size) {
  if(pixels.Length!=size*size*4)throw new InvalidDataException("Invalid RGBA");
  return (byte[])typeof(WeaponBgAssets).GetMethod("BuildBc7Dds", BindingFlags.NonPublic|BindingFlags.Static)
    .Invoke(null,new object[]{header,pixels,size,size});
 }
 public static void Menu(string input,string output,string art,string res,bool charms=false,bool both=false,bool melee=false){
  string rel="/menu/"+res+"/01_common.";
  var layout=BND4.Read(input+rel+"sblytbnd.dcx");
  var tpf=TPF.Read(input+rel+"tpf.dcx");
  foreach(bool accessories in (both?new[]{false,true}:new[]{charms}))
  for(int i=0;i<(melee?Melee.Items.Length:accessories?9:3);i++){
  string name=(melee?"SB_Icon_TerraMelee_":accessories?"SB_Icon_TerraCharm_":"SB_Icon_Starblade_")+i;
  var key=$"MENU_ItemIcon_{(melee?49400:accessories?49380:Icon)+i}.png";
  var list=layout.Files.Where(f=>f.Name.EndsWith(".layout")).ToList();
  if(list.Any(f=>Encoding.UTF8.GetString(f.Bytes).Contains(key))||tpf.Textures.Any(t=>t.Name==name))throw new Exception("Icon conflict");
  var tex=tpf.Textures.First(t=>t.Name=="SB_Icon_00");
  var dir=both?Path.Combine(art,accessories?"charms":"weapons"):art;
  var dds=Dds(tex.Bytes,File.ReadAllBytes(dir+$"/{i}/icon.rgba"),160);
  tpf.Textures.Add(new TPF.Texture(name,tex.Format,0,dds,TPF.TPFPlatform.PC){Mipmaps=1});
  var xml=$"<TextureAtlas imagePath=\"{name}.png\"><SubTexture name=\"{key}\" x=\"0\" y=\"0\" width=\"160\" height=\"160\" half=\"0\" /></TextureAtlas>";
  layout.Files.Add(new BinderFile(list[0].Flags,layout.Files.Max(f=>f.ID)+1,Path.Combine(Path.GetDirectoryName(list[0].Name),name+".layout"),Encoding.UTF8.GetBytes(xml)));
  }
  Directory.CreateDirectory(Path.GetDirectoryName(output+rel));
  layout.Write(output+rel+"sblytbnd.dcx");tpf.Write(output+rel+"tpf.dcx");
  var check=TPF.Read(output+rel+"tpf.dcx");
  if(!check.Textures.Select(t=>t.Bytes).Zip(tpf.Textures.Select(t=>t.Bytes)).All(p=>p.First.SequenceEqual(p.Second)) || check.Textures.Count!=tpf.Textures.Count)throw new Exception("Icon mismatch");
  Console.WriteLine($"{res}: {check.Textures.Count} textures verified");
 }
}
