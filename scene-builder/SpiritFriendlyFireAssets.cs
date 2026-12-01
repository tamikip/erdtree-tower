using SoulsFormats;
// 自制骨灰误伤玩家：骨灰用的是敌人模型的动作，攻击行（AtkParam_Npc）带“对象：友方”（friendlyTarget）、弹体（Bullet）带“敌我都打”（isHitBothTeam）。
// 敌人用时“友方”是别的敌人，骨灰站在玩家一边时就打到玩家（例如亚人女王的魔法）。
// 从每只自制骨灰的行为（BehaviorParam 200000000 + 行为变体 × 1000 + 判定）出发，沿弹体的命中 / 间隔生成弹体走完整条链：
// 有伤害或挂特效的攻击行关掉 friendlyTarget（既没伤害也没特效的不影响人，不动），弹体关掉 isHitBothTeam。
// 这些行与同模型的敌人共用：敌人版本的范围攻击也不再伤到它的同伴，打玩家不变。可重复运行，其余参数逐字节不变。
static class SpiritFriendlyFireAssets {
    static int I(PARAM.Row r,string k)=>Convert.ToInt32(r[k].Value);
    static void Set(PARAM.Row r,string k,int v)=>r[k].Value=Convert.ChangeType(v,r[k].Value.GetType());
    static readonly string[] Damage=["atkPhys","atkMag","atkFire","atkThun","atkDark","atkStam"];
    static readonly string[] ChildBullets=["HitBulletID","intervalCreateBulletId"];
    public static void Patch(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging output required");
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        BinderFile F(string n)=>reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))==n);
        PARAM Read(string n,string d){var p=PARAM.Read(F(n).Bytes);p.ApplyParamdef(PARAMDEF.XmlDeserialize($"work/SoulsRandomizers/diste/Defs/{d}.xml"));return p;}
        var npcs=Read("NpcParam","NpcParam").Rows.ToDictionary(r=>r.ID);
        var behaviors=Read("BehaviorParam","BehaviorParam");
        var attacks=Read("AtkParam_Npc","AtkParam");var bullets=Read("Bullet","BulletParam");
        var atk=attacks.Rows.ToDictionary(r=>r.ID);var bul=bullets.Rows.ToDictionary(r=>r.ID);
        var defs=File.ReadAllLines(Path.Combine(input,"custom-spirit-definitions.tsv")).Where(l=>l.Trim()!="").ToArray();
        var variations=new HashSet<int>();
        for(int row=0;row<defs.Length;row++) {
            int model=int.Parse(defs[row].Split('|')[1]);
            foreach(var r in npcs.Values.Where(r=>r.ID/10000==10000+model&&r.ID%10000>=8000))variations.Add(I(r,"behaviorVariationId"));
        }
        var atkIds=new HashSet<int>();var bulletIds=new HashSet<int>();
        foreach(var b in behaviors.Rows.Where(b=>b.ID>=200000000&&variations.Contains(b.ID/1000-200000))) {
            int type=I(b,"refType"),id=I(b,"refId");if(id<=0)continue;
            if(type==0)atkIds.Add(id);else if(type==1)bulletIds.Add(id);
        }
        var queue=new Queue<int>(bulletIds);
        while(queue.Count>0) {
            if(!bul.TryGetValue(queue.Dequeue(),out var b))continue;
            int a=I(b,"atkId_Bullet");if(a>0)atkIds.Add(a);
            foreach(var k in ChildBullets){int c=I(b,k);if(c>0&&bulletIds.Add(c))queue.Enqueue(c);}
        }
        int atkFixed=0,bulletFixed=0;
        foreach(int id in atkIds) {
            // 有伤害，或挂着特效（例如恶兵的 11971 会再生成弹体）的才关；没伤害也没特效的“友方”攻击行不影响人，不动
            if(!atk.TryGetValue(id,out var r)||I(r,"friendlyTarget")==0||Damage.All(k=>I(r,k)==0)&&Enumerable.Range(0,5).All(n=>I(r,$"spEffectId{n}")<=0))continue;
            Set(r,"friendlyTarget",0);atkFixed++;
        }
        foreach(int id in bulletIds) {
            if(!bul.TryGetValue(id,out var r)||I(r,"isHitBothTeam")==0)continue;
            Set(r,"isHitBothTeam",0);bulletFixed++;
        }
        var atkBefore=PARAM.Read(F("AtkParam_Npc").Bytes);atkBefore.ApplyParamdef(attacks.AppliedParamdef);
        var bulBefore=PARAM.Read(F("Bullet").Bytes);bulBefore.ApplyParamdef(bullets.AppliedParamdef);
        F("AtkParam_Npc").Bytes=attacks.Write();F("Bullet").Bytes=bullets.Write();
        var touched=new[]{F("AtkParam_Npc").Name,F("Bullet").Name};
        var others=reg.Files.Where(f=>!touched.Contains(f.Name)).ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());
        Directory.CreateDirectory(output);var path=Path.Combine(output,"regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(path,reg);
        var check=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(path);
        foreach(var f in check.Files.Where(f=>others.ContainsKey(f.Name)))if(!f.Bytes.SequenceEqual(others[f.Name]))throw new Exception($"Unrelated param changed: {f.Name}");
        void Only(PARAM before,string name,string field,Func<PARAM.Row,bool> allowed) {
            var after=PARAM.Read(check.Files.Single(f=>f.Name==name).Bytes);after.ApplyParamdef(before.AppliedParamdef);var rows=after.Rows.ToDictionary(r=>r.ID);
            if(after.Rows.Count!=before.Rows.Count)throw new Exception($"Row count changed: {name}");
            foreach(var row in before.Rows)foreach(var cell in row.Cells) {
                var now=rows[row.ID][cell.Def.InternalName].Value;
                if(System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value,now))continue;
                if(cell.Def.InternalName!=field||Convert.ToInt32(now)!=0||!allowed(row))throw new Exception($"Unexpected change: {name} {row.ID} {cell.Def.InternalName}");
            }
        }
        Only(atkBefore,touched[0],"friendlyTarget",r=>atkIds.Contains(r.ID));
        Only(bulBefore,touched[1],"isHitBothTeam",r=>bulletIds.Contains(r.ID));
        Console.WriteLine($"Custom spirits: {variations.Count} behavior variations, {atkIds.Count} attacks, {bulletIds.Count} bullets; cleared friendlyTarget on {atkFixed} damaging attacks and isHitBothTeam on {bulletFixed} bullets");
    }
}
