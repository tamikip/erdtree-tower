using SoulsFormats;
using Header = SoulsFormats.TAE.Animation.AnimMiniHeader;
using static SharedActions;

static class SplitActions
{
    const string Events = "chr/c0000.anibnd.dcx", Clips = "chr/c0000_a9x.anibnd.dcx";
    const string Source = "DEC577E31A2600661D54FF7F216B6EEAB224CA8DF4F133FDDD7CB44AF7BC2876";
    const string Motions = "AE5E05B9C1688EF271932221D41B89129BCB183E6D6EF7FA996C82FB4466C8A2";
    static readonly (string Before,string After)[] Profiles =
    [
        ("8C3D871774FB9EF334E900C2B33485E1AB0602B2832D0A9D6992462ACEA652BC","2C02A3B22300278E6DF18DD823784D86BF6A99F35FBC5ACA5B115112FDDAC9B8"),
        ("2505885A12111749F9F3CAB3DB6989217365897A91C7E890AD543985C8015D06","BE4D5281A5320AA4230406C9C054A6267433FA3806CB5AEEA7120EB72F8ECDC2"),
        ("50C832B8E5168DEE0302BEBA7112DDA26BE6A6D5E0ABDF52AB2E3DF4AA9EF141","E028CC1AA03E979BC7E4756848902706F548AAF9582DE6A5AB087EA4296972DF")
    ];
    static readonly HashSet<int> Groups = ActionSlots.Rules.SelectMany(r => new[]{r.Group,ActionSlots.Destination(r.Group)}).ToHashSet();
    static readonly HashSet<int> Slots = ActionSlots.Rules.SelectMany(r =>
        r.Offsets.Select(k => ActionSlots.Clip(r.Group,k))).ToHashSet();
    static bool Timeline(BinderFile file) => Groups.Contains(file.ID-5000000);
    static bool Motion(BinderFile file) => Slots.Contains(file.ID-1000000000);

    // A combined installation can outlive the standalone donor. Preserve the target's own actions.
    static void CopySlots(BND4 target, BinderFile[] donor)
    {
        foreach (var rule in ActionSlots.Rules)
        {
            int group = rule.Group;
            int id = 5000000 + ActionSlots.Destination(group);
            var file = target.Files.Single(f => f.ID == id);
            var tae = TAE.Read(file.Bytes);
            var source = TAE.Read(donor.Single(f => f.ID == id).Bytes);
            foreach (int k in rule.Offsets)
            {
                int slot = ActionSlots.Target(group,k);
                var anim = source.Animations.Single(a => a.ID == slot);
                if (ActionSlots.Relink(group,k))
                {
                    var old = tae.Animations.Single(a => a.ID == slot);
                    if (old.MiniHeader is not Header.Standard local || !local.ImportsHKX ||
                        anim.MiniHeader is not Header.Standard link || !link.ImportsHKX ||
                        link.ImportHKXSourceAnimID != ActionSlots.Clip(group,k))
                        throw new InvalidDataException($"Unexpected clip link: {group}/{slot}");
                    local.ImportHKXSourceAnimID = link.ImportHKXSourceAnimID;
                    continue;
                }
                if (tae.Animations.Any(a => a.ID == slot))
                    throw new InvalidDataException($"Occupied action: {group}/{slot}");
                tae.Animations.Add(anim);
            }
            tae.Animations.Sort((x,y) => x.ID.CompareTo(y.ID));
            file.Bytes = tae.Write();
        }
    }

    static (BinderFile[] events, BinderFile[] clips) Import(BND4 target, IEnumerable<string> sources, bool edit, string expected)
    {
        foreach (var source in sources)
        {
            string path = Path.Combine(source, Events);
            if (!File.Exists(path)) continue;
            var donor = BND4.Read(path).Files.Where(Timeline).ToArray();
            var signature = Signature(donor);
            if (Profiles.Any(p => p.After == signature) && File.Exists(Path.Combine(source, Clips)))
            {
                var existing = BND4.Read(Path.Combine(source, Clips)).Files.Where(Motion).ToArray();
                if (Signature(existing) != Motions) continue;
                if (signature == expected) return (donor, existing);
                if (edit) CopySlots(target,donor);
                return (target.Files.Where(Timeline).ToArray(), existing);
            }
            if (signature != Source) continue;

            var copies = new Dictionary<int, int>();
            foreach (var rule in ActionSlots.Rules)
            {
                int group = rule.Group;
                int dest = ActionSlots.Destination(group);
                var file = target.Files.Single(f => f.ID == 5000000+dest);
                var tae = TAE.Read(file.Bytes);
                var original = TAE.Read(donor.Single(f => f.ID == 5000000+group).Bytes);
                foreach (int k in rule.Offsets)
                {
                    var anim = original.Animations.Single(a => a.ID == 40000+k);
                    int slot = ActionSlots.Target(group,k);
                    int index = ActionSlots.Clip(group,k);
                    if (anim.MiniHeader is Header.ImportOtherAnim link)
                    {
                        int offset = link.ImportFromAnimID-group*1000000-40000;
                        if (!rule.Offsets.Contains(offset)) throw new InvalidDataException($"Missing linked animation {index}");
                        link.ImportFromAnimID = dest*1000000+ActionSlots.Target(group,offset);
                        continue;
                    }
                    var header = (Header.Standard)anim.MiniHeader;
                    int clip = header.ImportsHKX ? header.ImportHKXSourceAnimID : group*1000000+40000+k;
                    // This no-FP clip exists locally, but its original link points at an absent file.
                    if (clip == 888040015 && group == 628 && k == 15) clip = 628040015;
                    copies.Add(index,clip);
                    if (ActionSlots.Relink(group,k))
                    {
                        var old = tae.Animations.Single(a => a.ID == slot);
                        if (old.MiniHeader is not Header.Standard local || !local.ImportsHKX ||
                            local.ImportHKXSourceAnimID != (edit ? clip : index))
                            throw new InvalidDataException($"Unexpected clip link: {group}/{slot}");
                        local.ImportHKXSourceAnimID = index;
                        continue;
                    }
                    header.ImportsHKX = false;
                    header.ImportHKXSourceAnimID = -1;
                }
                if (!edit) continue;
                foreach (var anim in original.Animations.Where(a => rule.Offsets.Contains((int)a.ID-40000)))
                {
                    int offset = (int)anim.ID-40000;
                    if (ActionSlots.Relink(group,offset)) continue;
                    anim.ID = ActionSlots.Target(group,offset);
                    if (tae.Animations.Any(a => a.ID == anim.ID))
                        throw new InvalidDataException($"Occupied action: {group}/{anim.ID}");
                    tae.Animations.Add(anim);
                }
                tae.Animations.Sort((x,y) => x.ID.CompareTo(y.ID));
                file.Bytes = tae.Write();
            }

            var needed = copies.Values.ToHashSet();
            var clips = new Dictionary<int, BinderFile>();
            foreach (var bundle in Directory.GetFiles(Path.GetDirectoryName(path)!, "c0000*.anibnd.dcx"))
            foreach (var file in BND4.Read(bundle).Files)
            {
                int id = file.ID-1000000000;
                if (!needed.Contains(id)) continue;
                if (!clips.TryAdd(id,file) && !clips[id].Bytes.AsSpan().SequenceEqual(file.Bytes))
                    throw new InvalidDataException($"Ambiguous source clip: {id}");
            }
            var result = copies.Select(pair =>
            {
                var clip = clips[pair.Value];
                string name = $"a{pair.Key/1000000:D3}_{pair.Key%1000000:D6}.hkx";
                return new BinderFile(clip.Flags,1000000000+pair.Key,Path.Combine(Path.GetDirectoryName(clip.Name)!,name),clip.Bytes);
            }).ToArray();
            return (target.Files.Where(Timeline).ToArray(),result);
        }
        throw new InvalidDataException("Missing compatible Convergence player actions");
    }

    public static void Apply(string root, IEnumerable<string> sources, bool repair)
    {
        string events = Path.Combine(root, Events), clips = Path.Combine(root, Clips);
        var tae = BND4.Read(events);
        var hkx = BND4.Read(clips);
        var current = Signature(tae.Files.Where(Timeline));
        var (before,after) = Profiles.SingleOrDefault(p => p.Before==current || p.After==current);
        bool edit = current != after, add = Signature(hkx.Files.Where(Motion)) != Motions;
        if (!edit && !add) return;
        if (!repair || before == null || add && hkx.Files.Any(Motion))
            throw new InvalidDataException($"Unexpected action slots: {current}");
        var (timelines, motions) = Import(tae,sources,edit,after);
        if (Signature(timelines) != after || Signature(motions) != Motions)
            throw new InvalidDataException($"Unknown split animations: {Signature(timelines)} {Signature(motions)}");
        if (add)
        {
            hkx.Files.AddRange(motions);
            hkx.Files.Sort((a,b) => a.ID.CompareTo(b.ID));
            ClassicCombat.Write(clips,hkx);
        }
        if (edit)
        {
            tae.Files.RemoveAll(Timeline);
            tae.Files.AddRange(timelines);
            tae.Files.Sort((a,b) => a.ID.CompareTo(b.ID));
            ClassicCombat.Write(events,tae);
        }
        Console.WriteLine($"Split actions: {timelines.Length} timelines, {motions.Length} clips");
    }
}
