using SoulsFormats;

partial class Roster {
 // ERTE's long DS3 IDs are missing in some builds. Never strip prefixes globally:
 // some short IDs belong to unrelated vanilla effects.
 static void BossEffects(string definitions,string basis,string assets,string output){
  var ids=new HashSet<int>();
  var sfx=Path.Combine(assets,"sfx");
  void Load(BND4 bundle,HashSet<int> dest){
   foreach(var f in bundle.Files)
    if(f.Name.EndsWith(".fxr",StringComparison.OrdinalIgnoreCase)&&f.Bytes.Length>=16)
     dest.Add(BitConverter.ToInt32(f.Bytes,12));
  }
  foreach(var path in Directory.EnumerateFiles(sfx,"sfxbnd_commoneffects*.ffxbnd.dcx")){
   var bundle=BND4.Read(path);
   var rel=Path.Combine("sfx",Path.GetFileName(path));
   var original=Path.Combine(basis,rel);
   // Slim deltas replace binder slots by ID. The same slot can hold a different filename.
   if(File.Exists(original)){
    var names=bundle.Files.Select(f=>Path.GetFileName(f.Name)).ToHashSet(StringComparer.OrdinalIgnoreCase);
    var slots=bundle.Files.Select(f=>f.ID).ToHashSet();
    int added=0;
    foreach(var f in BND4.Read(original).Files){
     if(!names.Add(Path.GetFileName(f.Name)))continue;
     while(!slots.Add(f.ID))f.ID=checked(f.ID+20000);
     bundle.Files.Add(f);
     added++;
    }
    if(added>0){
     bundle.Files.Sort((a,b)=>a.ID.CompareTo(b.ID));
     Directory.CreateDirectory(Path.Combine(output,"sfx"));
     bundle.Compression=new DCX.DcxKrakCompressionInfo(1);
     bundle.Write(Path.Combine(output,rel));
     Console.WriteLine($"{rel}: restored {added} base files");
    }
   }
   Load(bundle,ids);
  }
  if(File.Exists(Path.Combine(assets,"chr/c9190.anibnd.dcx"))){
   var tables=new Tables(assets,definitions);
   var bullets=tables.Get("Bullet");
   var seen=new HashSet<int>();
   int changed=0;
   void Shot(int id){
    if(id<=0||!seen.Add(id)||!bullets.Rows.TryGetValue(id,out var row))return;
    foreach(var key in new[]{"sfxId_Bullet","sfxId_Hit"}){
     int old=N(row,key);
     if(ids.Contains(old))continue;
     int fx=old switch{
      613211 or 613216 or 613221 or 613241 or 613245 or 613282 or 613294=>637006,
      613222 or 613242 or 613246=>637030,
      613202 or 613206 or 613232 or 613236=>637014,
      613203 or 613207 or 613212 or 613217 or 613220 or 613223 or 613233 or 613237
       or 613243 or 613247 or 613250 or 613252 or 613283 or 613295=>637007,
      _=>0
     };
     if(fx==0)continue;
     if(!ids.Contains(fx))throw new InvalidDataException($"Missing projectile FXR {fx}");
     Set(row,key,fx);
     changed++;
    }
    Shot(N(row,"HitBulletID"));
    Shot(N(row,"intervalCreateBulletId"));
   }
   var family=N(tables.Get("NpcParam")[987009190],"behaviorVariationId");
   if(family<=0)throw new InvalidDataException("Invalid Crystal Sage behavior variation");
   foreach(var r in tables.Get("BehaviorParam").Rows.Values)
    if(r.ID%100000000/1000==family&&N(r,"refType")==1)Shot(N(r,"refId"));
   if(changed>0){
    bullets.Touch();
    Directory.CreateDirectory(output);
    tables.Save(Path.Combine(output,"regulation.bin"));
   }
   Console.WriteLine($"Crystal Sage projectile effects: {changed}");
  }
  Patch(8500,new(){[10630400]=630400,[10630403]=630403,[10630405]=630405});
  Patch(8580,new(){
   [10631690]=631690,[10631691]=631691,[10631605]=631605,[10631606]=631606,
   [10631615]=631615,[10631620]=631620,
   // Same-family substitutes for missing or colliding short IDs.
   [10631600]=631605,[10631601]=631606,[10631612]=631615,[10631640]=631620,[10631641]=631606
  });
  // Glintstone sorcerer charge, release and secondary flashes.
  Patch(9190,new(){
   [10613200]=637013,[10613201]=637005,[10613204]=637037,[10613205]=637005,
   [10613231]=637011,[10613235]=637011,[10613251]=637025,[10613252]=637025,
   [10613253]=637025,[10613270]=637045,[10613272]=637045
  });
  void Patch(int model,Dictionary<int,int> fallback){
   var rel=$"chr/c{model}.anibnd.dcx";
   var path=Path.Combine(assets,rel);
   if(!File.Exists(path))return;
   var local=Path.Combine(sfx,$"sfxbnd_c{model}.ffxbnd.dcx");
   var available=new HashSet<int>(ids);
   if(File.Exists(local))Load(BND4.Read(local),available);
   var bundle=BND4.Read(path);
   int count=0;
   foreach(var file in bundle.Files.Where(f=>f.Name.EndsWith(".tae"))){
    var tae=TAE.Read(file.Bytes);
    var before=count;
    foreach(var a in tae.Animations)
     foreach(var e in a.Events.Where(e=>e.Type is 96 or 118)){
      var data=e.GetParameterBytes(false);
      var id=BitConverter.ToInt32(data);
      if(!fallback.TryGetValue(id,out var replacement)||available.Contains(id))continue;
      if(!available.Contains(replacement))throw new InvalidDataException($"{rel}: missing FXR {replacement}");
      BitConverter.TryWriteBytes(data,replacement);
      e.SetParameterBytes(false,data,false);
      count++;
     }
    if(count!=before)file.Bytes=tae.Write();
   }
   Console.WriteLine($"Boss effects c{model}: {count} events");
   if(count==0)return;
   var dest=Path.Combine(output,rel);
   Directory.CreateDirectory(Path.GetDirectoryName(dest)!);
   bundle.Write(dest);
  }
 }
}
