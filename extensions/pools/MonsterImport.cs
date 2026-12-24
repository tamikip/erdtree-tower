using SoulsFormats;
using System.Security.Cryptography;

sealed partial class Pools
{
    void ImportConvergence(Table npcs,Table ai){
        string reg=Path.Combine(conv,"regulation.bin");
        bool isRawConv=File.Exists(reg)&&Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(reg)))=="548BF324D608FB7B48F28B3657FCD2AD41B08B251858847D6CE89663676DD226";
        var convParent=Path.GetDirectoryName(Path.GetFullPath(conv).TrimEnd(Path.DirectorySeparatorChar,Path.AltDirectorySeparatorChar));
        var convPackId=convParent!=null?Path.Combine(convParent,"pack.id"):"";
        bool isInstalledConv=File.Exists(reg)&&File.Exists(Path.Combine(conv,"expansion-encounters.tsv"))
            &&File.Exists(convPackId)&&File.ReadAllText(convPackId).Trim()=="convergence";
        Require(isRawConv||isInstalledConv,"Expected Convergence 3.0.4.1 mod folder");
        var data=new Tables(conv,defs);
        var selected=Additions.Where(x=>x.Pack=="convergence").ToArray();
        var source=data.Get("NpcParam",selected.Select(x=>x.Source).ToHashSet());
        var thoughts=data.Get("NpcThinkParam",selected.Select(x=>x.Think).ToHashSet());
        var models=target.Get("ChrModelParam");
        var sourceModels=data.Get("ChrModelParam");
        var resist=target.Get("ResistCorrectParam");
        var otherResist=data.Get("ResistCorrectParam");
        var effects=target.IDs("SpEffectParam");
        var missiles=new HashSet<int>();
        var nativeGoals=ai.Rows.Values.Select(r=>Number(r,"battleGoalID")).ToHashSet();
        var behaviors=target.Get("BehaviorParam");
        var attacks=target.Get("AtkParam_Npc");
        var ids=selected.Select(x=>x.Model).ToHashSet();
        var actionMap=data.Get("BehaviorParam").Rows.Values.ToLookup(r=>r.ID%100000000/1000);
        var donorAttacks=data.Get("AtkParam_Npc");
        var busy=behaviors.Rows.Keys.Select(i=>i%100000000/1000)
            .Concat(npcs.Rows.Values.Select(r=>Number(r,"behaviorVariationId"))).ToHashSet();
        var sourceVars=source.Rows.Values.Select(r=>Number(r,"behaviorVariationId")).ToHashSet();
        var attackIds=new Dictionary<int,int>();
        int nextAttack=805000000;
        int Effect(int id){
            if(id<=0)return id;
            int mapped=Map("SpEffectParam",id);
            Require(effects.Contains(mapped),"Missing NPC effect: "+id);
            return mapped;
        }
        int Attack(int id){
            if(attackIds.TryGetValue(id,out int index))return index;
            int dest=id;
            if(attacks.Rows.ContainsKey(dest)){
                while(attacks.Rows.ContainsKey(nextAttack))nextAttack++;
                dest=nextAttack++;
            }
            var copy=attacks.Add(donorAttacks[id],dest);
            for(int i=0;i<5;i++){
                string key="spEffectId"+i;
                Set(copy,key,Effect(Number(copy,key)));
            }
            attackIds[id]=dest;
            return dest;
        }
        foreach(var x in selected){
            Require(!models.Rows.ContainsKey(x.Model)&&!npcs.Rows.ContainsKey(x.Source),"Model/NPC conflict "+x.Cn);
            models.Add(sourceModels[x.Model],x.Model);
            var row=npcs.Add(source[x.Source],x.Source);
            foreach(var c in row.Cells){
                string name=c.Def.InternalName;
                if(name.StartsWith("spEffectID")&&int.TryParse(name[10..],out _))Set(row,name,Effect(Number(row,name)));
                if(name.StartsWith("resistCorrectId_")){
                    int key=Number(row,name);
                    if(key>0&&!resist.Rows.ContainsKey(key))resist.Add(otherResist[key],key);
                }
            }
            var original=thoughts[x.Think];
            int goal=Number(original,"battleGoalID");
            Require(Number(original,"logicId")==10000&&goal>0&&Number(row,"hitHeight")>0,"Unsupported AI "+x.Cn);
            if(!ai.Rows.ContainsKey(x.Think))ai.Add(original,x.Think);
            Require(Number(ai[x.Think],"battleGoalID")==goal&&Number(ai[x.Think],"logicId")==10000,"Incompatible AI "+x.Cn);
            if(!nativeGoals.Contains(goal))CopyActorAsset($"script/{goal:D6}_battle.luabnd.dcx");
            CopyActorAsset($"action/script/{x.Label}.hks");
            foreach(string file in Directory.GetFiles(Path.Combine(conv,"chr"),x.Label+"*")
                .Where(f=>Path.GetFileName(f)[x.Label.Length] is '.' or '_')){
                string name=Path.GetFileName(file);
                if(name.EndsWith(".dcx"))CopyActorAsset("chr/"+name);
            }
            string fx="sfx/sfxbnd_"+x.Label+".ffxbnd.dcx";
            if(File.Exists(Path.Combine(conv,fx)))CopyActorAsset(fx);

            // Never replace base-game actions. Preserve the family used by fallback lookups.
            int from=Number(row,"behaviorVariationId"), to=from;
            if(busy.Contains(from)){
                to=Enumerable.Range(from/100*100+1,99).Reverse().First(k=>!busy.Contains(k)&&!sourceVars.Contains(k));
            }
            busy.Add(to);
            Set(row,"behaviorVariationId",to);
            Require(actionMap.Contains(from),"Missing actions: "+x.Cn);
            foreach(var behavior in actionMap[from]){
                var copy=behaviors.Add(behavior,checked(behavior.ID+(to-from)*1000));
                Set(copy,"variationId",to);
                int reference=Number(copy,"refId");
                switch(Number(copy,"refType")){
                    case 0:Set(copy,"refId",Attack(reference));break;
                    case 1:
                        int missile=Map("Bullet",reference);
                        missiles.Add(reference);
                        Set(copy,"refId",missile);
                        break;
                    case 2:Set(copy,"refId",Effect(reference));break;
                    default:throw new InvalidDataException("Unrecognised NPC attack reference");
                }
            }
        }
        var sourceBullets=data.Get("Bullet");
        var bullets=target.Get("Bullet");
        var playerAttacks=target.IDs("AtkParam_Pc");
        var pending=new Queue<int>(missiles);
        int added=0;
        while(pending.TryDequeue(out int id)){
            var donor=sourceBullets[id];
            var bullet=bullets[Map("Bullet",id)];
            foreach(string field in new[]{"HitBulletID","intervalCreateBulletId"}){
                int child=Number(donor,field);
                if(child<=0)continue;
                Require(Number(bullet,field)==Map("Bullet",child),"Bullet link mismatch "+id);
                if(missiles.Add(child))pending.Enqueue(child);
            }
            int damage=Number(donor,"atkId_Bullet");
            if(damage<=0)continue;
            int dest=Number(bullet,"atkId_Bullet");
            if(!donorAttacks.Rows.ContainsKey(damage)){
                Require(playerAttacks.Contains(dest),"Missing skill damage "+dest);
                continue;
            }
            Require(dest==damage,"Unexpected NPC bullet attack remap "+id);
            if(!attacks.Rows.ContainsKey(dest)){
                Require(Attack(damage)==dest,"Missing NPC damage "+dest);
                added++;
            }
        }
        Console.WriteLine($"Verified {missiles.Count} projectiles, restored {added} NPC damage rows");
        var throws=target.Get("ThrowParam");
        foreach(var r in data.Get("ThrowParam").Rows.Values.Where(r=>ids.Contains(Number(r,"AtkChrId"))||ids.Contains(Number(r,"DefChrId")))){
            var prior=throws[r.ID];
            Require(new[]{"AtkChrId","DefChrId","throwTypeId","atkAnimId","defAnimId"}.All(k=>Number(prior,k)==Number(r,k)),
                "Throw mismatch: "+r.ID);
        }
        Console.WriteLine($"Convergence: {selected.Length} NPCs, {attackIds.Count} attack references checked");
    }
    void CopyActorAsset(string relative){
        var file=Path.Combine(conv,relative);
        var prior=Path.Combine(input,relative);
        Require(File.Exists(file)&&new FileInfo(file).Length>0,"Missing "+relative);
        if(File.Exists(prior)){
            Require(File.ReadAllBytes(file).AsSpan().SequenceEqual(File.ReadAllBytes(prior)),"Refusing to replace "+relative);
            return;
        }
        File.Copy(file,Dest(relative),true);
    }
}
