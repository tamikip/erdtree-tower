using System.Security.Cryptography;
using SoulsFormats;
using Header = SoulsFormats.TAE.Animation.AnimMiniHeader;

static class ErteRoll
{
    const string BaseHash = "5A02FAA2802DA16D06021CF1C8AA387B4EB9CC78530C20AEB1737379F59213A3";

    static string Hash(string path)
    {
        using var stream = File.OpenRead(path);
        return Convert.ToHexString(SHA256.HashData(stream));
    }

    const string BaseContent = "C26EE1B064E6AA71D2DF11FF7AEDF9ADC1EBFCBBAABA0E002A7B35E729FC9533";

    public static void Repair(string assets)
    {
        var chr = Path.Combine(Path.GetFullPath(assets), "chr");
        var path = Path.Combine(chr, "c0000_a00_hi.anibnd.dcx");
        var events = Path.Combine(chr, "c0000.anibnd.dcx");
        if (!File.Exists(path) || !File.Exists(events)) return;
        foreach (var part in new[] {Directory.GetParent(assets)!.FullName, assets, chr, path, events})
            if ((File.GetAttributes(part) & FileAttributes.ReparsePoint) != 0)
                throw new IOException("Linked animation path");

        string original = Hash(path);
        if (original != BaseHash && !ClassicCombat.MatchesAnimation(path, 21730372, BaseContent))
            return;
        // The title crash fallback lacks the four HKX aliases used by ERTE's heavy roll events.
        var table = TAE.Read(BND4.Read(events).Files.Single(f => Path.GetFileName(f.Name) == "a00.tae").Bytes);
        int[] aliases = {957120, 958121, 958122, 958123};
        if (!aliases.Select((id, i) => table.Animations.SingleOrDefault(a => a.ID == 27120 + i)?.MiniHeader
                is Header.Standard {ImportsHKX: true} h && h.ImportHKXSourceAnimID == id).All(x => x)) return;
        var motions = BND4.Read(path);
        var originals = motions.Files.ToDictionary(f => f.ID);
        for (int i = 0; i < aliases.Length; ++i)
        {
            var source = originals[1000027120 + i];
            var name = Path.Combine(Path.GetDirectoryName(source.Name)!, $"a000_{aliases[i]}.hkx");
            motions.Files.Add(new BinderFile(source.Flags, 1000000000 + aliases[i], name, source.Bytes));
        }
        motions.Files.Sort((a,b) => a.ID.CompareTo(b.ID));
        var temp = path + "." + Guid.NewGuid().ToString("N");
        try
        {
            motions.Write(temp);
            var result = BND4.Read(temp).Files.ToDictionary(f => f.ID);
            if (result.Count != motions.Files.Count || motions.Files.Any(f =>
                result[f.ID].Name != f.Name || !result[f.ID].Bytes.AsSpan().SequenceEqual(f.Bytes)) ||
                Hash(path) != original) throw new InvalidDataException("Heavy roll repair verification failed");
            File.Replace(temp, path, null);
            Console.WriteLine("Repaired ERTE heavy roll motions");
        }
        finally { File.Delete(temp); }
    }
}
