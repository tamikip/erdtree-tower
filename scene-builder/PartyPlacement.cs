using SoulsFormats;

static class PartyPlacement {
    public static void Prepare(MSBE.Part.Enemy part) {
        part.MapStudioLayer=uint.MaxValue;
        part.Unk1.DisplayGroups=Enumerable.Repeat(uint.MaxValue,8).ToArray();
        part.Unk1.DrawGroups=Enumerable.Repeat(uint.MaxValue,8).ToArray();
    }
    public static void Verify(MSBE.Part.Enemy part) {
        if(part.MapStudioLayer!=uint.MaxValue||part.Unk1.DisplayGroups.Any(v=>v!=uint.MaxValue)||part.Unk1.DrawGroups.Any(v=>v!=uint.MaxValue))
            throw new Exception($"Cross-map character retains source visibility restrictions: {part.EntityID}");
    }
    public static void Audit(string directory,bool trainingOnly=false) {
        int count=0,combat=0;
        var unique=new HashSet<uint>();
        var pool=Path.Combine(directory,"party-pool-slots.tsv");
        var slots=File.Exists(pool)?File.ReadAllLines(pool).Select(l=>l.Split('|')).ToLookup(p=>uint.Parse(p[0]),p=>uint.Parse(p[5])):null;
        foreach(var path in Directory.EnumerateFiles(Path.Combine(directory,"map/mapstudio"),"*.msb.dcx")) {
            if(trainingOnly&&!new[]{"m45_00_00_00.msb.dcx","m45_01_00_00.msb.dcx","m45_02_00_00.msb.dcx"}.Contains(Path.GetFileName(path)))continue;
            if(Path.GetFileName(path).StartsWith("m11_10"))continue;
            var local=new HashSet<uint>();
            foreach(var part in MSBE.Read(path).Parts.Enemies.Where(p=>p.Name.StartsWith("tower_service_")||p.Name.StartsWith("tower_camp_service_")||p.Name.StartsWith("tower_party_"))) {
                Verify(part);count++;
                if(!part.Name.StartsWith("tower_party_"))continue;
                if(!local.Add(part.EntityID))throw new Exception($"Duplicate combat entity {part.EntityID} in {path}");
                unique.Add(part.EntityID);combat++;
            }
            if(slots!=null)foreach(var act in slots)
                if(local.Contains(48000000u+act.Key*10000u)&&!act.All(local.Contains))
                    throw new Exception($"Missing act {act.Key} expansion entities in {path}");
        }
        int expected=684;
        var dlc=Path.Combine(directory,"party-dlc-slots.tsv");if(File.Exists(dlc))expected+=File.ReadAllLines(dlc).Length;
        var extra=Path.Combine(directory,"party-extra-slots.tsv");if(File.Exists(extra))expected+=File.ReadAllLines(extra).Length;
        if(slots!=null)expected+=slots.Sum(g=>g.Count());
        if(unique.Count!=expected)throw new Exception($"Expected {expected} distinct combat slots, found {unique.Count}");
        Console.WriteLine($"Verified {unique.Count} combat slots across {combat} placements and {count-combat} baked services");
    }
}
