using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Security.Cryptography;
using Header = SoulsFormats.TAE.Animation.AnimMiniHeader;

static class SharedActions
{
    const string Events = "chr/c0000.anibnd.dcx", Clips = "chr/c0000_a9x.anibnd.dcx";
    const string Original724 = "9AE74C7CD4F80C691B8AA4B299D1E8624DD9AE046B6A9DE3928FDA1335E94A58";
    const string Original940 = "65EC0DD849E7CE2565E0FC3416CD2CB3E01ED588D66E5F810215309C42B5BF20";
    const string Base866 = "73F4DDCB6E5D4F726623ED691E1A2C44EF1BDF13B9D884019B397710341B5364";
    const string Base990 = "114746903630B2CE97F7AE91C56DF3D83593DFBDF4B907248BAB509CBBB701FA";
    const string InstalledEvents = "2531D431FE82CD4A4405D9FDA7F271C49694F155518D4C338E6BEE0DADB422A9";
    const string InstalledClips = "433B8CDD2AC4848BA3FAB9C0AFAACF669B6B87E175009B8F43CE1ED4CA9EA95E";
    static string Hash(byte[] bytes) => Convert.ToHexString(SHA256.HashData(bytes));
    static BinderFile Timeline(BND4 binder, int group) => binder.Files.SingleOrDefault(f => f.ID == 5000000 + group);
    static bool ActionEvent(BinderFile file) => file.ID is 5000866 or 5000979 or 5000990;
    static bool ActionClip(BinderFile file) => file.ID/1000000 is 1979 or 1990 ||
        file.ID is >= 1866040050 and <= 1866040053 or 1866040070;

    internal static string Signature(IEnumerable<BinderFile> files)
    {
        using var sha = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
        foreach (var f in files.OrderBy(f => f.ID))
        {
            sha.AppendData(BitConverter.GetBytes(f.ID));
            sha.AppendData(System.Text.Encoding.UTF8.GetBytes(Path.GetFileName(f.Name)));
            sha.AppendData(SHA256.HashData(f.Bytes));
        }
        return Convert.ToHexString(sha.GetHashAndReset());
    }

    static (BinderFile[] events, BinderFile[] clips) Import(BND4 target, IEnumerable<string> sources, bool editEvents)
    {
        foreach (string source in sources)
        {
            if (!File.Exists(Path.Combine(source, Events)) || !File.Exists(Path.Combine(source, Clips))) continue;
            var donor = BND4.Read(Path.Combine(source, Events));
            if (Signature(donor.Files.Where(ActionEvent)) == InstalledEvents)
            {
                var ready = BND4.Read(Path.Combine(source, Clips)).Files.Where(ActionClip).ToArray();
                if (Signature(ready) == InstalledClips) return (donor.Files.Where(ActionEvent).ToArray(), ready);
                continue;
            }
            if (Timeline(donor,724) is not { } first || Hash(first.Bytes) != Original724 ||
                Timeline(donor,940) is not { } second || Hash(second.Bytes) != Original940 ||
                !File.Exists(Path.Combine(source,"chr/c0000_a2x.anibnd.dcx"))) continue;

            var motions = BND4.Read(Path.Combine(source, Clips)).Files
                .Concat(BND4.Read(Path.Combine(source,"chr/c0000_a2x.anibnd.dcx")).Files)
                .Where(f => f.ID >= 1000000000).ToDictionary(f => f.ID - 1000000000);
            string folder = Path.GetDirectoryName(motions[724040050].Name)!;
            var copies = new Dictionary<(int group, int src),BinderFile>();
            var timelines = new List<BinderFile>();
            // Preserve ERTE's original 724/940, the six existing 990 entries and the low part of 866.
            foreach (var (from,to) in new[]{ (724,979), (940,990), (866,866) })
            {
                var file = from == 866 && editEvents ? Timeline(target,from) : Timeline(donor,from);
                var tae = TAE.Read(file.Bytes);
                tae.ID = 2000 + to;
                foreach (var a in tae.Animations)
                {
                    if (a.MiniHeader is Header.ImportOtherAnim link)
                    {
                        if (link.ImportFromAnimID/1000000 == from)
                            link.ImportFromAnimID += (to-from)*1000000;
                        continue;
                    }
                    var h = (Header.Standard)a.MiniHeader;
                    int src = h.ImportsHKX ? h.ImportHKXSourceAnimID : from*1000000 + (int)a.ID;
                    if (from == 940 && src/1000000 != 940 ||
                        from == 866 && (a.ID is < 40050 or > 40075 || src/1000000 is not (615 or 819))) continue;
                    if (!copies.TryGetValue((to,src),out var copy))
                    {
                        var clip = motions[src];
                        int index = src/1000000 == from ? src%1000000 : (int)a.ID;
                        string name = Path.Combine(folder,$"a{to:D3}_{index:D6}.hkx");
                        copy = new BinderFile(clip.Flags,1000000000+to*1000000+index,name,clip.Bytes);
                        copies.Add((to,src),copy);
                    }
                    if (h.ImportsHKX || h.ImportHKXSourceAnimID/1000000 == from)
                        h.ImportHKXSourceAnimID = copy.ID-1000000000;
                }
                if (!editEvents) continue;
                if (to == 990)
                {
                    tae.Animations.AddRange(TAE.Read(Timeline(target,to).Bytes).Animations);
                    tae.Animations.Sort((x,y) => x.ID.CompareTo(y.ID));
                }
                if (tae.Animations.DistinctBy(a=>a.ID).Count()!=tae.Animations.Count)
                    throw new InvalidDataException($"Animation collision in {to}");
                timelines.Add(new BinderFile(file.Flags,5000000+to,Path.Combine(Path.GetDirectoryName(file.Name)!,$"a{to}.tae"),tae.Write()));
            }
            return (editEvents ? timelines.ToArray() : target.Files.Where(ActionEvent).ToArray(),copies.Values.ToArray());
        }
        throw new InvalidDataException("Missing compatible Convergence or merged player actions");
    }

    static void Animations(string root, IEnumerable<string> sources, bool repair)
    {
        string events = Path.Combine(root, Events), clips = Path.Combine(root, Clips);
        var tae = BND4.Read(events);
        var hkx = BND4.Read(clips);
        bool editEvents = Signature(tae.Files.Where(ActionEvent)) != InstalledEvents;
        bool editClips = Signature(hkx.Files.Where(ActionClip)) != InstalledClips;
        if (!editEvents && !editClips) return;
        if (!repair || editClips && hkx.Files.Any(ActionClip) ||
            editEvents && (Timeline(tae,979)!=null || Timeline(tae,866) is not { } a || Hash(a.Bytes)!=Base866 ||
                Timeline(tae,990) is not { } b || Hash(b.Bytes)!=Base990))
            throw new InvalidDataException("Missing or incompatible private action slots");
        var (timelines, motions) = Import(tae, sources,editEvents);
        if (Signature(timelines) != InstalledEvents || Signature(motions) != InstalledClips ||
            !motions.All(ActionClip) || motions.DistinctBy(f=>f.ID).Count()!=motions.Length)
            throw new InvalidDataException($"Unexpected action data: {Signature(timelines)} {Signature(motions)} {motions.Length}");
        if (editClips)
        {
            hkx.Files.AddRange(motions);
            hkx.Files.Sort((a,b) => a.ID.CompareTo(b.ID));
            ClassicCombat.Write(clips,hkx);
        }
        if (editEvents)
        {
            tae.Files.RemoveAll(ActionEvent);
            tae.Files.AddRange(timelines);
            tae.Files.Sort((a,b) => a.ID.CompareTo(b.ID));
            ClassicCombat.Write(events,tae);
        }
        Console.WriteLine($"Private actions: {timelines.Length} timelines, {motions.Length} clips");
    }

    public static void Apply(string root,string defs,IEnumerable<string> sources,bool repair)
    {
        string path = Path.Combine(root,"regulation.bin");
        var reg = RegulationDecryptor.DecryptERRegulation(path);
        (BinderFile file, PARAM table) Read(string name)
        {
            var f = reg.Files.Single(f=>Path.GetFileName(f.Name)==name+".param");
            var t = PARAM.Read(f.Bytes);
            t.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(defs,name+".xml")));
            return (f,t);
        }
        var (artsFile,arts) = Read("SwordArtsParam");
        var (weaponsFile,weapons) = Read("EquipParamWeapon");
        var (_,gems) = Read("EquipParamGem");
        bool changed = false;
        static int Value(PARAM.Row r,string key) => Convert.ToInt32(r[key].Value);
        void Set(PARAM.Row r,string key,int old,int next)
        {
            int value = Value(r,key);
            if (value == next) return;
            if (!repair || value != old) throw new InvalidDataException($"Unexpected {key} {r.ID}={value}");
            r[key].Value = (ushort)next;
            changed = true;
        }
        foreach (var (art,category,from,to) in new[]{(5124,29,724,979),(5610,62,940,990)})
        {
            var row = arts.Rows.Single(r=>r.ID==art);
            var users = weapons.Rows.Where(r=>Value(r,"swordArtsParamId")==art).ToList();
            if (Value(row,"swordArtsType")!=0 || users.Count==0 || users.Any(r=>Value(r,"wepmotionCategory")!=category) ||
                arts.Rows.Any(r=>r.ID!=art && Value(r,"swordArtsTypeDlc")==to-600) ||
                weapons.Rows.Any(r=>Value(r,"spAtkcategory")==to && Value(r,"swordArtsParamId")!=art) ||
                gems.Rows.Any(r=>Value(r,"swordArtsParamId")==art))
                throw new InvalidDataException($"Incompatible weapon or skill ownership: {art}");
            Set(row,"swordArtsTypeDlc",from-600,to-600);
            foreach (var r in users) Set(r,"spAtkcategory",from,to);
        }
        // The sword art row is remapped differently in each combined profile.
        int flail = Value(weapons.Rows.Single(r=>r.ID==13060000),"swordArtsParamId");
        var stance = arts.Rows.Single(r=>r.ID==flail);
        if (Value(stance,"swordArtsType")!=0 ||
            weapons.Rows.Any(r=>Value(r,"swordArtsParamId")==flail &&
                (Value(r,"wepmotionCategory")!=34 || Value(r,"spAtkcategory")!=0)) ||
            arts.Rows.Any(r=>r.ID!=flail && Value(r,"swordArtsTypeDlc")==ActionSlots.FlailGroup-600) ||
            weapons.Rows.Any(r=>Value(r,"spAtkcategory")==ActionSlots.FlailGroup) ||
            gems.Rows.Any(r=>Value(r,"swordArtsParamId")==flail))
            throw new InvalidDataException($"Incompatible flail stance: {flail}");
        Set(stance,"swordArtsTypeDlc",121,ActionSlots.FlailGroup-600);
        Animations(root,sources,repair);
        if (!changed) return;
        artsFile.Bytes = arts.Write();
        weaponsFile.Bytes = weapons.Write();
        ProfileAssets.Replace(path,tmp=>{
            RegulationDecryptor.EncryptERRegulation(tmp,reg);
            var check = RegulationDecryptor.DecryptERRegulation(tmp);
            foreach (var f in new[]{artsFile,weaponsFile})
                if (!f.Bytes.AsSpan().SequenceEqual(check.Files.Single(x=>x.Name==f.Name).Bytes))
                    throw new InvalidDataException($"Readback failed: {f.Name}");
        });
    }
}
