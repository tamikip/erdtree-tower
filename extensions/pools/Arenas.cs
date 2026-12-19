using SoulsFormats;

sealed partial class Pools
{
    IEnumerable<(Encounter Actor,uint Id)> Slots(MSBE map){
        foreach(var x in Additions){
            if(!map.Parts.Enemies.Any(p=>p.EntityID==48000000+x.Act*10000))continue;
            for(int i=0;i<x.Copies;i++)yield return (x,(uint)(PartyEnemyEvents.ExtendedFirst+x.Slot+i));
        }
    }
    void BuildMaps(){
        foreach(string file in Directory.GetFiles(Path.Combine(input,"map/mapstudio"),"*.msb.dcx")){
            var map=MSBE.Read(file);
            var slots=Slots(map).ToArray();
            if(slots.Length==0)continue;
            string name=Path.GetFileName(file).Replace(".msb.dcx","");
            string events=$"event/{name}.emevd.dcx";
            var script=EMEVD.Read(Path.Combine(input,events));
            var originalMap=map.Write();
            var originalEvents=script.Write();
            var init=script.Events.Single(e=>e.ID==0);
            var inserted=new HashSet<uint>();
            var models=new HashSet<string>();
            var ids=new HashSet<long>();
            int prefix=0;
            foreach(var(x,id) in slots){
                var existing=map.Parts.Enemies.SingleOrDefault(p=>p.EntityID==id);
                if(existing!=null){
                    Require(existing.NPCParamID==x.Npc&&existing.ThinkParamID==x.Think&&existing.ModelName==x.Label,"Occupied slot "+id);
                    continue;
                }
                Require(!map.Parts.GetEntries().Any(p=>p.EntityID==id),"Duplicate entity "+id);
                var anchor=map.Parts.Enemies.First(e=>e.EntityID==48000000+x.Act*10000);
                // Copy only an arena actor, never its quest/event links from the donor's world.
                var part=(MSBE.Part.Enemy)anchor.DeepCopy();
                part.Name="tower_party_actor_"+id;
                part.EntityID=id;
                part.EntityGroupIDs=new uint[8];
                part.ModelName=x.Label;
                part.InstanceID=map.Parts.Enemies.Where(p=>p.ModelName==x.Label).Select(p=>p.InstanceID).DefaultIfEmpty(-1).Max()+1;
                part.NPCParamID=x.Npc;
                part.ThinkParamID=x.Think;
                part.TalkID=-1;
                part.ChrActivateCondParamID=0;
                part.BackupEventAnimID=-1;
                part.WalkRouteName=null;
                part.PlatoonID=-1;
                Array.Clear(part.SpEffectSetParamID);
                PartyPlacement.Prepare(part);
                if(map.Models.Enemies.All(m=>m.Name!=x.Label)){
                    map.Models.Enemies.Add(new MSBE.Model.Enemy{Name=x.Label});
                    models.Add(x.Label);
                }
                map.Parts.Enemies.Add(part);
                inserted.Add(id);
                init.Instructions.Insert(prefix++,new(2004,5,new object[]{id,(byte)0}));
                foreach(uint flag in new[]{PartyEnemyEvents.Request(id),PartyEnemyEvents.Ready(id)})
                    init.Instructions.Insert(prefix++,new(2003,66,new object[]{(byte)0,flag,(byte)0}));
                foreach(var ev in new[]{PartyEnemyEvents.Create(id,(uint)x.Act),PartyEnemyEvents.Battle(id)}){
                    Require(!script.Events.Any(e=>e.ID==ev.ID),"Event collision "+ev.ID);
                    script.Events.Add(ev);
                    ids.Add(ev.ID);
                    init.Instructions.Insert(prefix++,new(2000,0,new object[]{0,(uint)ev.ID,0u}));
                }
            }
            PartyModels.Prepare(map);
            var mapFile=Dest("map/mapstudio/"+Path.GetFileName(file));
            var eventFile=Dest(events);
            map.Write(mapFile);
            script.Write(eventFile);
            var check=MSBE.Read(mapFile);
            var checkEvents=EMEVD.Read(eventFile);
            Require(checkEvents.Write().SequenceEqual(script.Write()),"Event roundtrip "+name);
            check.Parts.Enemies.RemoveAll(e=>inserted.Contains(e.EntityID));
            check.Models.Enemies.RemoveAll(m=>models.Contains(m.Name));
            checkEvents.Events.RemoveAll(e=>ids.Contains(e.ID));
            checkEvents.Events.Single(e=>e.ID==0).Instructions.RemoveRange(0,prefix);
            Require(check.Write().SequenceEqual(originalMap)&&checkEvents.Write().SequenceEqual(originalEvents),"Unrelated arena data changed: "+name);
        }
        MusicAssets.RefreshArenaManifest(input,output);
    }
    void VerifyMaps(){
        var targets=Read(output,"party-pool-slots.tsv").Skip(540).Select(l=>l.Split('|').Select(uint.Parse).ToArray()).ToDictionary(r=>r[5]);
        var found=new HashSet<uint>();
        int actors=0,maps=0;
        foreach(var file in Directory.GetFiles(Path.Combine(output,"map/mapstudio"),"*.msb.dcx")){
            var map=MSBE.Read(file);
            var slots=Slots(map).ToArray();
            if(slots.Length==0)continue;
            maps++;
            PartyModels.Verify(map);
            var script=EMEVD.Read(Path.Combine(output,"event",Path.GetFileName(file).Replace(".msb.dcx",".emevd.dcx")));
            var init=script.Events.Single(e=>e.ID==0);
            var events=script.Events.ToLookup(e=>e.ID);
            var regions=map.Regions.GetEntries().Select(e=>e.EntityID).ToHashSet();
            foreach(var (x,id) in slots){
                var entry=targets[id];
                Require(entry[0]==x.Act&&entry[1]==x.Npc&&entry[2]==x.Model&&entry[3]==x.Think&&entry[6]==0,"Incorrect network slot "+id);
                var p=map.Parts.Enemies.Single(p=>p.EntityID==id);
                PartyPlacement.Verify(p);
                Require(p.NPCParamID==x.Npc&&p.ThinkParamID==x.Think&&p.ModelName==x.Label&&p.TalkID==-1
                    &&p.EntityGroupIDs.All(v=>v==0)&&p.ChrActivateCondParamID==0&&p.PlatoonID==-1,"Bad party actor "+id);
                Require(p.CollisionPartName==null||map.Parts.Collisions.Any(c=>c.Name==p.CollisionPartName),"Missing ground "+id);
                for(uint i=0;i<12;i++)Require(regions.Contains(PartyEnemyEvents.ExtendedRegion((uint)x.Act,i)),"Missing position "+id);
                foreach(var expected in new[]{PartyEnemyEvents.Create(id,(uint)x.Act),PartyEnemyEvents.Battle(id)}){
                    var ev=events[expected.ID].Single();
                    PersonalEvents.Verify(ev);
                    Require(ev.Instructions.Count==expected.Instructions.Count&&ev.Instructions.Zip(expected.Instructions)
                        .All(z=>z.First.Bank==z.Second.Bank&&z.First.ID==z.Second.ID&&z.First.ArgData.SequenceEqual(z.Second.ArgData)),"Incorrect event "+ev.ID);
                    Require(init.Instructions.Count(i=>i.Bank==2000&&i.ID==0&&BitConverter.ToUInt32(i.ArgData,4)==ev.ID)==1,"Incorrect event binding "+ev.ID);
                }
                actors++;
                found.Add(id);
            }
        }
        Require(found.SetEquals(targets.Keys)&&maps>0,"Missing encounter coverage");
        Console.WriteLine($"Network: {actors} actors across {maps} maps, {actors*2} events verified");
    }
}
