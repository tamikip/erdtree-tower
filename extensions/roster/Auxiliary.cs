using SoulsFormats;
using System.Numerics;
using System.Text.RegularExpressions;
partial class Roster {
 static void MergeEmitter(string dir,string path,int owner){
  var helper=owner+1;
  var b=BND4.Read($"{dir}/chr/c{owner}.anibnd.dcx");
  var file=b.Files.Single(f=>f.Name.EndsWith(".tae"));
  var events=TAE.Read(file.Bytes);
  var from=BND4.Read($"{dir}/chr/c{helper}.anibnd.dcx");
  var source=TAE.Read(from.Files.Single(f=>f.Name.EndsWith(".tae")).Bytes);
  var emitter=source.Animations.Single(a=>a.ID==3000).Events.Single(e=>e.Type==2);
  var data=emitter.GetParameterBytes(false);
  var orb=owner==9300;
  Check(BitConverter.ToInt32(data,8)==(orb?700:300),"Unknown emitter "+helper);
  int anchor=orb?1:7,slot=orb?799:300,animation=orb?3005:3007;
  var parent=events.Animations.Single(a=>a.ID==animation);
  var template=events.Animations.SelectMany(a=>a.Events).First(e=>e.Type==2&&BitConverter.ToInt32(e.GetParameterBytes(false))==anchor);
  var shot=template.GetClone(false);
  var payload=template.GetParameterBytes(false).ToArray();
  BitConverter.GetBytes(slot).CopyTo(payload,8);
  shot.SetParameterBytes(false,payload,false);
  float offset=orb?0:parent.Events.First(e=>e.Type==1).StartTime;
  shot.StartTime=offset+emitter.StartTime;shot.EndTime=offset+emitter.EndTime;
  Check(parent.Events.All(e=>e.Type!=2),"Existing shot "+animation);
  int index=parent.Events.FindIndex(e=>e.StartTime>shot.StartTime);
  parent.Events.Insert(index<0?parent.Events.Count:index,shot);
  file.Bytes=events.Write();
  b.Write(path);
  var read=TAE.Read(BND4.Read(path).Files.Single(f=>f.Name.EndsWith(".tae")).Bytes);
  var merged=read.Animations.Single(a=>a.ID==animation).Events.Single(e=>e.Type==2);
  Check(merged.GetParameterBytes(false).SequenceEqual(payload)&&merged.StartTime==shot.StartTime,"Emitter readback "+helper);
 }
 static void Duelist(string dir,string path){
  var b=BND4.Read($"{dir}/chr/c2035.chrbnd.dcx");
  var flver=b.Files.Single(f=>f.ID==200);
  var rig=FLVER2.Read(flver.Bytes);
  var skin=FLVER2.Read(BND4.Read($"{dir}/chr/c8903.chrbnd.dcx").Files.Single(f=>f.ID==200).Bytes);
  Check(skin.Nodes.Count==776&&rig.Nodes.Count==401,"Unsupported duelist skeleton");
  var indices=rig.Nodes.Select((n,i)=>(n.Name,i)).GroupBy(p=>p.Name).ToDictionary(g=>g.Key,g=>g.First().i);
  int Bone(int i){
   while(i>=0){
    if(indices.TryGetValue(skin.Nodes[i].Name,out int dest))return dest;
    i=skin.Nodes[i].ParentIndex;
   }
   return indices["Pelvis"];
  }
  var mapping=Enumerable.Range(0,skin.Nodes.Count).Select(Bone).ToArray();
  const float scale=0.875f;
  skin.Meshes.RemoveAll(mesh=>mesh.MaterialIndex is 8 or 9 or 12 or 13 or 14);
  foreach(var mesh in skin.Meshes){
   Check(mesh.BoneIndices.Count==0&&mesh.UseBoneWeights,"Duelist mesh layout");
   mesh.NodeIndex=indices.GetValueOrDefault(skin.Nodes[mesh.NodeIndex].Name,rig.Meshes[0].NodeIndex);
   foreach(var vert in mesh.Vertices){
    vert.Positions[0]*=scale;
    for(int i=0;i<4;i++)vert.BoneIndices[i]=vert.BoneWeights[i]>0?mapping[vert.BoneIndices[i]]:0;
   }
   if(mesh.BoundingBox!=null){
    mesh.BoundingBox.Min*=scale;mesh.BoundingBox.Max*=scale;
   }
  }
  foreach(var material in skin.Materials)material.Name=Regex.Replace(material.Name,@"^#\d+#_?","");
  skin.Nodes=rig.Nodes;skin.Dummies=rig.Dummies;skin.Skeletons=rig.Skeletons;
  skin.Header.BoundingBoxMin*=scale;skin.Header.BoundingBoxMax*=scale;
  flver.Bytes=skin.Write();
  foreach(var file in b.Files){file.Name=file.Name.Replace("c2035","c8903");if(file.ID!=200)Rename(file.Bytes,"c2035","c8903");}
  b.Write(path);
  var result=FLVER2.Read(BND4.Read(path).Files.Single(f=>f.ID==200).Bytes);
  Check(result.Meshes.Count==24&&result.Nodes.Count==rig.Nodes.Count&&result.Dummies.Count==rig.Dummies.Count,"Duelist rig");
  Check(result.Meshes.All(m=>m.Vertices.All(v=>Enumerable.Range(0,4).All(i=>v.BoneIndices[i]>=0&&v.BoneIndices[i]<result.Nodes.Count))),"Duelist bone index");
 }
}
