using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Text;

if(args.Length!=7)throw new ArgumentException("Pools <pack> <source pack> <base assets> <donor> <defs> <output assets> <build|check|supplies|switch|motions>");
if(args[6]=="switch"){ChallengeSwitch.Build(Path.Combine(args[1],"scene-assets"),args[4],args[5],args[0]=="erte-convergence-shs");return;}
if(args[6]=="motions"){Motions.Build(Path.Combine(args[1],"scene-assets"),args[2],args[4],args[5]);SpellEvents.Build(Path.Combine(args[1],"scene-assets"),args[5],args[0]!="convergence");return;}
var ctx=new Pools(args[0],args[1],args[2],args[3],args[4],args[5]);
if(args[6]=="supplies"){ctx.BuildSupplies(args[3]);return;}
if(args[6]=="check"){ctx.Verify();return;}
if(args[6]!="build")throw new ArgumentException("Unknown operation");
ctx.Build();

sealed class Tables(string dir,string defs)
{
    readonly BND4 reg=RegulationDecryptor.DecryptERRegulation(Path.Combine(dir,"regulation.bin"));
    readonly Dictionary<string,Table> open=new();
    BinderFile Entry(string name)=>reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==name);
    public HashSet<int> IDs(string name)=>PARAM.Read(Entry(name).Bytes).Rows.Select(r=>r.ID).ToHashSet();
    public Table Get(string key,HashSet<int> keys=null)
    {
        if(open.TryGetValue(key,out var t))return t;
        string xml=key switch{"AtkParam_Npc"=>"AtkParam","SpEffectParam"=>"SpEffect","Bullet"=>"BulletParam","Magic"=>"MagicParam",_=>key};
        var p=PARAM.Read(Entry(key).Bytes);
        if(keys!=null)p.Rows.RemoveAll(r=>!keys.Contains(r.ID));
        p.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(defs,xml+".xml")));
        return open[key]=new Table(p,keys==null);
    }
    public void Save(string dest)
    {
        foreach(var (key,table) in open.Where(o=>o.Value.Dirty)){
            if(!table.Full || table.Rows.Count>65535)throw new InvalidDataException(key);
            var p=table.Param;
            p.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));
            Entry(key).Bytes=p.Write();
        }
        RegulationDecryptor.EncryptERRegulation(dest,reg);
        var check=RegulationDecryptor.DecryptERRegulation(dest);
        foreach(var file in check.Files)
            if(!reg.Files.Single(f=>f.Name==file.Name).Bytes.AsSpan().SequenceEqual(file.Bytes))
                throw new InvalidDataException("Failed regulation readback: "+file.Name);
    }
}
sealed class Table(PARAM param,bool full)
{
    public PARAM Param=>param;
    public bool Full=>full;
    public readonly Dictionary<int,PARAM.Row> Rows=param.Rows.ToDictionary(r=>r.ID);
    public bool Dirty{get;private set;}
    public void Touch(){Dirty=true;}
    public PARAM.Row this[int id]=>Rows.TryGetValue(id,out var r)?r:throw new InvalidDataException("Missing "+param.ParamType+" "+id);
    public PARAM.Row Add(PARAM.Row from,int id,string name=null)
    {
        if(!full)throw new InvalidOperationException("Read-only subset");
        var copy=new PARAM.Row(from){ID=id,Name=name??from.Name};
        if(!Rows.TryAdd(id,copy))throw new InvalidDataException("ID in use: "+param.ParamType+" "+id);
        param.Rows.Add(copy);
        Dirty=true;
        return copy;
    }
}
sealed partial class Pools
{
    readonly string pack,root,input,baseline,conv,defs,output;
    readonly bool hasErte,hasConv;
    readonly Dictionary<(string,int),int> remap=new();
    readonly Tables target;
    static int Number(PARAM.Row r,string f)=>Convert.ToInt32(r[f].Value);
    static void Set(PARAM.Row r,string f,object v)=>r[f].Value=Convert.ChangeType(v,r[f].Value.GetType());
    static void Require(bool ok,string reason){if(!ok)throw new InvalidDataException(reason);}
    public Pools(string id,string packDir,string main,string convergence,string xml,string stage)
    {
        (pack,root,baseline,conv,defs,output)=(id,packDir,main,convergence,xml,stage);
        input=Path.Combine(root,"scene-assets");
        hasConv=id.Split('-').Contains("convergence");
        hasErte=id.Split('-').Contains("erte");
        Require(hasErte||hasConv,"Unexpected pack");
        Require(!Path.GetFullPath(output).Equals(Path.GetFullPath(input),StringComparison.OrdinalIgnoreCase),"Use a separate stage");
        var map=Path.Combine(root,"remaps.tsv");
        if(File.Exists(map))foreach(var line in File.ReadLines(map)){
            var v=line.Split('\t');
            if(v[0]=="convergence")remap.Add((v[1],int.Parse(v[2])),int.Parse(v[3]));
        }
        target=new Tables(input,defs);
    }
    int Map(string key,int id)=>remap.GetValueOrDefault((key,id),id);
    string Dest(string name){
        var dest=Path.Combine(output,name);
        Directory.CreateDirectory(Path.GetDirectoryName(dest)!);
        return dest;
    }
    static string[] Read(string dir,string file)=>File.ReadAllLines(Path.Combine(dir,file));
    void Write(string name,IEnumerable<string> lines)=>File.WriteAllText(Dest(name),string.Join('\n',lines)+"\n",new UTF8Encoding(false));
    public void Build(){
        BuildShop();
        BuildEnemies();
        BuildMessages();
        BuildMaps();
        target.Save(Dest("regulation.bin"));
        Verify();
    }
    public void Verify(){
        VerifyShop();
        VerifyEnemies();
        VerifyMaps();
    }
}
