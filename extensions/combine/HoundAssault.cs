using SoulsFormats;
using System.Security.Cryptography;
using Header = SoulsFormats.TAE.Animation.AnimMiniHeader;

static class HoundAssault
{
    const int Followup = 636316012;
    const string SourceMotion = "a624_040000.hkx";
    const string PrivateMotion = "a636_316012.hkx";
    const string Events = "a636.tae";

    static BinderFile Entry(BND4 archive, string name) =>
        archive.Files.Single(f => Path.GetFileName(f.Name) == name);

    public static void Apply(string source, string target)
    {
        string events = "/chr/c0000.anibnd.dcx", motions = "/chr/c0000_a9x.anibnd.dcx";
        var donor = Entry(BND4.Read(source + events), Events);
        if (Convert.ToHexString(SHA256.HashData(donor.Bytes)) != "14956B7F04BD5CA9B0897D31107C472A7F5F1CF934D2759B2FD81C2AF3324F78")
            throw new InvalidDataException("Unsupported Convergence Hound Assault");
        var art = TAE.Read(donor.Bytes);
        var player = BND4.Read(target + events);
        var file = Entry(player, Events);
        var current = TAE.Read(file.Bytes);
        var shared = BND4.Read(source + motions);
        var output = BND4.Read(target + motions);
        foreach (var name in new[] {"a636_316001.hkx","a636_316010.hkx"})
            if (!Entry(shared,name).Bytes.AsSpan().SequenceEqual(Entry(output,name).Bytes))
                throw new InvalidDataException("Missing Hound Assault motion: " + name);

        // Keep the existing a624 routine for its other users. Only the two R2 variants use the copy.
        var follow = Entry(shared,SourceMotion);
        var matches = output.Files.Where(f => f.ID == 1000000000 + Followup || Path.GetFileName(f.Name) == PrivateMotion).ToArray();
        if (matches.Length == 0)
        {
            var name = follow.Name.Replace(SourceMotion,PrivateMotion);
            output.Files.Add(new BinderFile(follow.Flags,1000000000 + Followup,name,follow.Bytes));
            output.Files.Sort((a,b) => a.ID.CompareTo(b.ID));
        }
        else if (matches.Length != 1 || matches[0].ID != 1000000000 + Followup ||
                 Path.GetFileName(matches[0].Name) != PrivateMotion || !matches[0].Bytes.AsSpan().SequenceEqual(follow.Bytes))
            throw new InvalidDataException("Private Hound Assault motion ID in use");
        foreach (int id in new[]{40010,40015})
        {
            var h=(Header.Standard)art.Animations.Single(a => a.ID == id).MiniHeader;
            if(!h.ImportsHKX || h.ImportHKXSourceAnimID != 624040000)
                throw new InvalidDataException("Unexpected R2 reference");
            h.ImportHKXSourceAnimID=Followup;
        }

        // ERTE has no equipped art 36 in this build. Retain all non-overlapping entries.
        var ids=art.Animations.Select(a=>a.ID).ToHashSet();
        current.Animations.RemoveAll(a=>ids.Contains(a.ID));
        current.Animations.AddRange(art.Animations);
        current.Animations.Sort((a,b)=>a.ID.CompareTo(b.ID));
        var data=current.Write();
        if(!file.Bytes.AsSpan().SequenceEqual(data))
        {
            TAE.Read(data);
            file.Bytes=data;
            player.Write(target+events);
        }
        if(matches.Length==0)output.Write(target+motions);
    }
}
