using SoulsFormats;

static class SpellEvents
{
    const string Index="convergence-spell-remaps.tsv";
    const int First=48980550;
    public static void Build(string input,string output,bool combined){
        var index=Path.Combine(input,Index);
        if(!File.Exists(index))return;
        var ids=File.ReadLines(index).Select(l=>l.Split('\t')).Where(v=>v[0]=="SpEffectParam")
            .ToDictionary(v=>int.Parse(v[1]),v=>int.Parse(v[2]));
        var events=Create(ids,combined);
        var inherited=new Dictionary<long,EMEVD.Event>();
        if(combined){
            var original=new Dictionary<int,int>(ids);
            var remaps=Path.Combine(input,"..","remaps.tsv");
            if(File.Exists(remaps)){
                var undo=File.ReadLines(remaps).Select(l=>l.Split('\t'))
                    .Where(v=>v[0]=="convergence"&&v[1]=="SpEffectParam")
                    .ToDictionary(v=>int.Parse(v[3]),v=>int.Parse(v[2]));
                foreach(var (key,value) in ids)original[key]=undo.GetValueOrDefault(value,value);
            }
            inherited=Create(original,false).ToDictionary(e=>(long)e.ID);
        }
        if(events.Count==0)return;
        Directory.CreateDirectory(Path.Combine(output,"event"));
        int count=0;
        foreach(var path in Directory.GetFiles(Path.Combine(input,"event"),"m*.emevd.dcx")){
            var script=EMEVD.Read(path);
            var init=script.Events.SingleOrDefault(e=>e.ID==0);
            if(init==null)continue;
            foreach(var ev in events){
                var old=script.Events.SingleOrDefault(e=>e.ID==ev.ID);
                if(old!=null){
                    if(old.Instructions.Select(Key).SequenceEqual(ev.Instructions.Select(Key)))continue;
                    if(!inherited.TryGetValue(ev.ID,out var prior)||old.Parameters.Count!=0||old.RestBehavior!=prior.RestBehavior||
                       !old.Instructions.Select(Key).SequenceEqual(prior.Instructions.Select(Key)))
                        throw new InvalidDataException($"Spell event conflict {path} {ev.ID}");
                    old.Instructions.Clear();
                    old.Instructions.AddRange(ev.Instructions);
                    continue;
                }
                script.Events.Add(ev);
                init.Instructions.Add(new(2000,0,new object[]{0,(uint)ev.ID,0}));
            }
            var target=Path.Combine(output,"event",Path.GetFileName(path));
            script.Write(target);
            var check=EMEVD.Read(target);
            foreach(var ev in events){
                if(!check.Events.Single(e=>e.ID==ev.ID).Instructions.Select(Key).SequenceEqual(ev.Instructions.Select(Key))
                    ||check.Events.Single(e=>e.ID==0).Instructions.Count(i=>i.Bank==2000&&i.ID==0&&BitConverter.ToUInt32(i.ArgData,4)==ev.ID)!=1)
                    throw new InvalidDataException(target);
            }
            count++;
        }
        if(count==0)throw new InvalidDataException("No spell event hosts");
        Console.WriteLine($"Spell events: {events.Count} verified on {count} maps");
        static string Key(EMEVD.Instruction i)=>$"{i.Bank}/{i.ID}/{Convert.ToHexString(i.ArgData)}";
    }

    static List<EMEVD.Event> Create(Dictionary<int,int> ids,bool combined){
        int Id(int n)=>ids.GetValueOrDefault(n,n);
        var events=new List<EMEVD.Event>();
        EMEVD.Event Start(){
            var ev=new EMEVD.Event(First+events.Count,EMEVD.Event.RestBehaviorType.Restart);
            events.Add(ev);
            ev.Instructions.Add(new(2000,2,new object[]{(byte)0}));
            return ev;
        }
        EMEVD.Instruction Has(int group,int n,bool active=true)=>new(4,5,new object[]{(sbyte)group,10000u,Id(n),(byte)(active?1:0),(sbyte)0,1f});
        EMEVD.Instruction Change(int n,bool add,uint who=10000)=>new(2004,add?8:21,new object[]{who,Id(n)});
        EMEVD.Instruction Wait(int group)=>new(0,0,new object[]{(sbyte)0,(byte)1,(sbyte)group});
        EMEVD.Instruction Restart()=>new(1000,4,new object[]{(byte)1});
        // Combined player scripts lack the Convergence summon-count marker.
        EMEVD.Instruction Summon(int group,bool alive)=>combined
            ?new(4,0,new object[]{(sbyte)group,35000u,(byte)(alive?0:1),(sbyte)0,1f})
            :Has(group,100875,alive);
        if(ids.ContainsKey(1505000)){
            var ev=Start();
            ev.Instructions.AddRange([Has(1,1505000),Summon(1,true),Wait(1),
                Change(5832,false,35000),Change(1506004,true,35000),
                Summon(2,false),new(1,1,new object[]{(sbyte)2,1}),Wait(2),
                Change(1505002,true),Has(0,1505000,false),Restart()]);
        }
        if(ids.ContainsKey(1637020)){
            foreach(bool enable in new[]{true,false})
                Start().Instructions.AddRange([Has(1,1637020),Has(1,1637000,!enable),Wait(1),
                    Change(1637020,false),Change(1637000,enable),Restart()]);
            Start().Instructions.AddRange([Has(1,1637000),Has(1,1637010,false),Wait(1),Change(1637010,true),
                Has(-1,1637000,false),Has(-1,1637010,false),Wait(-1),Change(1637010,false),Restart()]);
        }
        return events;
    }
}
