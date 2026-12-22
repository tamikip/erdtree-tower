using SoulsFormats;

static class Charms {
 public const int First=977100,Effect=9748100;
 public static readonly (string zh,string tw,string en,string desc,string trad,string english)[] Items=[
 ("星星斗篷","星星斗篷","Star Cloak","遭敌人击伤时，向攻击者降下3颗星。冷却4秒。","遭敵人擊傷時，向攻擊者降下3顆星。冷卻4秒。","When struck, drop three stars on the attacker. Cooldown: 4s."),
 ("孢子囊","孢子囊","Spore Sac","战斗中每2秒生成一枚孢子，最多6枚。自动追击15米内的敌人。","戰鬥中每2秒生成一枚孢子，最多6枚。自動追擊15米內的敵人。","Stores a spore every 2s in battle, up to 6. Automatically pursues enemies within 15 m."),
 ("星星面纱","星星面紗","Star Veil","受击落星，与星星斗篷共用4秒冷却。另获得0.8秒无敌，冷却6秒。","受擊落星，與星星斗篷共用4秒冷卻。另獲得0.8秒無敵，冷卻6秒。","Shares Star Cloak’s falling stars and 4s cooldown. Also grants 0.8s invulnerability when hit, once every 6s."),
 ("恐慌项链","恐慌項鍊","Panic Necklace","遭敌人击伤后，精力恢复速度增加18，持续5秒。","遭敵人擊傷後，精力恢復速度增加18，持續5秒。","Taking a hit grants +18 stamina recovery speed for 5s."),
 ("天界壳","天界殼","Celestial Shell","生命高于50%时攻击提高10%，否则受到的伤害降低12%。","生命高於50%時攻擊提高10%，否則受到的傷害降低12%。","Above half HP, deal 10% more damage. Otherwise, take 12% less damage."),
 ("再生手环","再生手環","Band of Regeneration","每秒恢复最大生命的0.5%。","每秒恢復最大生命的0.5%。","Restores 0.5% of maximum HP per second."),
 ("圣骑士护盾","聖騎士護盾","Paladin's Shield","联机时，生命高于50%可替15米内队友分担20%伤害。最多留1点生命。","連線時，生命高於50%可替15米內隊友分擔20%傷害。至少保留1點生命。","In co-op above half HP, absorb 20% of damage to allies within 15 m. Cannot reduce you below 1 HP."),
 ("甲虫莎草纸","甲蟲莎草紙","Papyrus Scarab","己方骨灰连续命中同一敌人时，每次增伤5%，最多5层。换目标或中断4秒后重置。","己方骨灰連續命中同一敵人時，每次增傷5%，最多5層。換目標或中斷4秒後重置。","Spirit Ash hits on the same enemy build 5% damage per hit, up to 25%. Resets on target change or after 4s."),
 ("熔岩石","熔岩石","Magma Stone","近战命中使敌人灼烧3秒，每秒损失12点生命。重复命中刷新持续时间。","近戰命中使敵人灼燒3秒，每秒損失12點生命。重複命中刷新持續時間。","Melee hits burn enemies for 12 HP per second for 3s. Further hits refresh the duration.")];
 public static void Patch(PARAM acc,PARAM sp,PARAM actions,PARAM bullets,PARAM attacks){
  PARAM.Row Copy(PARAM p,int src,int id){
   if(p.Rows.Any(r=>r.ID==id))throw new Exception($"Charm ID in use: {id}");
   var r=new PARAM.Row(p.Rows.Single(x=>x.ID==src)){ID=id,Name="Starblade trial charm "+id};
   p.Rows.Add(r);return r;
  }
  void Set(PARAM.Row row,string key,object value)=>row[key].Value=Convert.ChangeType(value,row[key].Value.GetType());
  PARAM.Row Buff(int index,float life=-1,float rate=1){
   var row=Copy(sp,9670020,Effect+index);Set(row,"effectEndurance",life);
   foreach(var k in new[]{"physics","magic","fire","thunder","dark"})Set(row,k+"AttackRate",rate);
   return row;
  }
  for(int i=0;i<Items.Length;i++){
   int group=29100+i;
   if(acc.Rows.Any(r=>Convert.ToInt32(r["accessoryGroup"].Value)==group||Convert.ToInt32(r["iconId"].Value)==49380+i))throw new Exception("Accessory collision");
   var row=Copy(acc,960100,First+i);Set(row,"refId",Effect+i);Set(row,"sortId",971000+i);Set(row,"accessoryGroup",group);
   Set(row,"iconId",49380+i);Set(row,"sellValue",0);Set(row,"isDrop",0);
   var resident=Buff(i);
   if(i==5){Set(resident,"motionInterval",1);Set(resident,"changeHpRate",-.5f);}
  }
  Set(Buff(10,5),"staminaRecoverChangeSpeed",18);
  Buff(11,-1,1.10f);
  var defense=Buff(12);
  foreach(var k in new[]{"slash","blow","thrust","neutral","magic","fire","thunder","dark"})Set(defense,k+"DamageCutRate",.88f);
  var burn=Copy(sp,9670040,Effect+13);
  Set(burn,"vfxId",-1);Set(burn,"effectEndurance",3.05f);Set(burn,"motionInterval",1f);Set(burn,"changeHpPoint",12);
  for(int i=0;i<4;i++){
   int id=Effect+20+i;
   var trigger=Copy(sp,9670044,id);Set(trigger,"behaviorId",id);
   var action=Copy(actions,9670044,id);Set(action,"refId",id);
   var shot=Copy(bullets,10400000,id);Set(shot,"atkId_Bullet",id);
   var atk=Copy(attacks,40000,id);Set(atk,"atkMag",i==3?110:155);
   Set(atk,"atkSuperArmor",i==3?1:2);
   Set(shot,"life",i==3?3f:1.4f);Set(shot,"hitRadius",i==3?.24f:.47f);
   Set(shot,"homingAngle",i==3?32:4);Set(shot,"initVellocity",i==3?6:18);
   if(i!=3)Set(shot,"sfxId_Bullet",450355);
  }
 }
 public static void Messages(BND4 b,string lang,bool check=false){
  foreach(var key in new[]{13,23,27}){
   var f=b.Files.Single(x=>x.ID==key);var msg=FMG.Read(f.Bytes);
   for(int i=0;i<Items.Length;i++){
    var t=Items[i];
    var text=lang switch{"zhocn"=>key==13?t.zh:t.desc,"zhotw"=>key==13?t.tw:t.trad,_=>key==13?t.en:t.english};
    if(check){if(msg.Entries.Single(r=>r.ID==First+i).Text!=text)throw new Exception("Charm FMG mismatch");continue;}
    if(msg.Entries.Any(r=>r.ID==First+i))throw new Exception("Charm FMG collision");
    msg.Entries.Add(new FMG.Entry(First+i,text));
   }
   if(!check){msg.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));f.Bytes=msg.Write();}
  }
 }
}
