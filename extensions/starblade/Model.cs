using System.Numerics;
using SoulsFormats;

partial class Blade {
 public static void Model(string parts,string dst,string art,int index,bool melee=false){
  var item=melee?Melee.Items[index].Item:new[]{757,65,2880}[index];
  var model=melee?9960+index:9978-index;
  var info=File.ReadAllText($"{art}/{item}.txt").Trim().Split(' ');
  int w=int.Parse(info[1])/2,h=int.Parse(info[2])/2;
  var pixels=File.ReadAllBytes($"{art}/{item}.rgba");
  int Offset(int x,int y)=>(2*y*w*2+2*x)*4;
  bool Solid(int x,int y)=>x>=0&&x<w&&y>=0&&y<h&&pixels[Offset(x,y)+3]!=0;
  var (gx,gy,scale,angle)=melee?Melee.Items[index].Grip:index switch{
   0=>(3.6f,24f,.034f,.68f),1=>(2.7f,18.3f,.036f,.785398f),_=>(3.7f,21.5f,.035f,.785398f)};
  var X=new Vector3(MathF.Cos(angle),-MathF.Sin(angle),0);
  var Y=new Vector3(MathF.Sin(angle),MathF.Cos(angle),0);
  var Z=Vector3.UnitZ;
  if(item is 757 or 3018 or 3063){
   X.X=-X.X;Y.X=-Y.X;Z=-Z;
  }
  int grid=Math.Max(w,h)>32?64:32,size=grid*8;
  var albedo=new byte[size*size*4];
  var norm=new byte[albedo.Length];var metal=new byte[albedo.Length];
  var binder=BND4.Read(parts+"/wp_a_8031.partsbnd.dcx");
  var obj=binder.Files.Single(f=>f.ID==200);var t=binder.Files.Single(f=>f.ID==100);
  var fl=FLVER2.Read(obj.Bytes);
  var mesh=fl.Meshes.Single();var proto=mesh.Vertices[0];
  mesh.Vertices.Clear();
  var indices=new List<int>();
  void Face(Vector3 p,Vector3 u,Vector3 v,Vector3 tex){
   var n=Vector3.Normalize(Vector3.Cross(u,v));
   var start=mesh.Vertices.Count;
   foreach(var corner in new[]{p,p+u,p+u+v,p+v}){
    var vert=new FLVER.Vertex(proto){Position=corner,Normal=n};
    var tangent=Vector3.Normalize(u);
    vert.Tangents[0]=new Vector4(tangent,1);
    for(int k=0;k<vert.UVs.Count;k++)vert.UVs[k]=tex;
    mesh.Vertices.Add(vert);
   }
   indices.AddRange([start,start+1,start+2,start,start+2,start+3]);
  }
  int count=0;
  for(int y=0;y<h;y++)for(int x=0;x<w;x++){
   if(!Solid(x,y))continue;
   count++;
   int offset=Offset(x,y);
   for(int dy=0;dy<8;dy++)for(int dx=0;dx<8;dx++){
    int tile=4*((8*y+dy)*size+8*x+dx);
    Buffer.BlockCopy(pixels,offset,albedo,tile,4);
    norm[tile]=norm[tile+1]=128;norm[tile+2]=norm[tile+3]=255;
    metal[tile]=42;metal[tile+1]=118;metal[tile+2]=30;metal[tile+3]=255;
   }
   var uv=new Vector3((x+.5f)/grid,(y+.5f)/grid,0);
   var u=X*scale;var v=Y*scale;var z=Z*(item==1569?.024f:.036f);
   var p=(x-gx)*u+(y-gy)*v-z/2;
   Face(p+z,u,v,uv);Face(p,v,u,uv);
   if(!Solid(x-1,y))Face(p,z,v,uv);
   if(!Solid(x+1,y))Face(p+u,v,z,uv);
   if(!Solid(x,y-1))Face(p,u,z,uv);
   if(!Solid(x,y+1))Face(p+v,z,u,uv);
  }
  foreach(var faces in mesh.FaceSets){faces.Indices.Clear();faces.Indices.AddRange(indices);}
  var min=mesh.Vertices.Select(v=>v.Position).Aggregate(Vector3.Min);
  var max=mesh.Vertices.Select(v=>v.Position).Aggregate(Vector3.Max);
  fl.Header.BoundingBoxMin=min;fl.Header.BoundingBoxMax=max;
  foreach(var d in fl.Dummies){
   if(d.ReferenceID is 100 or 301)d.Position=new Vector3(0,min.Y+.04f,0);
   if(d.ReferenceID==130)d.Position=new Vector3(0,min.Y*.62f,0);
  }
  if(melee){
   var start=fl.Dummies.Single(d=>d.ReferenceID==300);
   start.Position=new Vector3(0,MathF.Max(min.Y*.23f,-.24f),0);
  }
  var tex=TPF.Read(t.Bytes);
  var header=tex.Textures.Single(q=>q.Name.EndsWith("_a")).Bytes;
  foreach(var a in tex.Textures){
   a.Name=a.Name.Replace("8031",model.ToString());
   a.Mipmaps=1;
   a.Bytes=Dds(header,a.Name[^1] switch{'a'=>albedo,'m'=>metal,'n'=>norm,_=>throw new Exception(a.Name)},size);
  }
  foreach(var m in fl.Materials)foreach(var a in m.Textures)a.Path=a.Path.Replace("8031",model.ToString());
  foreach(var file in binder.Files)file.Name=file.Name.Replace("8031",model.ToString());
  obj.Bytes=fl.Write();t.Bytes=tex.Write();
  Directory.CreateDirectory(dst+"/parts");
  foreach(var lod in new[]{"","_l"}){
   var path=$"{dst}/parts/wp_a_{model}{lod}.partsbnd.dcx";
   binder.Write(path);
   var check=BND4.Read(path);
   var m=FLVER2.Read(check.Files.Single(f=>f.ID==200).Bytes).Meshes.Single();
   var images=TPF.Read(check.Files.Single(f=>f.ID==100).Bytes);
   if(images.Textures.Count!=3||m.Vertices.Count!=mesh.Vertices.Count||m.FaceSets.Any(f=>!f.Indices.SequenceEqual(indices))||
    m.Vertices.Zip(mesh.Vertices).Any(v=>Vector3.Distance(v.First.UVs[0],v.Second.UVs[0])>.003f))throw new Exception(path);
  }
  Console.WriteLine($"{item} -> {model}: {count} opaque cells, {mesh.Vertices.Count} vertices, {indices.Count/3} triangles. {min} to {max}");
 }
}
