using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Reflection;
using System.Text.RegularExpressions;

static class Legendary {
 record Equipment(int Id,int Icon,string Texture,string Source,bool Charm=false){
  internal int Key=>Charm?0x20000000|Id:Id;
 }
 static readonly Equipment[] Items=new[]{7990000,7980000,7970000}
  .Select((id,i)=>new Equipment(id,49371+i,"SB_Icon_Starblade_"+i,$"talismans/all/weapons/{i}"))
  .Concat(Melee.Items.Select((m,i)=>new Equipment(m.Id,49400+i,"SB_Icon_TerraMelee_"+i,$"melee/prism/art/{i}")))
  .Concat(Charms.Items.Select((_,i)=>new Equipment(Charms.First+i,49380+i,"SB_Icon_TerraCharm_"+i,$"talismans/all/charms/{i}",true))).ToArray();
 static void Require(bool ok,string what){if(!ok)throw new InvalidDataException(what);}
 public static void Apply(string src,string dst,string defs,string work){
  Require(Items.Length==21&&Items.Select(i=>i.Key).Distinct().Count()==21,"Unexpected trial roster");
  var reg=RegulationDecryptor.DecryptERRegulation(src+"/regulation.bin");
  BinderFile Entry(BND4 b,string table)=>b.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==table);
  PARAM Read(BND4 b,string name){
   var p=PARAM.Read(Entry(b,name).Bytes);
   p.ApplyParamdef(PARAMDEF.XmlDeserialize($"{defs}/{name}.xml"));return p;
  }
  var original=new Dictionary<string,PARAM>();
  foreach(bool charm in new[]{false,true}){
   var table=charm?"EquipParamAccessory":"EquipParamWeapon";
   var p=Read(reg,table);original[table]=p;
   var rows=p.Rows.ToDictionary(r=>r.ID);
   foreach(var e in Items.Where(e=>e.Charm==charm)){
    var row=rows[e.Id];
    Require(Convert.ToInt32(row["iconId"].Value)==e.Icon,"Unexpected item "+e.Id);
    row["rarity"].Value=(byte)3;
   }
   Entry(reg,table).Bytes=p.Write();
  }
  RegulationDecryptor.EncryptERRegulation(dst+"/regulation.bin",reg);
  var saved=RegulationDecryptor.DecryptERRegulation(dst+"/regulation.bin");
  foreach(var (name,p) in original){
   var rows=Read(saved,name).Rows;
   Require(p.Rows.Count==rows.Count,name);
   foreach(var (a,b) in p.Rows.Zip(rows)){
    Require(a.ID==b.ID,name);
    foreach(var (left,right) in a.Cells.Zip(b.Cells))
     if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(left.Value,right.Value))throw new Exception(name+" "+a.ID+" "+left.Def.InternalName);
   }
   Console.WriteLine($"{name} verified {rows.Count} rows");
  }
  var color=File.ReadLines(src+"/equipment-colors.txt").Single(x=>x.StartsWith("3|")).Split('|')[1];
  var texts=Items.ToDictionary(e=>e.Key,e=>new List<string>{e.Key.ToString(),e.Icon.ToString()});
  foreach(var (lang,label) in new[]{("zhocn","传说·"),("zhotw","傳說·"),("engus","Legendary · ")}){
   string rel=$"/msg/{lang}/item_dlc02.msgbnd.dcx";
   var b=BND4.Read(src+rel);
   foreach(bool charm in new[]{false,true}){
    int key=charm?13:11;
    var f=b.Files.Single(x=>x.ID==key);var fm=FMG.Read(f.Bytes);
    var notes=FMG.Read(b.Files.Single(x=>x.ID==key+10).Bytes);
    foreach(var e in Items.Where(e=>e.Charm==charm)){
     var entry=fm.Entries.Single(r=>r.ID==e.Id);
     var plain=Regex.Replace(entry.Text,"<[^>]+>","");
     if(!plain.StartsWith(label))plain=label+plain;
     entry.Text=$"<font color=\"#{color}\">{plain}</font>";
     texts[e.Key].Add(plain);
     texts[e.Key].Add(notes.Entries.Single(r=>r.ID==e.Id).Text.Replace("\n"," ").Replace("\r"," ").Replace("\t"," "));
    }
    f.Bytes=fm.Write();
   }
   Directory.CreateDirectory(Path.GetDirectoryName(dst+rel));b.Write(dst+rel);
   var check=BND4.Read(dst+rel);
   foreach(var e in Items){
    var names=FMG.Read(check.Files.Single(f=>f.ID==(e.Charm?13:11)).Bytes);
    Require(names.Entries.Single(r=>r.ID==e.Id).Text.StartsWith($"<font color=\"#{color}\">{label}"),lang+e.Id);
   }
   Console.WriteLine(lang+" 21 names verified");
  }
  File.WriteAllLines(dst+"/terra-legendary.tsv",texts.Values.Select(row=>string.Join('\t',row)));
  var bg=File.ReadAllBytes(src+"/weapon-bg/weapon-bg-3.rgba");
  var composite=typeof(WeaponBgAssets).GetMethod("Composite",BindingFlags.NonPublic|BindingFlags.Static);
  Directory.CreateDirectory(dst+"/reward-icons");
  var framed=new Dictionary<int,byte[]>();
  foreach(var e in Items){
   var icon=File.ReadAllBytes($"{work}/{e.Source}/icon.rgba");
   Require(icon.Length==160*160*4,"Icon dimensions");
   File.WriteAllBytes($"{dst}/reward-icons/{e.Icon}.rgba",icon);
   framed[e.Icon]=(byte[])composite.Invoke(null,new object[]{bg,icon});
  }
  foreach(var locale in new[]{"","/locales/en-US"}) foreach(var res in new[]{"hi","low"}){
   string rel=$"{locale}/menu/{res}/01_common.tpf.dcx";
   var tpf=TPF.Read(src+rel);
   foreach(var e in Items){
    var tex=tpf.Textures.Single(x=>x.Name==e.Texture);
    var updated=Blade.Dds(tex.Bytes,framed[e.Icon],160);
    Require(tex.Bytes.SequenceEqual(updated)||tex.Bytes.SequenceEqual(Blade.Dds(tex.Bytes,File.ReadAllBytes($"{dst}/reward-icons/{e.Icon}.rgba"),160)),"Unexpected texture "+e.Texture);
    tex.Bytes=updated;
   }
   Directory.CreateDirectory(Path.GetDirectoryName(dst+rel));tpf.Write(dst+rel);
   var check=TPF.Read(dst+rel);
   Require(check.Textures.Count==tpf.Textures.Count&&check.Textures.Zip(tpf.Textures).All(pair=>pair.First.Name==pair.Second.Name&&pair.First.Bytes.SequenceEqual(pair.Second.Bytes)),rel);
   Console.WriteLine(rel+" 21 legendary icons verified");
  }
 }
}
