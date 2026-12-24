using SoulsFormats;
static class Contents{
public static void Build(string s,string t,Dictionary<int,int> icons,Dictionary<int,int> types,Dictionary<int,int> arts){
 void copy(string rel){
 Directory.CreateDirectory(Path.GetDirectoryName(t+"/"+rel)!);
 File.Copy(s+"/"+rel,t+"/"+rel,true);
 }
 foreach(var file in Directory.GetFiles(s+"/chr","c0000*.dcx")){
 var n=Path.GetFileName(file);
 var path=t+"/chr/"+n;
 if(!File.Exists(path)){copy("chr/"+n);continue;}
 var b=BND4.Read(file);var tower=BND4.Read(path);
 if(n=="c0000.anibnd.dcx"){
 var dest=b.Files.Single(f=>f.Name.EndsWith("a00.tae"));
 var tae=TAE.Read(dest.Bytes);
 var dance=TAE.Read(tower.Files.Single(f=>f.Name.EndsWith("a00.tae")).Bytes).Animations.Single(a=>a.ID==80720);
 tae.Animations.RemoveAll(a=>a.ID==80720);tae.Animations.Add(dance);
 tae.Animations.Sort((a,b)=>a.ID.CompareTo(b.ID));dest.Bytes=tae.Write();
 }else if(n=="c0000_a00_hi.anibnd.dcx"){
 var motion=tower.Files.Single(f=>f.Name.EndsWith("a000_080720.hkx"));
 b.Files.Single(f=>f.Name.EndsWith("a000_080720.hkx")).Bytes=motion.Bytes;
 }else throw new Exception(n);
 b.Compression=new DCX.DcxKrakCompressionInfo(1);
 b.Write(path);
 if(BND4.Read(path).Files.Count!=b.Files.Count)throw new Exception(n);
 }
 foreach(var n in new[]{"eventnameid.txt","statenameid.txt","variablenameid.txt","script/c0000.hks","script/dieTwice.lua","script/walljump.lua"})copy("action/"+n);
 foreach(var file in Directory.GetFiles(s+"/parts","*.dcx")){
 string n=Path.GetFileName(file);
 if(n.Contains("_4000")||n.StartsWith("wp_a_",StringComparison.OrdinalIgnoreCase))copy("parts/"+n);
 }
 var fx="/sfx/sfxbnd_commoneffects.ffxbnd.dcx";
 var src=BND4.Read(s+fx);var fxTower=BND4.Read(t+fx);
 var names=src.Files.Select(f=>Path.GetFileName(f.Name)).ToHashSet(StringComparer.OrdinalIgnoreCase);
 var ids=src.Files.Select(f=>f.ID).ToHashSet();
 foreach(var f in fxTower.Files.Where(f=>!names.Contains(Path.GetFileName(f.Name)))){
 while(!ids.Add(f.ID))f.ID=checked(f.ID+20000);
 src.Files.Add(f);
 }
 src.Files.Sort((a,b)=>a.ID.CompareTo(b.ID));
 if(src.Files.Sum(f=>(long)f.Bytes.Length)<512L*1024*1024)src.Compression=new DCX.DcxKrakCompressionInfo(1);
 src.Write(t+fx);
 if(BND4.Read(t+fx).Files.Count!=src.Files.Count)throw new Exception("SFX");
 var text=new Dictionary<(int,int),string>();
 bool keep(int f,int id)=>f switch{
 11 or 21 or 25=>types.ContainsKey(id),
 12 or 22 or 26=>id>=5480000&&id<=5480300,
 13 or 23 or 27=>id==8241||id==8242,
 42 or 43=>id is 126 or 127 or 229 or 1202,
 _=>false};
 foreach(var file in Directory.GetFiles(s+"/msg/zhocn","item*.dcx"))
 foreach(var f in BND4.Read(file).Files.Where(f=>f.Name.EndsWith(".fmg")))
 foreach(var r in FMG.Read(f.Bytes).Entries.Where(r=>keep(f.ID,r.ID)&&!string.IsNullOrWhiteSpace(r.Text)))text[(f.ID,r.ID)]=r.Text;
 text.TryAdd((11,2580000),"真·连星剑");
 foreach(var lang in new[]{"zhocn","zhotw","engus"}){
 var path=t+"/msg/"+lang+"/item_dlc02.msgbnd.dcx";var b=BND4.Read(path);
 foreach(var f in b.Files.Where(f=>text.Keys.Any(k=>k.Item1==f.ID))){
 var fm=FMG.Read(f.Bytes);
 fm.Entries.RemoveAll(r=>text.ContainsKey((f.ID,r.ID)));
 foreach(var kv in text.Where(k=>k.Key.Item1==f.ID))fm.Entries.Add(new FMG.Entry(kv.Key.Item2,kv.Value));
 fm.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));f.Bytes=fm.Write();
 }
 b.Compression=new DCX.DcxKrakCompressionInfo(1);
 b.Write(path);
 var visible=BND4.Read(path).Files.Where(f=>f.ID is 11 or 12 or 13).SelectMany(f=>FMG.Read(f.Bytes).Entries).Select(e=>e.ID).ToHashSet();
 if(!icons.Keys.All(visible.Contains))throw new Exception("Item names "+lang);
 }
 var extra=new Dictionary<string,List<string>>();
 void add(string n,string v){if(!extra.ContainsKey(n))extra[n]=new();extra[n].Add(v);}
 foreach(var (id,icon) in icons){
 var f=types.ContainsKey(id)?11:id<10000?13:12;
 var tag=f==11?"weapon":f==12?"armor":"talisman";
 string clean(int fid,int key)=>text.GetValueOrDefault((fid,key),"").Replace("\r","").Replace("\n","\\n").Replace("\t"," ");
 var name=clean(f,id);if(name=="")throw new Exception("Name "+id);
 if(f==11)add("weapon-types.tsv",id+"\t"+types[id]);
 if(id is 9610000 or 9620000)continue;
 var raw=id+(f-11)*268435456;
 var art=arts.GetValueOrDefault(id,-1);
 add("reward-details.tsv",string.Join("\t",raw,icon,name,clean(f+10,id),clean(f+14,id),"",clean(43,art)));
 foreach(var cat in new[]{"reward-catalog.txt","reward-catalog-v29.txt"})add(cat,$"{tag}|{id}|{name}");
 if(f==11)add("shop-catalog.txt",$"0|{id}|1800|{name}");
 }
 foreach(var (n,rows) in extra)File.WriteAllLines(t+"/"+n,File.ReadAllLines(t+"/"+n).Concat(rows));
}
}
