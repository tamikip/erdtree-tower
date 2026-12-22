using SoulsFormats;
using System.Reflection;

// Main ships its own cast motions (behavior graph + c0000 animation tables). An expansion replaces them with
// the original mod's player files, so main spells cast with those motions would do nothing. Take them out of
// the reward pool unless the pack happens to carry the same motion table.
static class Motions
{
    const string Player="chr/c0000.anibnd.dcx",Catalog="reward-catalog.txt";
    static HashSet<int> Extra(){
        using var f=Assembly.GetExecutingAssembly().GetManifestResourceStream("Pools.motions.txt");
        using var r=new StreamReader(f!);
        return r.ReadToEnd().Split('\n',StringSplitOptions.RemoveEmptyEntries|StringSplitOptions.TrimEntries)
            .Where(l=>!l.StartsWith('#')).Select(int.Parse).ToHashSet();
    }
    static Dictionary<int,byte[]> Tables(string dir){
        var found=new Dictionary<int,byte[]>();
        foreach(var f in BND4.Read(Path.Combine(dir,Player)).Files){
            string name=f.Name.Split('\\','/')[^1];
            if(name.Length>5&&name[0]=='a'&&name.EndsWith(".tae")&&int.TryParse(name[1..^4],out int id))found[id]=f.Bytes;
        }
        return found;
    }
    public static void Build(string input,string main,string defs,string output){
        if(Path.GetFullPath(input).Equals(Path.GetFullPath(output),StringComparison.OrdinalIgnoreCase))throw new InvalidDataException("Use a separate stage");
        var extra=Extra();
        var own=Tables(main);
        int present=extra.Count(own.ContainsKey);
        if(present!=0&&present!=extra.Count)throw new InvalidDataException("Outdated motions.txt");
        var staged=Tables(input);
        bool Usable(int table)=>staged.TryGetValue(table,out var bytes)&&(!extra.Contains(table)||bytes.AsSpan().SequenceEqual(own[table]));
        var spells=new Tables(main,defs).Get("Magic");
        // Judge main's full catalog, so a combination built from already filtered packs still lists every spell.
        var dropped=new Dictionary<string,int>();
        foreach(var line in File.ReadAllLines(Path.Combine(main,Catalog))){
            var v=line.Split('|');
            if(v[0] is not ("sorcery" or "incantation"))continue;
            int table=400+Convert.ToInt32(spells[int.Parse(v[1])]["refType"].Value);
            if(!Usable(table))dropped.Add(line,table);
        }
        var rows=File.ReadAllLines(Path.Combine(input,Catalog));
        var kept=rows.Where(l=>!dropped.ContainsKey(l)).ToArray();
        Directory.CreateDirectory(output);
        File.WriteAllText(Path.Combine(output,Catalog),string.Join('\n',kept)+"\n");
        File.WriteAllText(Path.Combine(output,"dropped-spells.tsv"),string.Concat(dropped.Select(d=>$"{d.Key.Split('|')[1]}\t{d.Key.Split('|')[2]}\ta{d.Value}\n")));
        Console.WriteLine($"Cast motions: {dropped.Count} main spells unavailable, {rows.Length-kept.Length} removed, {kept.Length} rewards kept.");
    }
}
