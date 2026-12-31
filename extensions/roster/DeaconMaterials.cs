using SoulsFormats;
using System.Security.Cryptography;

partial class Roster {
 // Only these three donor FLVERs still use DS3 material slots and vertex streams.
 static void DeaconMaterials(string assets,string output){
  const string model=".chrbnd.dcx";
  string PathOf(int id,string suffix)=>Path.Combine(assets,"chr",$"c{id}{suffix}");
  BND4 Load(int id,string suffix)=>BND4.Read(PathOf(id,suffix));
  void Save(int id,string suffix,BND4 b){
   var dir=Directory.CreateDirectory(Path.Combine(output,"chr"));
   var path=Path.Combine(dir.FullName,$"c{id}{suffix}");
   var temp=path+"."+Guid.NewGuid().ToString("N");
   try{
    b.Write(temp);
    var check=BND4.Read(temp);
    Check(check.Files.Count==b.Files.Count&&check.Files.Zip(b.Files).All(p=>p.First.ID==p.Second.ID&&p.First.Bytes.AsSpan().SequenceEqual(p.Second.Bytes)),"Deacon binder "+path);
    File.Move(temp,path,true);
   }finally{File.Delete(temp);}
  }
  FLVER2 standard=null;
  foreach(var (id,hash) in new[]{
   (9385,"7961695A13A8F221587F2D12E812E080944A1E2BFB4A94400AD1F1396CCBEFAB"),
   (9386,"EEBC9F6FAEFE26004850D18DA1C8A336E82F5A689729C093BC247C45A8667316"),
   (9387,"B69BE7F2E4B811CCA943A7699225FF9187EA6A702AB1477395B804B26D1F141D")}){
   if(!File.Exists(PathOf(id,model)))continue;
   var b=Load(id,model);
   var f=b.Files.SingleOrDefault(x=>x.ID==200);
   if(f==null||Convert.ToHexString(SHA256.HashData(f.Bytes))!=hash)continue;
   standard??=FLVER2.Read(Load(9381,model).Files.Single(x=>x.ID==200).Bytes);
   var family=Load(id-4,model);
   var rig=FLVER2.Read(family.Files.Single(x=>x.ID==200).Bytes);
   var skin=FLVER2.Read(f.Bytes);
   Check(rig.Header.Version==0x2001A&&rig.Skeletons!=null&&standard.BufferLayouts.Count==1,"Unexpected deacon rig");
   var bones=rig.Nodes.Select((n,i)=>(n.Name,i)).ToDictionary(x=>x.Name,x=>x.i);
   // Some twist bones are present by name but disabled in the ER rig.
   var active=rig.Meshes.SelectMany(m=>m.Vertices).SelectMany(v=>Enumerable.Range(0,4)
    .Where(i=>v.BoneWeights[i]>0).Select(i=>v.BoneIndices[i])).ToHashSet();
   int Bind(int index){
    for(int i=index;i>=0;i=skin.Nodes[i].ParentIndex)
     if(bones.TryGetValue(skin.Nodes[i].Name,out var bone)&&active.Contains(bone))return bone;
    throw new InvalidDataException($"No active c{id} bone for {skin.Nodes[index].Name}");
   }
   foreach(var mesh in skin.Meshes){
    Check(mesh.UseBoneWeights&&mesh.BoneIndices.Count==0,"Unexpected deacon skinning");
    mesh.NodeIndex=bones.GetValueOrDefault(skin.Nodes[mesh.NodeIndex].Name,rig.Meshes[0].NodeIndex);
    mesh.VertexBuffers=[new FLVER2.VertexBuffer(0)];
    foreach(var v in mesh.Vertices){
     for(int i=0;i<4;i++)v.BoneIndices[i]=v.BoneWeights[i]>0?Bind(v.BoneIndices[i]):0;
     v.Tangents.RemoveAt(1);
    }
   }
   skin.Header=rig.Header;skin.Nodes=rig.Nodes;skin.Dummies=rig.Dummies;skin.Skeletons=rig.Skeletons;
   skin.BufferLayouts=standard.BufferLayouts;skin.GXLists=standard.GXLists;
   for(int i=0;i<skin.Materials.Count;i++){
    var mat=skin.Materials[i];
    var key=Path.GetFileNameWithoutExtension(mat.Textures[0].Path)[6..^2];
    var src=standard.Materials[key switch{"candler_02"=>0,"candler_03"=>1,"WP_A_0216"=>5,_ when key.StartsWith("head_")=>3,_=>2}];
    mat.MTD=src.MTD;mat.GXIndex=src.GXIndex;mat.Index=i;
    mat.Textures=src.Textures.Select(t=>new FLVER2.Texture{
     Path=$"c{id}_{key}_{t.Path[^5]}.tif",ParamName=t.ParamName,TilingScale=t.TilingScale,
     TilingTypeU=t.TilingTypeU,TilingTypeV=t.TilingTypeV,Unk14=t.Unk14,Unk18=t.Unk18,Unk1C=t.Unk1C
    }).ToList();
   }
   f.Bytes=skin.Write();
   var parsed=FLVER2.Read(f.Bytes);
   Check(parsed.Skeletons!=null&&parsed.Meshes.Select(m=>m.Vertices.Count).SequenceEqual(skin.Meshes.Select(m=>m.Vertices.Count))
    &&parsed.Materials.All(m=>m.MTD=="c[amsn]_e.matxml"&&m.Textures.Count==3)
    &&parsed.Meshes.SelectMany(m=>m.Vertices).All(v=>Enumerable.Range(0,4).All(i=>v.BoneWeights[i]==0||active.Contains(v.BoneIndices[i]))),"Deacon mesh readback");
   // The legacy cloth controller targets the old skeleton and split streams.
   b.Files.RemoveAll(x=>x.ID==700);
   b.Files.Single(x=>x.ID==1200).Bytes=family.Files.Single(x=>x.ID==1200).Bytes;
   foreach(var level in new[]{"h","l"}){
    var suffix=$"_{level}.texbnd.dcx";
    var tex=Load(id,suffix);
    var file=tex.Files.Single(x=>x.ID==100);
    var tpf=TPF.Read(file.Bytes);
    var shared=TPF.Read(Load(id-4,suffix).Files.Single(x=>x.ID==100).Bytes);
    var originals=tpf.Textures.ToDictionary(t=>t.Name[6..],StringComparer.OrdinalIgnoreCase);
    tpf.Textures.Clear();
    foreach(var entry in shared.Textures){
     var key=entry.Name[6..];
     var t=originals.GetValueOrDefault(key,entry);
     t.Name=$"c{id}_{key}";
     tpf.Textures.Add(t);
    }
    file.Bytes=tpf.Write();
    var names=TPF.Read(file.Bytes).Textures.Select(t=>t.Name).ToHashSet(StringComparer.OrdinalIgnoreCase);
    Check(parsed.Materials.SelectMany(m=>m.Textures).All(t=>names.Contains(Path.GetFileNameWithoutExtension(t.Path)+(level=="l"?"_l":""))),$"Missing c{id} {level} texture");
    Save(id,suffix,tex);
   }
   Save(id,model,b);
   Console.WriteLine($"Adapted c{id} deacon: {parsed.Meshes.Count} meshes, high and low textures");
  }
 }
}
