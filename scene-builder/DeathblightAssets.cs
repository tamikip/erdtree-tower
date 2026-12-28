using SoulsFormats;
using SoulsFormats.Cryptography;

// Enemy deathblight uses the native buildup meter. Never route a tower proc to the player's lethal state 117.
static class DeathblightAssets {
    const int Debuff=9661000;
    const string Name="Tower enemy deathblight";
    static readonly string[] Damage=["slash","blow","thrust","neutral","magic","fire","thunder","dark"];
    static readonly string[] Ailments=["Poizon","Disease","Blood","Freeze","Sleep","Madness"];
    static int Int(PARAM.Row r,string field)=>Convert.ToInt32(r[field].Value);
    static void Set(PARAM.Row r,string field,object value)=>r[field].Value=Convert.ChangeType(value,r[field].Value.GetType());

    // Keys are source NPCs, not mutable boss pool indices. 999 denotes explicit immunity.
    static Dictionary<int,int> Resistances() {
        var result=new Dictionary<int,int>();
        void Add(int value,params int[] ids) {foreach(int id in ids)result.Add(id,value);}
        Add(79,
            36600612,36601220,36610000,36620000,39500000,39501138,39504038,41500000,43800000,43810000,
            54100081,54210000,55110000,58500000,59900000,60600000);
        Add(105,
            22720000,34700000,34715120,36500000,36700000,37010000,37011930,37020000,37020024,38100000,
            38100932,38102932,40700000,40710010,40900000,41000000,41000910,41002910,41010000,41100000,
            41200000,41200910,41600000,41610210,41620000,41630000,41640000,41650000,41660000,41670000,
            42100000,43000000,43210000,43210026,43211026,43212020,43400000,43400910,43400940,43401940,
            43410000,43710000,43720000,43730000,43760000,43761756,43766056,43770000,43850000,45500000,
            51900000,51920000,52400000,55210081,55230000,55250000,55260000,55400000,56510000,56610000,
            57200000,57400000,57600000,57610000,58800000,59000000,62310000);
        Add(140,
            21400000,21403050,21403150,30000000,30001014,30002014,30003214,30100000,30101172,30102172,
            30200000,30600000,30610000,30610072,31700000,31800000,34000000,34000940,34000952,34001110,
            34500000,34510000,34510912,35000000,35001172,35002020,35004012,35100000,35100920,35101920,
            35102920,35500000,35500930,36100000,36200000,37000000,37030000,37030012,37040000,37040940,
            39000000,39000020,39700000,39701272,39701910,39701942,39702072,39702942,39703172,40500000,
            41300000,41300032,41301030,41301932,41700000,42010000,42200000,42400000,42410150,43110000,
            43111110,43113010,43113906,43114010,43120000,43120020,43121120,43122020,43130000,43130030,
            43131030,43132030,43133030,43140000,43140140,43141040,43142040,43143040,43160000,43160156,
            43160256,43161056,43162056,43163056,43510000,43510110,43520000,43521120,43530000,43530020,
            43531130,43540000,43541040,43560000,43561056,45600000,45610068,46000000,46010920,46020000,
            46900008,48200000,48200920,48200930,50200087,50300094,50400000,50600000,50610000,50800000,
            50810000,51600000,52100088,52410000,52500000,52700000,52710000,53000082,53110000,53110190,
            53111090,53207086,53600000,53900000,53910000,55500000,55900000,56000000,57500000,58100980,
            58300000,58400000,58400080,58400390,59310000,59800000,62100000,62330000,62900000,62910000);
        Add(192,
            21000000,21000820,21002922,21101072,21300014,21300534,22700000,30500051,30500140,31000000,
            31000020,31000931,31500010,31810000,31811024,31811032,32500033,32510010,32511030,32520054,
            33000000,33000940,33001940,34600000,34600913,34600930,34600941,34601952,34715268,35600000,
            35600042,35600172,35600972,35700038,35700172,36000000,36001933,36300000,38000000,38000920,
            38000940,38001040,38001940,39010000,39011042,39100000,40000000,40200000,40200920,42700000,
            42900000,42900010,42900920,43820000,43825026,43826033,43830000,43840000,44200000,45700000,
            45800000,45800030,46030910,46300912,47210070,47300040,47500014,47500030,48100920,48110040,
            49500020,49600050,50000092,50100098,50110084,50110091,50510000,51300099,56300000,56400000,
            57800095,59500087,62510000,71000030);
        Add(315,
            20310024,21900078,25000000,25000010,25000933,25000941,25001066,25001933,33600000,33601265,
            33602265,33700000,37500000,41710000,42800000,44410020,44600000,44800000,44800912,44800930,
            44810000,44810912,45110066,46200062,46400007,46500262,46800032,46801940,47200070,47200134,
            48000068,48001935,49100026,49100940,49110052,49800020,49801020,50700000,51100000,51200085,
            52000097,52201089,52510000,53800000,55000000,55917587,59600000,63100000);
        Add(678,
            21200056,21202056,33610000,33710000,44820000,44830000,46400942,46700065);
        Add(999,
            30101651,30800000,30800912,32520921,33200000,33300000,33500000,33500920,33500930,33500940,
            33501920,33501930,33501940,33502920,33502940,36640012,36640920,38500000,38500012,38501012,
            38502012,38600000,41910000,42600000,42600110,42600512,42600940,42601920,42601940,42602932,
            43150000,43150012,43152052,43153052,43550000,43550020,43750000,44300000,44700000,44700938,
            44701938,44900000,44910000,46600910,47700000,47700165,47700250,47701165,50900000,52600000,
            55130000,55700000,57900095,57901095,58700000,58700481,58710095,58720091,59400000,59700000);
        return result;
    }

    static Dictionary<int,int> Targets(string input) {
        var values=Resistances();
        var targets=new Dictionary<int,int>();
        IEnumerable<string[]> Pool(string file)=>File.ReadLines(Path.Combine(input,file)).Where(l=>!string.IsNullOrWhiteSpace(l)).Select(l=>l.Split('|'));
        foreach(var p in Pool("enemy-pools.txt")) {
            int source=p.Length>8?int.Parse(p[7]):int.Parse(p[2])*10000;
            targets[900000000+source]=values[source];
        }
        foreach(var p in Pool("boss-pool.txt")) {
            int id=950000000+2*int.Parse(p[2]),value=values[int.Parse(p[4])];
            targets.Add(id,value);targets.Add(id+1,value);
        }
        targets.Add(950000344,values[35600172]);
        targets.Add(950000345,values[35700172]);
        foreach(int id in new[]{21202056,47200070})targets.Add(id,values[id]);
        // No matching source rows for Nightlords. Keep their explicit immunities and use high boss resistance otherwise.
        foreach(int id in new[]{49010010,75000084,75110010,75200020,75210000,75300010,75610000,76600000})targets.Add(id,678);
        targets.Add(81320000,140); // The fixed DPS dummy separately receives 90030 at spawn.
        return targets;
    }

    // Outgoing skills, weapon reinforcement series, spells, Deadeye and spell-quality variants only.
    static bool Outgoing(int id)=>id is 1789 or 1794 or >=6800 and <=6805 or >=108000 and <=108375
        or 1502000 or 1504000 or 1504001 or 9810067 or >=80000028 and <=80000035;

    static bool ExpansionOutgoing(int id)=>id is >=6806 and <=6812 or 6820602 or 50000727
        or 391332 or 1502101 or 1507002 or 1728303 or 1729210 or 21620005
        or >=21621005 and <=21621008 or 21622005 or 21623005;

    static int PatchEffects(PARAM effects) {
        var lethal=effects.Rows.Single(r=>r.ID==70);
        if(Int(lethal,"stateInfo")!=117)throw new Exception("Unexpected player deathblight template");
        var proc=new PARAM.Row(lethal){ID=Debuff,Name=Name};
        Set(proc,"effectEndurance",20f);Set(proc,"stateInfo",0);Set(proc,"disableCurse",1);
        Set(proc,"effectTargetPlayer",0);Set(proc,"effectTargetAI",1);Set(proc,"vfxId",500);
        foreach(string key in Damage)Set(proc,key+"DamageCutRate",1.2f);
        foreach(string key in Ailments)Set(proc,"regist"+key+"ChangeRate",0.5f);
        var old=effects.Rows.SingleOrDefault(r=>r.ID==Debuff);
        if(old!=null) {
            if(old.Name!=Name)throw new Exception($"Effect collision: {Debuff}");
            effects.Rows.Remove(old);
        }
        effects.Rows.Add(proc);
        int count=0,extra=0;
        foreach(var row in effects.Rows.Where(r=>(Outgoing(r.ID)||ExpansionOutgoing(r.ID))&&Int(r,"curseAttackPower")>0)) {
            if(Int(row,"stateInfo")!=116||Int(row,"replaceSpEffectId") is not (70 or Debuff))
                throw new Exception($"Unexpected buildup effect {row.ID}");
            Set(row,"changeHpRate",0f);Set(row,"effectEndurance",0.1f);Set(row,"motionInterval",1f);
            Set(row,"effectTargetPlayer",0);Set(row,"replaceSpEffectId",Debuff);
            if(Outgoing(row.ID))count++;else extra++;
        }
        if(count!=228)throw new Exception($"Review outgoing deathblight effects: {count}");
        effects.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));
        return count+extra;
    }

    static void PatchNpcs(PARAM npcs,Dictionary<int,int> targets) {
        var rows=npcs.Rows.ToDictionary(r=>r.ID);
        foreach(var (id,value) in targets) {
            var row=rows[id];
            var slots=Enumerable.Range(0,32).Select(i=>"spEffectID"+i).ToArray();
            if(value==999) {
                if(Int(row,"resist_curse")!=999||!slots.Any(k=>Int(row,k)==90030))throw new Exception($"Check immunity: {id}");
                continue;
            }
            Set(row,"resist_curse",value);Set(row,"resistCorrectId_curse",-1);
            // 6950 and 6951 are curse-only x5/x3 multipliers on the original enemy.
            foreach(var slot in slots)if(Int(row,slot) is 90030 or 6950 or 6951)Set(row,slot,-1);
        }
    }

    public static void Patch(string input,string output,string defs,string baseAssets=null) {
        string source=Path.GetFullPath(Path.Combine(input,"regulation.bin")),path=Path.GetFullPath(Path.Combine(output,"regulation.bin"));
        if(string.Equals(source,path,StringComparison.OrdinalIgnoreCase))throw new Exception("Separate staging output required");
        var reg=RegulationDecryptor.DecryptERRegulation(source);
        BinderFile FileOf(string table)=>reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))==table);
        PARAM Read(byte[] bytes,string def) {
            var p=PARAM.Read(bytes);p.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(defs,def+".xml")));return p;
        }
        var sf=FileOf("SpEffectParam");var nf=FileOf("NpcParam");
        var effects=Read(sf.Bytes,"SpEffect");var npcs=Read(nf.Bytes,"NpcParam");
        var targets=Targets(baseAssets??input);
        int count=PatchEffects(effects);PatchNpcs(npcs,targets);
        sf.Bytes=effects.Write();nf.Bytes=npcs.Write();
        Directory.CreateDirectory(output);
        RegulationDecryptor.EncryptERRegulation(path,reg);
        var reread=RegulationDecryptor.DecryptERRegulation(path).Files.ToDictionary(f=>f.Name);
        foreach(var file in reg.Files)if(!file.Bytes.SequenceEqual(reread[file.Name].Bytes))throw new Exception($"Failed round trip: {file.Name}");
        var checkEffects=Read(reread[sf.Name].Bytes,"SpEffect");var checkNpcs=Read(reread[nf.Name].Bytes,"NpcParam");
        PatchEffects(checkEffects);PatchNpcs(checkNpcs,targets);
        if(!sf.Bytes.SequenceEqual(checkEffects.Write())||!nf.Bytes.SequenceEqual(checkNpcs.Write()))throw new Exception("Deathblight patch is not idempotent");
        Console.WriteLine($"Deathblight: {count} sources, {targets.Count(t=>t.Value!=999)} susceptible, {targets.Count(t=>t.Value==999)} immune");
    }
}
