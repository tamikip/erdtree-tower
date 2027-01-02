using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Text;

static class ProfileAssets {
 const string Table="convergence-armor-passives.tsv", Material="material/allmaterial.matbinbnd.dcx";
 static readonly StringComparer Names=StringComparer.OrdinalIgnoreCase;

 public static void Run(string root,string pack,bool repair,string defs,IEnumerable<string> donors){
  var sources=donors.Concat(new[]{Environment.GetEnvironmentVariable("TOWER_CONVERGENCE_SOURCE"),Environment.GetEnvironmentVariable("TOWER_ERTE_SOURCE")})
   .Where(p=>!string.IsNullOrWhiteSpace(p)&&Directory.Exists(p)).Select(Path.GetFullPath).Distinct(Names).Where(p=>!Names.Equals(p,Path.GetFullPath(root))).ToArray();
  var packs=pack.Split('-');
  bool conv=packs.Contains("convergence"),erte=packs.Contains("erte");
  if(!conv&&!erte)throw new ArgumentException("Expected a Convergence or ERTE profile");
  if(conv) HiddenRoad(root,pack!="convergence",repair);
  string[] armor=conv?Armor(root,sources,repair):null;
  Materials(root,sources,repair,conv,erte);
  if(erte) BossNames(root,repair);
  if(erte){
   CurvedSword.Apply(root,defs,repair);
   ErteRipostes.Apply(root,defs,repair);
  }
  if(conv){
   WeaponForms.Apply(root,defs,repair);
   SpellDamage.Apply(root,defs,repair);
  }
  if(erte&&conv){
   SharedActions.Apply(root,defs,sources,repair);
   SplitActions.Apply(root,sources,repair);
   CombatGraph.Apply(root,pack,repair);
   ProfileIcons.Apply(root,defs,repair);
  }
  if(armor!=null){
   string path=Path.Combine(root,Table);
   if(!File.Exists(path)||!File.ReadLines(path).SequenceEqual(armor))
    Replace(path,tmp=>{
     File.WriteAllLines(tmp,armor,new UTF8Encoding(false));
     if(!File.ReadLines(tmp).SequenceEqual(armor))throw new IOException("Armor readback failed");
    });
  }
 }

 internal static void Replace(string path,Action<string> write){
  string tmp=path+"."+Guid.NewGuid().ToString("N")+".tmp";
  try{write(tmp);File.Move(tmp,path,true);}finally{File.Delete(tmp);}
 }

 static void HiddenRoad(string root,bool combined,bool repair){
  const string manifest="hidden-road-resources.txt";
  static string[] Lines(string name){
   using var reader=new StreamReader(typeof(ProfileAssets).Assembly.GetManifestResourceStream(name));
   return reader.ReadToEnd().Split(['\r','\n'],StringSplitOptions.RemoveEmptyEntries);
  }
  var profile=combined?"combined":"convergence";
  var variant=Lines("HiddenRoadEvents.tsv").Select(l=>l.Split('\t')).Single(v=>v[0]==profile)[1];
  var rows=Lines(manifest);
  int index=Array.FindIndex(rows,r=>r.Split('|')[0]==variant.Split('|')[0]);
  if(index<0)throw new InvalidDataException("Unknown hidden road event");
  rows[index]=variant;
  foreach(var row in rows){
   var file=row.Split('|')[0];
   var bytes=File.ReadAllBytes(Path.Combine(root,file));
   ulong hash=0xcbf29ce484222325;
   foreach(byte b in bytes)hash=unchecked((hash^b)*0x100000001b3);
   if($"{file}|{bytes.Length}|{hash:x16}"!=row)throw new InvalidDataException($"Hidden road resource mismatch: {file}");
  }
  var path=Path.Combine(root,manifest);
  if(File.Exists(path)&&File.ReadAllLines(path).SequenceEqual(rows))return;
  if(!repair)throw new InvalidDataException("Hidden road manifest mismatch");
  Replace(path,tmp=>File.WriteAllLines(tmp,rows,new UTF8Encoding(false)));
 }

 static void BossNames(string root,bool repair){
  using var reader=new StreamReader(typeof(ProfileAssets).Assembly.GetManifestResourceStream("encounters.tsv"));
  var bosses=reader.ReadToEnd().Split('\n').Select(l=>l.TrimEnd('\r').Split('|'))
   .Where(p=>p.Length>=11&&p[0]=="erte"&&p[2]=="boss").ToDictionary(p=>p[3]);
  void Sync(string name,int model,bool actors){
   string path=Path.Combine(root,name);
   if(!File.Exists(path))return;
   var rows=File.ReadAllLines(path);
   bool changed=false;
   for(int i=0;i<rows.Length;i++){
    var p=rows[i].Split('|');
    if(p.Length<=model||!bosses.TryGetValue(p[model],out var boss))continue;
    if(actors){
     if(p.Length!=6||p[2]!="boss"||p[4]!=boss[10])continue;
     if(p[3]==boss[8]&&p[5]==boss[9])continue;
     p[3]=boss[8];p[5]=boss[9];
    }else{
     if(p.Length<11||p[4]!=boss[4]||p[5]!=boss[5]||p[7]==boss[8])continue;
     p[7]=boss[8];
    }
    if(!repair)throw new InvalidDataException($"Outdated boss name in {name} for {boss[3]}");
    rows[i]=string.Join('|',p);
    changed=true;
   }
   if(changed)Replace(path,tmp=>File.WriteAllLines(tmp,rows,new UTF8Encoding(false)));
  }
  Sync("expansion-encounters.tsv",0,true);
  Sync("boss-pool.txt",3,false);
 }

 static string[] Armor(string root,string[] sources,bool repair){
  var reg=RegulationDecryptor.DecryptERRegulation(Path.Combine(root,"regulation.bin"));
  HashSet<int> Ids(string table)=>PARAM.Read(reg.Files.Single(f=>Path.GetFileName(f.Name)==table+".param").Bytes).Rows.Select(r=>r.ID).ToHashSet();
  var armor=Ids("EquipParamProtector");
  var effects=Ids("SpEffectParam");
  var remap=new Dictionary<int,int>();
  string moves=Path.Combine(root,"..","remaps.tsv");
  if(File.Exists(moves))foreach(var line in File.ReadLines(moves)){
   var p=line.Split('\t');
   if(p.Length==4&&p[0]=="convergence"&&p[1]=="SpEffectParam")remap.Add(int.Parse(p[2]),int.Parse(p[3]));
  }
  static Dictionary<int,string[]> Load(IEnumerable<string> lines)=>lines.Where(s=>!string.IsNullOrWhiteSpace(s)&&!s.StartsWith('#'))
   .Select(s=>s.Split('\t')).ToDictionary(p=>int.Parse(p[0]));
  using var reader=new StreamReader(typeof(ProfileAssets).Assembly.GetManifestResourceStream("ConvergenceArmor.tsv"));
  var required=Load(reader.ReadToEnd().Split('\n').Select(l=>l.TrimEnd('\r')));
  string path=Path.Combine(root,Table);
  var rows=File.Exists(path)?Load(File.ReadLines(path)):new Dictionary<int,string[]>();
  var captions=new Dictionary<int,string[]>();
  if(repair)foreach(string donor in sources.Select(p=>Path.Combine(p,Table)).Where(File.Exists))
   foreach(var (id,r) in Load(File.ReadLines(donor)))if(r.Length==4)captions.TryAdd(id,r);
  foreach(var (id,p) in required){
   var mapped=string.Join(",",p[1].Split(',').Select(int.Parse).Select(sp=>remap.GetValueOrDefault(sp,sp)));
   rows.TryGetValue(id,out var row);
   if(row==null||row.Length<2||row[1]!=mapped){
    if(!repair)throw new InvalidDataException($"Missing or inconsistent {Table} row {id}, expected {mapped}");
    row=rows[id]=new[]{p[0],mapped,row?.ElementAtOrDefault(2)??"",row?.ElementAtOrDefault(3)??""};
   }
   if(repair&&captions.TryGetValue(id,out var cap)){
    if(row.Length==2)row=rows[id]=new[]{row[0],mapped,"",""};
    if(row.Length==4)for(int col=2;col<4;col++)if(string.IsNullOrEmpty(row[col]))row[col]=cap[col];
   }
  }
  foreach(var (id,r) in rows)
   if(!armor.Contains(id)||r.Length is <2 or >4||!r[1].Split(',').Select(int.Parse).All(sp=>sp>0&&effects.Contains(sp)))
    throw new InvalidDataException($"Invalid Convergence armor reference: {id}");
  Console.WriteLine($"Verified {rows.Count} armor passives");
  return repair?rows.OrderBy(r=>r.Key).Select(r=>string.Join("\t",r.Value)).ToArray():null;
 }

 static void Materials(string root,string[] sources,bool repair,bool conv,bool erte){
  var required=new HashSet<string>(Names);
  // Dependency list from the FLVER scan. Skip uninstalled variants and avoid unpacking their texture banks.
  using var reader=new StreamReader(typeof(ProfileAssets).Assembly.GetManifestResourceStream("ProfileMaterials.tsv"));
  while(reader.ReadLine() is string line){
   var p=line.Split('\t');
   if(!(p[0]=="convergence"?conv:erte))continue;
   var path=Path.Combine(root,p[1]);
   if(File.Exists(path)||File.Exists(path.Replace(".partsbnd.","_l.partsbnd.")))required.UnionWith(p.Skip(2));
  }
  if(required.Count==0)return;
  string target=Path.Combine(root,Material);
  var dest=BND4.Read(target);
  string Key(BinderFile file)=>Path.GetFileNameWithoutExtension(file.Name);
  bool Active(BinderFile f)=>!f.Name.Contains("@Backup",StringComparison.OrdinalIgnoreCase);
  var missing=new HashSet<string>(required,Names);
  foreach(var file in dest.Files.Where(Active))if(missing.Remove(Key(file)))MATBIN.Read(file.Bytes);
  int count=missing.Count;
  if(count>0&&repair){
   int next=dest.Files.Max(f=>f.ID)+1;
   foreach(var path in sources.Select(p=>Path.Combine(p,Material)).Where(File.Exists)){
    foreach(var file in BND4.Read(path).Files.Where(Active)){
     if(!missing.Remove(Key(file)))continue;
     MATBIN.Read(file.Bytes);
     file.ID=next++;
     dest.Files.Add(file);
    }
    if(missing.Count==0)break;
   }
  }
  if(missing.Count>0)throw new InvalidDataException($"Missing {missing.Count} materials including {string.Join(", ",missing.Take(4))}. Supply the original mod or a repaired main profile.");
  if(count>0)Replace(target,tmp=>{
   dest.Write(tmp);
   var check=BND4.Read(tmp);
   if(check.Files.Count!=dest.Files.Count||!required.IsSubsetOf(check.Files.Where(Active).Select(Key)))throw new IOException("Material readback failed");
  });
  Console.WriteLine($"Verified {required.Count} materials, restored {count}");
 }
}
