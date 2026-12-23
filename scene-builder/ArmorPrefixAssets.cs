using SoulsFormats;
using System.Globalization;

/// 防具主词条（src/armor_prefix.rs）需要的特效行：编号 First + 前缀序号 × 100 + 品质 × 10 + k。
/// 数值与 src/armor_prefix.rs 的 value / value2 / cocktail 同步；运行时由 native/src/armor_mechanics.rs 按条件挂上、摘下。
/// 只在 SpEffectParam 里加行（重复运行先去掉上一次生成的），其他表逐字节不变；写出 scene-assets/armor-prefix-rows.tsv 供测试核对。
static class ArmorPrefixAssets {
    public const int First=9910000;
    // 顺序与 ArmorPrefix::ALL 一致
    static readonly string[] Names=["静心","血涌","背水","绝境","泡盾","破绽","怒意","转念","反扑","残躯","处刑","饮血","搏命","巧手","残心","碎骨","余裕","回光","飞鸿","寸劲","见切","疾风","鸡尾酒","壁垒","反震","坠星","碾压","狂乱共鸣","优雅","乘势","凝聚","涌流","迸发","盈满"];
    static int Index(string name)=>Array.IndexOf(Names,name) is var i and >=0?i:throw new Exception($"Unknown prefix {name}");
    static readonly string[] Cut=["neutralDamageCutRate","slashDamageCutRate","blowDamageCutRate","thrustDamageCutRate","magicDamageCutRate","fireDamageCutRate","thunderDamageCutRate","darkDamageCutRate"];
    static readonly string[] Attack=["physicsAttackPowerRate","magicAttackPowerRate","fireAttackPowerRate","thunderAttackPowerRate","darkAttackPowerRate"];
    static void Set(PARAM.Row r,string k,object v)=>r[k].Value=Convert.ChangeType(v,r[k].Value.GetType(),CultureInfo.InvariantCulture);
    static double[] V(params double[] v)=>v;

    public static void Patch(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging output required");
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        var originals=reg.Files.ToDictionary(f=>f.Name,f=>f.Bytes.ToArray());
        var file=reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name.Replace('\\','/'))=="SpEffectParam");
        var defs=Environment.GetEnvironmentVariable("TOWER_PARAMDEFS")??"work/SoulsRandomizers/diste/Defs";
        var def=PARAMDEF.XmlDeserialize(Path.Combine(defs,"SpEffect.xml"));
        var effects=PARAM.Read(file.Bytes);effects.ApplyParamdef(def);
        bool LegacyOurs(PARAM.Row r)=>r.ID>=9897000&&r.ID<9899500&&r.Name?.StartsWith("Tower armor prefix ")==true;
        bool Ours(PARAM.Row r)=>(r.ID>=First&&r.ID<First+Names.Length*100)||LegacyOurs(r);
        if(effects.Rows.Any(r=>Ours(r)&&r.Name?.StartsWith("Tower armor prefix ")!=true))throw new Exception("Armor prefix ID collision");
        int removed=effects.Rows.RemoveAll(Ours);
        var rows=effects.Rows.ToDictionary(r=>r.ID);
        PARAM.Row blank=rows[9600011];
        // 虚血（玛莲妮亚的大卢恩）：stateInfo 449
        var rallySource=effects.Rows.Where(r=>Convert.ToInt32(r["stateInfo"].Value)==449).OrderBy(r=>r.ID).FirstOrDefault()??throw new Exception("No regain (stateInfo 449) effect");
        var manifest=new List<string>{"# 编号\t前缀\t品质\tk\t说明"};
        PARAM.Row Add(string name,int tier,int k,PARAM.Row source,string note)=>AddAt(name,tier*10+k,tier,k,source,note);
        PARAM.Row AddAt(string name,int offset,int tier,int k,PARAM.Row source,string note) {
            if(offset<0||offset>=100)throw new Exception($"Offset out of range {name} {offset}");
            int id=First+Index(name)*100+offset;
            var r=new PARAM.Row(source){ID=id,Name=$"Tower armor prefix {name} {tier} {k}"};
            foreach(var (f,v) in new (string,object)[]{("iconId",-1),("effectEndurance",-1f),("spCategory",0),("categoryPriority",0),("saveCategory",-1),("dontDeleteOnDead",0),("artsConsumptionRate",1f)})Set(r,f,v);
            effects.Rows.Add(r);manifest.Add($"{id}\t{name}\t{tier}\t{k}\t{note}");return r;
        }
        void Cuts(PARAM.Row r,double factor){foreach(var f in Cut)Set(r,f,(float)factor);}
        void Attacks(PARAM.Row r,double factor){foreach(var f in Attack)Set(r,f,(float)factor);}
        void EnemyTarget(PARAM.Row r){foreach(var f in new[]{"effectTargetSelf","effectTargetSelfTarget","effectTargetOpposeTarget","effectTargetEnemy","effectTargetAI"})Set(r,f,1);}
        for(int t=0;t<4;t++) {
            // 静心：精力恢复 + 减伤（单手持握时）
            {var r=Add("静心",t,0,blank,"单手持握");Set(r,"staminaRecoverChangeSpeed",(int)V(4,6,8,10)[t]);Cuts(r,1-V(3,4,5,6)[t]/100);}
            // 血涌：魔法 / 祷告 / 战技攻击力（照原版带攻击类型过滤的护符行）
            foreach(var (k,template,what) in new[]{(0,330010,"魔法"),(1,330500,"祷告"),(2,312310,"战技")}) {
                var r=Add("血涌",t,k,rows[template],$"血量低于一半：{what}");
                foreach(var e in new[]{"physics","magic","fire","thunder","dark"})Set(r,e+"AttackRate",(float)(1+V(20,30,40,50)[t]/100));
                foreach(var target in new[]{"Player","Enemy"})foreach(var e in new[]{"Physics","Magic","Fire","Thunder","Dark"})Set(r,$"atk{target}DmgCorrectRate_{e}",1f);
            }
            // 背水：失去 k 成血量
            for(int k=1;k<=9;k++){var r=Add("背水",t,k,blank,$"失去 {k}0% 血量");Attacks(r,1+k*V(2,3,4,6)[t]/100);}
            // 绝境：低于 20% 一档、低于 10% 两档
            for(int k=1;k<=2;k++){var r=Add("绝境",t,k,blank,$"第 {k} 档");Attacks(r,1+k*V(8,12,16,20)[t]/100);}
            // 泡盾：原版珍珠泡状露滴的泡泡（受伤就消失），不限时
            Add("泡盾",t,0,rows[3507],"泡状护盾");
            // 破绽：挂在敌人身上 5 秒
            {var r=Add("破绽",t,0,blank,"敌人受到的伤害提高");EnemyTarget(r);Cuts(r,1+V(10,15,20,25)[t]/100);Set(r,"effectEndurance",5f);}
            // 怒意：双手持握时
            {var r=Add("怒意",t,0,blank,"双手持握");Attacks(r,1+V(18,20,22,25)[t]/100);Cuts(r,1+V(8,10,12,15)[t]/100);}
            // 反扑：虚血夺回
            {var r=Add("反扑",t,0,rallySource,"虚血夺回");foreach(var f in new[]{"effectTargetSelf","effectTargetPlayer","effectTargetLive"})Set(r,f,1);Set(r,"regainRate",(float)(V(40,60,80,100)[t]/100));}
            // 残躯：低于 40% 起每 10% 一档
            for(int k=1;k<=4;k++){var r=Add("残躯",t,k,blank,$"第 {k} 档");Cuts(r,1-k*V(2.5,3.5,4,5)[t]/100);}
            // 搏命：低于 20% 一档、低于 10% 两档
            for(int k=1;k<=2;k++){var r=Add("搏命",t,k,blank,$"第 {k} 档");Set(r,"saAttackPowerRate",(float)(1+k*V(4,6,8,10)[t]/100));}
            // 残心：见切后的下一次攻击
            {var r=Add("残心",t,0,blank,"见切后的下一次攻击");Attacks(r,1+V(15,22,30,40)[t]/100);Set(r,"saAttackPowerRate",(float)(1+V(15,22,30,40)[t]/100));}
            // 碎骨：满蓄力重击
            {var r=Add("碎骨",t,0,blank,"满蓄力重击");Set(r,"saAttackPowerRate",(float)(1+V(10,15,20,30)[t]/100));}
            // 鸡尾酒：攻击 / 减伤 / 精力恢复 / 削韧（回血、回专注由 DLL 直接加）
            double[] c=t switch{0=>V(3,3,5,0.3,2,5),1=>V(5,5,8,0.5,3,8),2=>V(7,7,11,0.7,4,11),_=>V(10,10,15,1,5,15)};
            {var r=Add("鸡尾酒",t,0,blank,"攻击力");Attacks(r,1+c[0]/100);}
            {var r=Add("鸡尾酒",t,1,blank,"减伤");Cuts(r,1-c[1]/100);}
            {var r=Add("鸡尾酒",t,2,blank,"精力恢复");Set(r,"staminaRecoverChangeSpeed",(int)c[2]);}
            {var r=Add("鸡尾酒",t,5,blank,"削韧");Set(r,"saAttackPowerRate",(float)(1+c[5]/100));}
            // 壁垒：k = 层数 − 1
            for(int k=0;k<(int)V(3,4,5,6)[t];k++){var r=Add("壁垒",t,k,blank,$"{k+1} 层");Cuts(r,1-(k+1)*V(2,2.5,3,3)[t]/100);}
            // 狂乱共鸣：挂在敌人身上，k = 异常种数 − 1
            for(int k=0;k<6;k++){var r=Add("狂乱共鸣",t,k,blank,$"{k+1} 种异常");EnemyTarget(r);Cuts(r,1+(k+1)*V(9,12,15,21)[t]/100);}
            // 优雅：k = 层数 − 1
            for(int k=0;k<10;k++){var r=Add("优雅",t,k,blank,$"{k+1} 层");Attacks(r,1+(k+1)*V(2,3,4,5)[t]/100);}
            // 乘势：k = 层数 − 1，战技攻击力（照血涌的战技行）；k=3 满层战技霸体
            for(int k=0;k<3;k++) {
                var r=Add("乘势",t,k,rows[312310],$"{k+1} 层：战技");
                foreach(var e in new[]{"physics","magic","fire","thunder","dark"})Set(r,e+"AttackRate",(float)(1+(k+1)*V(6,7,8,10)[t]/100));
                foreach(var target in new[]{"Player","Enemy"})foreach(var e in new[]{"Physics","Magic","Fire","Thunder","Dark"})Set(r,$"atk{target}DmgCorrectRate_{e}",1f);
            }
            {var r=Add("乘势",t,3,blank,"满层战技不被打断");Set(r,"toughnessDamageCutRate",0f);}
            // 凝聚：k = 法球数 − 1，魔法、祷告专注消耗
            for(int k=0;k<7;k++){var r=Add("凝聚",t,k,blank,$"{k+1} 颗");foreach(var f in new[]{"magicConsumptionRate","miracleConsumptionRate"})Set(r,f,(float)(1-(k+1)*V(5,5,7,7)[t]/100));}
            // 涌流：编号偏移 品质 × 14 + 祷告 × 7 + (法球数 − 1)，照血涌的魔法 / 祷告行
            foreach(var (kind,template,what) in new[]{(0,330010,"魔法"),(1,330500,"祷告")})for(int n=1;n<=7;n++) {
                var r=AddAt("涌流",t*14+kind*7+n-1,t,n,rows[template],$"{n} 颗：{what}");
                foreach(var e in new[]{"physics","magic","fire","thunder","dark"})Set(r,e+"AttackRate",(float)(1+n*V(6,9,12,15)[t]/100));
                foreach(var target in new[]{"Player","Enemy"})foreach(var e in new[]{"Physics","Magic","Fire","Thunder","Dark"})Set(r,$"atk{target}DmgCorrectRate_{e}",1f);
            }
        }
        effects.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));
        var before=PARAM.Read(originals[file.Name]);before.ApplyParamdef(def);
        var after=effects.Rows.ToDictionary(r=>r.ID);
        foreach(var row in before.Rows.Where(r=>!Ours(r)))foreach(var cell in row.Cells)
            if(!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value,after[row.ID][cell.Def.InternalName].Value))throw new Exception($"Existing effect changed: {row.ID}");
        file.Bytes=effects.Write();
        Directory.CreateDirectory(output);var dest=Path.Combine(output,"regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(dest,reg);
        if(new FileInfo(dest).Length>=4799*1024)throw new Exception("Regulation size limit exceeded");
        var check=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(dest);
        foreach(var f in check.Files)if(!f.Bytes.SequenceEqual(f.Name==file.Name?file.Bytes:originals[f.Name]))throw new Exception("Regulation roundtrip mismatch");
        File.WriteAllLines(Path.Combine(output,"armor-prefix-rows.tsv"),manifest);
        Console.WriteLine($"Armor prefix effects: {manifest.Count-1} rows written ({removed} previous removed), regain template {rallySource.ID}; other effects and tables preserved");
    }
}
