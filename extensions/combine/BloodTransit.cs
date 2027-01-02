using SoulsFormats;
using System.Security.Cryptography;
using Header = SoulsFormats.TAE.Animation.AnimMiniHeader;

static class BloodTransit
{
    const int Spell = 2006330;
    const byte Slot = 181;

    public static bool Route(PARAM magic)
    {
        var row = magic.Rows.Single(r => r.ID == Spell);
        if ((byte)row["refType"].Value is not (93 or Slot) ||
            (int)row["refId1"].Value <= 0 || (int)row["refId3"].Value <= 0 ||
            magic.Rows.Any(r => r.ID != Spell && (byte)r["refType"].Value == Slot))
            throw new InvalidDataException("Unexpected Blood Transit spell or occupied cast slot");
        if ((byte)row["refType"].Value == Slot) return false;
        row["refType"].Value = Slot;
        return true;
    }

    static BinderFile Entry(BND4 binder, string name) =>
        binder.Files.Single(f => Path.GetFileName(f.Name) == name);

    public static void Apply(string source, string target)
    {
        const string events = "/chr/c0000.anibnd.dcx", motions = "/chr/c0000_a9x.anibnd.dcx";
        var donor = Entry(BND4.Read(source + events), "a493.tae");
        if (Convert.ToHexString(SHA256.HashData(donor.Bytes)) != "91B6AE965666BDD7819F48603AAB77D09EF5B6FEB827C1922FB735CB8B397BBF")
            throw new InvalidDataException("Unsupported Blood Transit events");
        var casts = TAE.Read(donor.Bytes).Animations;
        var player = BND4.Read(target + events);
        var file = Entry(player, "a581.tae");
        var table = TAE.Read(file.Bytes);
        var shared = BND4.Read(source + motions);
        var output = BND4.Read(target + motions);
        bool added = false;
        // Keep shared ERTE motion IDs and the original a581_045010 intact.
        foreach (var (id, copy) in new[] { (45000, 581045000), (45010, 581045020) })
        {
            var right = (Header.Standard)casts.Single(a => a.ID == id).MiniHeader;
            var left = (Header.ImportOtherAnim)casts.Single(a => a.ID == id + 100).MiniHeader;
            var from = shared.Files.Single(f => f.ID == 1000000000 + right.ImportHKXSourceAnimID);
            var name = $"a581_{copy % 1000000:D6}.hkx";
            var dest = output.Files.SingleOrDefault(f => f.ID == 1000000000 + copy || Path.GetFileName(f.Name) == name);
            if (dest == null)
            {
                output.Files.Add(new BinderFile(from.Flags, 1000000000 + copy, Path.Combine(Path.GetDirectoryName(from.Name)!, name), from.Bytes));
                added = true;
            }
            else if (dest.ID != 1000000000 + copy || Path.GetFileName(dest.Name) != name || !dest.Bytes.AsSpan().SequenceEqual(from.Bytes))
                throw new InvalidDataException("Private Blood Transit motion in use: " + name);
            right.ImportHKXSourceAnimID = copy;
            left.ImportFromAnimID = 581000000 + id;
        }
        // IsChargeMagic checks for 45011, which would route a held cast back to the old events.
        table.Animations.RemoveAll(a => a.ID is 45011 or 45111);
        foreach (var cast in casts)
        {
            var previous = table.Animations.Single(a => a.ID == cast.ID);
            table.Animations[table.Animations.IndexOf(previous)] = cast;
        }
        var bytes = table.Write();
        if (!file.Bytes.AsSpan().SequenceEqual(bytes))
        {
            if (Convert.ToHexString(SHA256.HashData(file.Bytes)) != "E69AD18EF3C89E4B7C411467E9CA56EA32FBC5BDD5ADC8A6001F65AD8E74AC3E")
                throw new InvalidDataException("Unexpected a581 cast events");
            TAE.Read(bytes);
            file.Bytes = bytes;
            player.Write(target + events);
        }
        if (added)
        {
            output.Files.Sort((a,b) => a.ID.CompareTo(b.ID));
            output.Write(target + motions);
        }
    }
}
