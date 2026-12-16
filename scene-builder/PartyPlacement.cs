using SoulsFormats;

static class PartyPlacement {
    // Arena actors copied from overworld tiles must load with the destination arena.
    static bool CombatSlot(MSBE.Part.Enemy part)=>part.EntityID is
        >=48010000 and <48040600 or >=51010000 and <51030300;
    static bool HasSourceTile(MSBE.Part.Enemy part)=>CombatSlot(part)&&part.TileLoad.MapID[3] is 60 or 61;
    static void Localize(MSBE.Part.Enemy part) {
        part.TileLoad=new MSBE.Part.TileLoadConfig{MapID=[255,255,255,255],Unk04=0,Unk0C=-1,Unk10=0,CullingHeightBehavior=-1};
    }
    public static void Prepare(MSBE.Part.Enemy part) {
        if(HasSourceTile(part))Localize(part);
        part.MapStudioLayer=uint.MaxValue;
        part.Unk1.DisplayGroups=Enumerable.Repeat(uint.MaxValue,8).ToArray();
        part.Unk1.DrawGroups=Enumerable.Repeat(uint.MaxValue,8).ToArray();
    }
    public static void Verify(MSBE.Part.Enemy part) {
        if(HasSourceTile(part))throw new Exception($"Arena actor retains overworld loading: {part.EntityID}");
        if(part.MapStudioLayer!=uint.MaxValue||part.Unk1.DisplayGroups.Any(v=>v!=uint.MaxValue)||part.Unk1.DrawGroups.Any(v=>v!=uint.MaxValue))
            throw new Exception($"Cross-map character retains source visibility restrictions: {part.EntityID}");
    }
    public static void PatchLoading(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output)||!File.Exists(Path.Combine(input,"arenas-resources.txt")))
            throw new Exception("Expected arena assets and a separate staging directory");
        int count=0,maps=0;
        foreach(var path in Directory.EnumerateFiles(Path.Combine(input,"map/mapstudio"),"*.msb.dcx")) {
            var map=MSBE.Read(path);
            var actors=map.Parts.Enemies.Where(HasSourceTile).ToArray();
            if(actors.Length==0)continue;
            var before=map.Write();
            var original=actors.ToDictionary(a=>a.EntityID,a=>a.TileLoad.DeepCopy());
            foreach(var actor in actors) {
                if(!actor.Name.StartsWith("tower_party_")&&!actor.Name.StartsWith("tower_guard_"))
                    throw new Exception($"Unexpected arena actor {actor.Name}");
                Localize(actor);
            }
            var dest=Path.Combine(output,"map/mapstudio",Path.GetFileName(path));
            Directory.CreateDirectory(Path.GetDirectoryName(dest)!);
            map.Write(dest);
            var check=MSBE.Read(dest);
            foreach(var actor in check.Parts.Enemies.Where(a=>original.ContainsKey(a.EntityID))) {
                var tile=actor.TileLoad;
                if(tile.MapID.Any(b=>b!=255)||tile.Unk04!=0||tile.Unk0C!=-1||tile.Unk10!=0||tile.CullingHeightBehavior!=-1)
                    throw new Exception($"Local loading check failed: {actor.EntityID}");
                actor.TileLoad=original[actor.EntityID];
            }
            if(!before.SequenceEqual(check.Write()))throw new Exception($"Unrelated changes in {path}");
            count+=actors.Length;maps++;
        }
        Directory.CreateDirectory(output);
        MusicAssets.RefreshArenaManifest(input,output);
        Console.WriteLine($"Localized {count} arena actors across {maps} maps");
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
            var actors=MSBE.Read(path).Parts.Enemies;
            if(actors.Any(HasSourceTile))throw new Exception($"Arena retains overworld loading: {path}");
            foreach(var part in actors.Where(p=>p.Name.StartsWith("tower_service_")||p.Name.StartsWith("tower_camp_service_")||p.Name.StartsWith("tower_party_"))) {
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
