using HKLib.hk2018;
using HKLib.Serialization.hk2018.Binary;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using SoulsFormats;

// Developer tool. Build against TowerHavok and SFROOT, pass expansions, defs and output directory.
if (args.Length is < 3 or > 4) throw new ArgumentException("Expected expansions, defs, output, optional alternate SHS combo folder");
string Assets(string pack) => Path.Combine(args[0],pack,"scene-assets");
byte[] Graph(string pack) => BND4.Read(Path.Combine(Assets(pack),"chr/c0000.behbnd.dcx")).Files.Single(f=>f.ID==7000500).Bytes;
Directory.CreateDirectory(args[2]);
foreach (string pack in new[]{"erte-convergence","erte-convergence-shs"})
{
    bool shs = pack.EndsWith("-shs");
    if (args.Length == 4 && !shs) continue;
    string combo = args.Length == 4 ? args[3] : Path.Combine(args[0],pack);
    string assets = Path.Combine(combo, "scene-assets");
    var original = args.Length == 4
        ? BND4.Read(Path.Combine(assets,"chr/c0000.behbnd.dcx")).Files.Single(f=>f.ID==7000500).Bytes
        : Graph(shs ? "shs" : "erte");
    if (args.Length==4 && Hash(original) is "0A7CA2904AFB6285FB783EB4AD44F6E7F1679F8A4E10923D0C5F5A119F4BA6A7" or "B723F8C3F2BA5A18DDD7A3A146B3A757D8853358E0B662A7C9D6B7D32C4BBAF2")
    {
        // A 0.5 combined input may already contain the previous release's verified additions.
        var prior = Decode(original);
        var previousKeys = File.ReadLines(Path.Combine(args[2],pack+"-previous.tsv")).Select(l=>l.Split('\t'))
            .ToDictionary(p=>(string.Join('\t',p.Take(3)),p[3]),p=>short.Parse(p[4]));
        foreach (var sel in prior.OfType<CustomManualSelectorGenerator>())
            sel.m_generators.RemoveAll(c=>c is hkbClipGenerator clip &&
                previousKeys.Remove((Key(sel),clip.m_animationName),out var id) && id==clip.m_animationInternalId);
        original = Encode(prior.OfType<hkRootLevelContainer>().Single());
        if (previousKeys.Count!=0 || Hash(original)!="939F43FB46C6F66F1789CE8B9BE22A389AB86B72C548578AFF0CCB055066FA55")
            throw new InvalidDataException("SHS 0.5 source graph mismatch");
    }
    var objects = Decode(original);
    var root = objects.OfType<hkRootLevelContainer>().Single();
    if (!Encode(root).AsSpan().SequenceEqual(original)) throw new InvalidDataException("Lossy graph read");
    var target = new Moves(assets,args[1],new());
    var selectors = objects.OfType<CustomManualSelectorGenerator>().ToDictionary(Key);
    var clips = objects.OfType<hkbClipGenerator>().ToArray();
    int pool = objects.OfType<hkbBehaviorGraphStringData>().Single().m_animationNames.Count;
    var used = clips.Select(c=>c.m_animationInternalId).ToHashSet();
    var ids = clips.GroupBy(c=>c.m_animationName).Where(g=>g.Select(c=>c.m_animationInternalId).Distinct().Count()==1)
        .ToDictionary(g=>g.Key,g=>g.First().m_animationInternalId);
    var taken = clips.Select(c=>c.m_animationName).ToHashSet();
    var added = new Dictionary<(string,string),short>();
    // Keep every original ID including the sparse high range used by SHS.
    var free = Enumerable.Range(Math.Max(pool,22176),32768-Math.Max(pool,22176))
        .Select(i=>(short)i).Where(i=>!used.Contains(i)).GetEnumerator();
    bool Insert(CustomManualSelectorGenerator dest,hkbClipGenerator clip,string name)
    {
        var list = dest.m_generators;
        var template = list.Cast<hkbClipGenerator>().FirstOrDefault(c=>c.m_mode==clip.m_mode &&
            c.m_triggers==null && c.m_flags==0 && c.m_playbackSpeed==1);
        if (template==null) return false;
        if (!ids.TryGetValue(name,out short index))
        {
            if (taken.Contains(name)) return false;
            if (!free.MoveNext()) throw new InvalidDataException("No free clip IDs");
            ids[name]=index=free.Current;
        }
        var copy = new hkbClipGenerator();
        foreach (var field in typeof(hkbClipGenerator).GetFields())
            if (!field.IsStatic) field.SetValue(copy,field.GetValue(template));
        copy.m_name = name;
        copy.m_animationName = name;
        copy.m_animationInternalId = index;
        int at = list.FindIndex(1,c=>c is hkbClipGenerator g && string.CompareOrdinal(g.m_animationName,name)>0);
        list.Insert(at<0 ? list.Count : at,copy);
        added.Add((Key(dest),name),index);
        return true;
    }

    foreach (var donor in shs ? new[]{"erte","convergence"} : new[]{"convergence"})
    {
        var moves = File.ReadLines(Path.Combine(combo,"remaps.tsv"))
            .Select(l=>l.Split('\t')).Where(p=>p.Length==4 && p[0]==donor)
            .ToDictionary(p=>(p[1],int.Parse(p[2])),p=>int.Parse(p[3]));
        var source = new Moves(Assets(donor),args[1],moves);
        var decoded = Decode(Graph(donor));
        foreach (var sel in decoded.OfType<CustomManualSelectorGenerator>())
        {
            if (!selectors.TryGetValue(Key(sel),out var dest)) continue;
            var list = dest.m_generators;
            if (list.Count==0 || list.Any(c=>c is not hkbClipGenerator)) continue;
            var present = list.Cast<hkbClipGenerator>().Select(c=>c.m_animationName).ToHashSet();
            foreach (var clip in sel.m_generators.OfType<hkbClipGenerator>())
            {
                string name = clip.m_animationName;
                if (!Regex.IsMatch(name,@"^a\d{3}_\d{6}$") ||
                    !int.TryParse(name.AsSpan(5),out int id) || id != sel.m_animId) continue;
                int from = int.Parse(name[1..4]);
                int group = donor=="convergence" ? from switch {724=>979, 940=>990, _=>from} : from;
                if (group!=from) name = $"a{group:D3}_{id:D6}";
                if (present.Contains(name) || !target.Compatible(source,sel.m_offsetType.ToString(),from,group,id)) continue;
                if (clip.m_triggers!=null || clip.m_flags!=0 || clip.m_playbackSpeed!=1) throw new InvalidDataException(name);
                if (Insert(dest,clip,name)) present.Add(name);
            }
        }
        Console.WriteLine($"{pack} after {donor}: {added.Count} branches");
        if (donor != "convergence") continue;
        var actions = decoded.OfType<CustomManualSelectorGenerator>()
            .Where(s=>s.m_offsetType.ToString()=="SwordArtsCategory")
            .SelectMany(s=>s.m_generators.OfType<hkbClipGenerator>()).ToLookup(c=>c.m_animationName);
        var targets = selectors.Values.Where(s=>s.m_offsetType.ToString()=="SwordArtsCategory")
            .ToLookup(s=>(int)s.m_animId);
        foreach (var rule in ActionSlots.Rules)
        foreach (int k in rule.Offsets)
        {
            int id = ActionSlots.Target(rule.Group,k);
            string name = $"a{ActionSlots.Destination(rule.Group):D3}_{id:D6}";
            // Storm Dagger's enchanted no-FP timeline has no selector in the donor.
            int template = rule.Group==601 && k==115 ? 40005 : 40000+k;
            string sourceName = $"a{rule.Group:D3}_{template:D6}";
            var originals = actions[sourceName].ToArray();
            if (!target.SplitCompatible(source,rule.Group,k) || originals.Length == 0 || !targets.Contains(id) ||
                originals.Any(c=>c.m_triggers!=null || c.m_flags!=0 || c.m_playbackSpeed!=1 || c.m_mode!=originals[0].m_mode))
                throw new InvalidDataException($"Missing or incompatible original action: {name}");
            bool inserted = false;
            foreach (var dest in targets[id])
            {
                if (id==template && !decoded.OfType<CustomManualSelectorGenerator>()
                    .Any(s=>Key(s)==Key(dest) && s.m_generators.OfType<hkbClipGenerator>().Any(c=>c.m_animationName==sourceName))) continue;
                if (dest.m_generators.Count==0 || dest.m_generators.Any(c=>c is not hkbClipGenerator g || g.m_animationName==name) ||
                    !Insert(dest, originals[0],name))
                    throw new InvalidDataException($"Incompatible selector: {Key(dest)} {name}");
                inserted = true;
            }
            if (!inserted) throw new InvalidDataException($"Missing target selector: {name}");
        }
    }
    var data = Encode(root);
    var check = Decode(data);
    var missing = new Dictionary<(string,string),short>(added);
    foreach (var sel in check.OfType<CustomManualSelectorGenerator>())
        sel.m_generators.RemoveAll(c=>c is hkbClipGenerator clip &&
            missing.Remove((Key(sel),clip.m_animationName),out var id) && id==clip.m_animationInternalId);
    if (missing.Count!=0 || !Encode(check.OfType<hkRootLevelContainer>().Single()).AsSpan().SequenceEqual(original))
        throw new InvalidDataException("Selector round-trip failed");
    var names = added.Keys.Select(k=>k.Item2).Distinct().Order().ToArray();
    foreach (var first in new[]{40080,40085,40180,40185})
        for (int id=first;id<first+4;id++)
            if (added.Keys.Count(k=>k.Item2==$"a944_{id:000000}")!=2)
                throw new InvalidDataException($"Missing bow branches: {id}");
    foreach (string name in new[]{"a636_040010","a636_040015","a581_045000","a581_045010","a581_045100","a581_045110"})
        if (!names.Contains(name)) throw new InvalidDataException("Missing action: "+name);
    File.WriteAllLines(Path.Combine(args[2],pack+".tsv"),added.OrderBy(p=>p.Key).Select(p=>$"{p.Key.Item1}\t{p.Key.Item2}\t{p.Value}"));
    Console.WriteLine($"Verified {names.Length} clips, {added.Count} branches, {Hash(original)} -> {Hash(data)}");
    foreach (string prefix in new[]{"a944_04008","a944_04018","a636_04001","a581_045"})
        Console.WriteLine($"{prefix}: "+string.Join(",",names.Where(n=>n.StartsWith(prefix))));
    foreach (var (group,count) in new[]{(979,14),(990,16),(866,12),(899,16)})
    {
        int found = added.Keys.Where(k=>k.Item1.StartsWith("SwordArtsCategory\t") &&
            k.Item2.StartsWith($"a{group}_") && (group!=866 || int.Parse(k.Item2[5..])>=40050))
            .Select(k=>k.Item2).Distinct().Count();
        if (found!=count) throw new InvalidDataException($"Missing stance actions: {group} {found}/{count}");
    }
    var path=Path.Combine(args[2],pack+".br");
    Delta(original,data,path);
    var previousPath = Path.Combine(assets,"chr/c0000.behbnd.dcx");
    var previous = BND4.Read(previousPath).Files.Single(f=>f.ID==7000500).Bytes;
    if (!previous.AsSpan().SequenceEqual(original) && !previous.AsSpan().SequenceEqual(data))
    {
        Console.WriteLine($"Upgrade from {Hash(previous)}");
        Delta(previous,data,Path.Combine(args[2],pack+"-upgrade.br"));
    }
    Console.WriteLine($"Delta {new FileInfo(path).Length}");
}

static string Key(CustomManualSelectorGenerator s) => $"{s.m_offsetType}\t{s.m_animId}\t{s.m_name}";
static string Hash(byte[] bytes)=>Convert.ToHexString(SHA256.HashData(bytes));
static object[] Decode(byte[] data)=>new HavokBinarySerializer().ReadAllObjects(new MemoryStream(data)).Cast<object>().ToArray();
static byte[] Encode(hkRootLevelContainer root)
{
    using var stream = new MemoryStream();
    new HavokBinarySerializer().Write(root,stream);
    return stream.ToArray();
}

// Copy unchanged spans from the local primary graph. Only new bytes and offsets ship.
static void Delta(byte[] original, byte[] result, string path)
{
    using var file = File.Create(path);
    using var pack = new BrotliStream(file,CompressionLevel.SmallestSize);
    using var output = new BinaryWriter(pack);
    output.Write(result.Length);
    static int Bucket(byte[] b, int i) => (int)((BitConverter.ToUInt64(b,i)*11400714819323198485UL)>>42);
    var last = new int[1<<22];
    var prev = new int[original.Length/4+1];
    for (int i=0;i+8<=original.Length;i+=4)
    {
        int b = Bucket(original,i);
        prev[i/4]=last[b];
        last[b]=i+1;
    }
    void Literal(int from,int end)
    {
        if (from>=end) return;
        output.Write(from-end);
        output.Write(result,from,end-from);
    }
    int start=0;
    for (int i=0;i+8<=result.Length;)
    {
        int length=0, offset=0, tries=0;
        for (int j=last[Bucket(result,i)]-1;j>=0 && tries++<48;j=prev[j/4]-1)
        {
            int n=original.AsSpan(j).CommonPrefixLength(result.AsSpan(i));
            if (n>length) (length,offset)=(n,j);
            if (length>=512) break;
        }
        if (length<12) {i++; continue;}
        Literal(start,i);
        output.Write(length);
        output.Write(offset);
        start=i+=length;
    }
    Literal(start,result.Length);
}
