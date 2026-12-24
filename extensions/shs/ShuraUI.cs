using System.Diagnostics;
using System.Text;
using System.Xml.Linq;
using SoulsFormats;
using SoulsFormats.Cryptography;

static class ShuraUI{
 static readonly int[] CandidateIcons=Enumerable.Range(45001,9).ToArray();
 static int[] Icons=CandidateIcons;
 static readonly string[] Hud={"SB_FE","SB_FE_01","SB_FE_02"};
 static string Name(int id)=>$"MENU_ItemIcon_{id:00000}.png";
 static string Status(int id)=>$"MENU_StatusIcon_{id:00000}.png";
 static XElement Xml(BinderFile f)=>XElement.Parse(Encoding.UTF8.GetString(f.Bytes).Trim('\uFEFF','\0'));
 static IEnumerable<BinderFile> Layouts(BND4 b)=>b.Files.Where(f=>f.Name.EndsWith(".layout"));
 static HashSet<string> Names(BND4 b)=>Layouts(b).SelectMany(f=>Xml(f).Elements()).Select(i=>(string)i.Attribute("name")).ToHashSet();
 static void Check(bool ok,string message){if(!ok)throw new InvalidDataException(message);}
 static byte[] Slice(byte[] dds,XElement[] tiles){
 // Preserve BC7 blocks, including the sub-block offsets of the original tiles.
 int width=BitConverter.ToInt32(dds,16),height=BitConverter.ToInt32(dds,12);
 Check(BitConverter.ToInt32(dds,128)==98&&dds.Length==148+width*height,"Unexpected DDS format");
 int left=tiles.Min(i=>(int)i.Attribute("x"))&~3;
 int w=(tiles.Max(i=>(int)i.Attribute("x")+160)-left+3)&~3;
 var data=new byte[148+w*160];Array.Copy(dds,data,148);
 BitConverter.GetBytes(160).CopyTo(data,12);BitConverter.GetBytes(w).CopyTo(data,16);
 BitConverter.GetBytes(w*160).CopyTo(data,20);
 for(int y=0;y<160;y+=4){
 int len=Math.Min(w,width-left)*4;
 Buffer.BlockCopy(dds,148+width*y+left*4,data,148+w*y,len);
 for(int j=len;j<w*4;j+=16)data[148+w*y+j]=0x40;
 }
 foreach(var tile in tiles){
 Check((int)tile.Attribute("y")==0,"Unexpected tile position");
 tile.SetAttributeValue("x",(int)tile.Attribute("x")-left);
 }
 return data;
 }
 static void Atlas(string src,string target,string temp,bool export,HashSet<int> status){
 var origin=BND4.Read(src+"01_common.sblytbnd.dcx");
 var donor=TPF.Read(src+"01_common.tpf.dcx");
 var layout=target+"01_common.sblytbnd.dcx";var image=target+"01_common.tpf.dcx";
 var b=BND4.Read(layout);var tex=TPF.Read(image);
 var before=Names(b);
 Check(!Icons.Any(i=>before.Contains(Name(i))),"Conflicting SHS icons");
 foreach(var key in Hud){
 var from=donor.Textures.Single(t=>t.Name==key);
 var to=tex.Textures.Single(t=>t.Name==key);
 tex.Textures[tex.Textures.IndexOf(to)]=from;
 var part=b.Files.Single(f=>Path.GetFileName(f.Name)==key+".layout");
 part.Bytes=origin.Files.Single(f=>Path.GetFileName(f.Name)==key+".layout").Bytes;
 }
 foreach(var part in Layouts(origin)){
 var obj=Xml(part);
 var tiles=obj.Elements().Where(el=>Icons.Any(i=>Name(i)==(string)el.Attribute("name"))).Select(el=>new XElement(el)).ToArray();
 if(tiles.Length==0)continue;
 string key=Path.GetFileNameWithoutExtension((string)obj.Attribute("imagePath"));
 var extra=donor.Textures.Single(t=>t.Name==key);
 extra.Bytes=Slice(extra.Bytes,tiles);
 var label="SB_SHS_"+key;
 extra.Name=label;tex.Textures.Add(extra);
 obj.ReplaceNodes(tiles);obj.SetAttributeValue("imagePath",label+".png");
 if(status.Contains(45002)&&!before.Contains(Status(45002))&&tiles.Any(i=>(string)i.Attribute("name")==Name(45002))){
 var alias=new XElement(tiles.Single(i=>(string)i.Attribute("name")==Name(45002)));
 alias.SetAttributeValue("name",Status(45002));obj.Add(alias);
 }
 b.Files.Add(new BinderFile(part.Flags,b.Files.Max(f=>f.ID)+1,part.Name.Replace(key,label),Encoding.UTF8.GetBytes(obj.ToString())));
 if(export){File.WriteAllBytes(temp+"/"+label+".dds",extra.Bytes);new XElement("icons",tiles).Save(temp+"/"+label+".layout");}
 }
 b.Write(layout);tex.Compression=new DCX.DcxKrakCompressionInfo(1);tex.Write(image);
 var after=Names(BND4.Read(layout));
 Check(before.IsSubsetOf(after)&&Icons.All(i=>after.Contains(Name(i))),"Missing layout entries "+target);
 var missing=status.Where(i=>!after.Contains(Status(i))).ToList();
 Check(missing.Count==0,target+" status missing: "+string.Join(",",missing));
 Console.WriteLine(target+" verified status IDs "+status.Count);
 var read=TPF.Read(image).Textures.ToDictionary(t=>t.Name);
 foreach(var tx in tex.Textures.Where(tx=>Hud.Contains(tx.Name)||tx.Name.StartsWith("SB_SHS_")))Check(read[tx.Name].Bytes.SequenceEqual(tx.Bytes),tx.Name);
 }
 static void Large(string src,string target){
 string big(int i)=>$"MENU_Knowledge_{i}.tpf.dcx";
 var names=Icons.Select(big).ToHashSet();
 var pieces=BXF4.Read(src+"00_solo.tpfbhd",src+"00_solo.tpfbdt").Files.Where(f=>names.Contains(Path.GetFileName(f.Name))).ToArray();
 Check(pieces.Length==Icons.Length,$"Expected {Icons.Length} large images, got {pieces.Length}");
 var h=target+"00_solo.tpfbhd";var d=target+"00_solo.tpfbdt";
 var b=BXF4.Read(h,d);
 Check(!b.Files.Any(f=>names.Contains(Path.GetFileName(f.Name))),"Large icon collision");
 int count=b.Files.Count,id=b.Files.Max(f=>f.ID);
 foreach(var part in pieces){part.ID=++id;b.Files.Add(part);}
 b.Write(h,d);
 var verify=BXF4.Read(h,d);
 Check(verify.Files.Count==count+Icons.Length&&verify.Files.Zip(b.Files).All(p=>p.First.Name==p.Second.Name&&p.First.Bytes.SequenceEqual(p.Second.Bytes)),"Large icon readback");
 Console.WriteLine($"{target} large images {count} +{Icons.Length}");
 }
 static (HashSet<int> status,int[] icons) CheckParams(string s,string t,string defs,string game){
 var regs=new[]{s,t,game}.Select(p=>RegulationDecryptor.DecryptERRegulation(p+"/regulation.bin")).ToList();
 var status=new HashSet<int>();
 var foundIcons=new SortedSet<int>();
 foreach(var n in new[]{"EquipParamWeapon","EquipParamAccessory","EquipParamProtector","SpEffectParam"}){
 var def=PARAMDEF.XmlDeserialize(defs+"/"+(n=="SpEffectParam"?"SpEffect":n)+".xml");
 var tables=regs.Select(b=>PARAM.Read(b.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==n).Bytes)).ToArray();
 foreach(var p in tables)p.ApplyParamdef(def);
 var rows=tables[1].Rows.ToDictionary(r=>r.ID);
 var vanilla=tables[2].Rows.ToDictionary(r=>r.ID);
 foreach(var k in n=="EquipParamProtector"?new[]{"iconIdM","iconIdF"}:new[]{"iconId"})
 foreach(var row in tables[0].Rows){
 int icon=Convert.ToInt32(row[k].Value);
 if(n=="SpEffectParam"){
 if(icon<=0||vanilla.TryGetValue(row.ID,out var old)&&Equals(old[k].Value,row[k].Value))continue;
 status.Add(icon);
 }else if(!CandidateIcons.Contains(icon))continue;
 else foundIcons.Add(icon);
 Check(Convert.ToInt32(rows[row.ID][k].Value)==icon,n+" "+row.ID);
 }
 }
 Check(foundIcons.Count>=3&&foundIcons.Count<=CandidateIcons.Length,"Unexpected SHS icon count: "+foundIcons.Count);
 return (status,foundIcons.ToArray());
 }
 public static void Build(string s,string t,string defs,string game){
 var (status,icons)=CheckParams(s,t,defs,game);
 Icons=icons;
 var temp=Directory.CreateTempSubdirectory("tower-shs-");
 string src=s+"/menu/hi/";
 foreach(var file in new[]{"01_000_fe.gfx","01_001_fe_soul.gfx"})File.Copy(s+"/menu/"+file,t+"/menu/"+file,true);
 foreach(var mode in new[]{"hi","low"}){
 string dir=t+"/menu/"+mode+"/";
 Atlas(src,dir,temp.FullName,mode=="hi",status);
 GC.Collect();
 Large(src,dir);
 GC.Collect();
 var loc=t+"/locales/en-US/menu/"+mode+"/";
 if(File.Exists(loc+"01_common.sblytbnd.dcx")){
 string path=loc+"01_common.sblytbnd.dcx";
 var local=BND4.Read(path);var old=Names(local);
 foreach(var part in Layouts(BND4.Read(dir+"01_common.sblytbnd.dcx"))){
 var key=Path.GetFileNameWithoutExtension(part.Name);
 if(Hud.Contains(key))local.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==key).Bytes=part.Bytes;
 if(key.StartsWith("SB_SHS_")){part.ID=local.Files.Max(f=>f.ID)+1;local.Files.Add(part);}
 }
 local.Write(path);
 var current=Names(BND4.Read(path));
 Check(old.IsSubsetOf(current)&&Icons.All(i=>current.Contains(Name(i)))&&status.All(i=>current.Contains(Status(i))),"Locale icon loss");
 }
 }
 var converter=Path.Combine(AppContext.BaseDirectory,"TowerConverter.exe");
 ProcessStartInfo start;
 if(File.Exists(converter)){
 start=new ProcessStartInfo(converter){UseShellExecute=false};
 foreach(var arg in new[]{"crop-shs-icons",temp.FullName,t+"/reward-icons"})start.ArgumentList.Add(arg);
 }else{
 start=new ProcessStartInfo("python"){UseShellExecute=false};
 foreach(var arg in new[]{AppContext.BaseDirectory+"Icons.py",temp.FullName,t+"/reward-icons"})start.ArgumentList.Add(arg);
 }
 using var proc=Process.Start(start);proc.WaitForExit();Check(proc.ExitCode==0,"Reward icons");
 temp.Delete(true);
 }
}
