// ERTE SOTE 36.2. Always look up the original ids, before combination remaps.
internal sealed record ErteChinese(int Table, int Id, string English, string Name, string Info, string Description, string Art)
{
    public static readonly Dictionary<(int, int), ErteChinese> Entries = Load();

    static Dictionary<(int, int), ErteChinese> Load()
    {
        using var stream = typeof(ErteChinese).Assembly.GetManifestResourceStream("ErteChinese.tsv")
            ?? throw new InvalidDataException("Missing ERTE Simplified Chinese text");
        using var reader = new StreamReader(stream);
        var entries = new Dictionary<(int, int), ErteChinese>();
        while (reader.ReadLine() is string line)
        {
            var p = line.Split('\t');
            if (p.Length is < 4 or > 7 || p[2].Length == 0 || p[3].Length == 0)
                throw new InvalidDataException("Malformed ERTE translation: " + line);
            var row = new ErteChinese(int.Parse(p[0]), int.Parse(p[1]), p[2], p[3],
                p.ElementAtOrDefault(4) ?? "", p.ElementAtOrDefault(5) ?? "", p.ElementAtOrDefault(6) ?? "");
            entries.Add((row.Table, row.Id), row);
        }
        return entries;
    }

    public void CheckTitle(string title)
    {
        if (title != English && title != Name)
            throw new InvalidDataException($"ERTE title mismatch ({Table}:{Id}): {title}");
    }
}
