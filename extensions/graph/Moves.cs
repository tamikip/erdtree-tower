using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using Header = SoulsFormats.TAE.Animation.AnimMiniHeader;

sealed class Moves
{
    readonly Dictionary<int, (int Link, string Events)> entries = new();
    readonly Dictionary<int, string> motions = new();
    readonly Dictionary<(string Type,int Category), HashSet<int>> users = new();

    public Moves(string root, string defs, Dictionary<(string,int),int> remaps)
    {
        var reg = RegulationDecryptor.DecryptERRegulation(Path.Combine(root,"regulation.bin"));
        PARAM Table(string name)
        {
            var data = PARAM.Read(reg.Files.Single(f => Path.GetFileName(f.Name) == name+".param").Bytes);
            data.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(defs, (name=="Magic" ? "MagicParam" : name)+".xml")));
            return data;
        }
        static int Value(PARAM.Row r, string key) => Convert.ToInt32(r[key].Value);
        void Add(string kind, int group, int id)
        {
            if (group <= 0) return;
            if (!users.TryGetValue((kind,group),out var ids)) users[(kind,group)] = ids = new();
            ids.Add(id);
        }
        int Map(string table, int id) => remaps.GetValueOrDefault((table,id),id);
        var arts = Table("SwordArtsParam").Rows.ToDictionary(r => r.ID, r =>
            600 + (Value(r,"swordArtsTypeDlc") != 0 ? Value(r,"swordArtsTypeDlc") : Value(r,"swordArtsType")));
        foreach (var r in Table("EquipParamWeapon").Rows)
        {
            int id = Map("EquipParamWeapon",r.ID);
            Add("weapon",Value(r,"spAtkcategory"),id);
            Add("art",arts.GetValueOrDefault(Value(r,"swordArtsParamId")),id);
        }
        foreach (var r in Table("EquipParamGem").Rows)
            Add("art",arts.GetValueOrDefault(Value(r,"swordArtsParamId")),-Map("EquipParamGem",r.ID));
        foreach (var r in Table("Magic").Rows)
            Add("spell",400+Value(r,"refType"),Map("Magic",r.ID));

        foreach (string file in Directory.GetFiles(Path.Combine(root,"chr"),"c0000*.anibnd.dcx").Order())
        foreach (var f in BND4.Read(file).Files)
        {
            string key = Path.GetFileName(f.Name);
            if (Regex.IsMatch(key,@"^a\d{3}_\d{6}\.hkx$"))
            {
                int id = int.Parse(key[1..4]+key[5..11]);
                var sha = Convert.ToHexString(SHA256.HashData(f.Bytes));
                if (!motions.TryAdd(id,sha) && motions[id]!=sha) motions[id]="ambiguous";
            }
            if (!Regex.IsMatch(key,@"^a\d+\.tae$")) continue;
            int group = int.Parse(key[1..^4]);
            foreach (var a in TAE.Read(f.Bytes).Animations)
            {
                int id = checked(group*1000000+(int)a.ID);
                int link = a.MiniHeader switch {
                    Header.Standard h when h.ImportsHKX => h.ImportHKXSourceAnimID,
                    Header.Standard => id,
                    Header.ImportOtherAnim h => -h.ImportFromAnimID,
                    _ => 0
                };
                using var buffer = new MemoryStream();
                using var w = new BinaryWriter(buffer);
                foreach (var ev in a.Events)
                {
                    w.Write(ev.Type);
                    w.Write(ev.StartTime);
                    w.Write(ev.EndTime);
                    w.Write(ev.GetParameterBytes(false));
                }
                entries[id] = (link, Convert.ToHexString(SHA256.HashData(buffer.ToArray())));
            }
        }
    }

    string Motion(int id)
    {
        for (int i=0; i<10 && entries.TryGetValue(id,out var a); i++)
        {
            if (a.Link >= 0) return motions.GetValueOrDefault(a.Link);
            id = -a.Link;
        }
        return null;
    }

    public bool SplitCompatible(Moves source, int group, int offset)
    {
        int original = group*1000000+40000+offset;
        int dest = ActionSlots.Destination(group);
        int id = dest*1000000+ActionSlots.Target(group,offset);
        if (!users.TryGetValue(("art",dest),out var owners) ||
            !source.users.TryGetValue(("art",group),out var donor) || !owners.Overlaps(donor) ||
            !entries.TryGetValue(id,out var target) || !source.entries.TryGetValue(original,out var entry) ||
            entry.Events != target.Events) return false;
        string clip = Motion(id);
        string reference = original == 628040015 ? source.motions[original] : source.Motion(original);
        return clip is not (null or "ambiguous") && clip == reference;
    }

    public bool Compatible(Moves source, string type, int from, int group, int index)
    {
        string kind = type switch {
            "SwordArtsCategory" => "art",
            "MagicCategory" => "spell",
            "WeaponCategoryRight" or "WeaponCategoryLeft" or "WeaponCategoryHandStyle" => "weapon",
            _ => null
        };
        if (kind == null || !users.TryGetValue((kind,group),out var ids)) return false;
        int id = group*1000000+index;
        if (!entries.TryGetValue(id,out var target)) return false;
        // These private copies are installed by BloodTransit and HoundAssault.
        if (kind=="spell" && group==581 && ids.SetEquals([2006330]) && index is 45000 or 45010 or 45100 or 45110)
            return Motion(id) is not (null or "ambiguous") && Motion(id)==source.Motion(493000000+index);
        int original = from*1000000+index;
        if (!source.users.TryGetValue((kind,from),out var donor) || !ids.Overlaps(donor) ||
            !source.entries.TryGetValue(original,out var entry)) return false;
        if (from != group || group==866 && index is >=40050 and <=40075)
            return entry.Events==target.Events && Motion(id) is not (null or "ambiguous") && Motion(id)==source.Motion(original);
        if (entry!=target && !(kind=="art" && group==636 && index is 40010 or 40015 &&
            target.Link==636316012 && entry.Link==624040000 && entry.Events==target.Events)) return false;
        string clip = Motion(id);
        // The bow deliberately borrows the active profile's Quickstep when out of FP.
        if (kind=="art" && group==944 && index%100 is >=85 and <=88 && index is >=40085 and <=40188 &&
            clip is not (null or "ambiguous") && clip==Motion(756040000+index%100)) return true;
        return clip is not (null or "ambiguous") && clip==source.Motion(id);
    }
}
