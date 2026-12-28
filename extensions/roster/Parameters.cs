using SoulsFormats;
using System.Text;
partial class Roster {
 void Parameters(){
  var target=new Tables(src,defs);
  var npc=target.Get("NpcParam");var ai=target.Get("NpcThinkParam");
  var models=target.Get("ChrModelParam");
  var beh=target.Get("BehaviorParam");
  var atk=target.Get("AtkParam_Npc");
  var bullets=target.Get("Bullet");var effects=target.IDs("SpEffectParam");
  var resist=target.Get("ResistCorrectParam");var throws=target.Get("ThrowParam");
  // Idempotent cleanup of any prior roster rows before re-importing
  void Strip(Table t, Func<int, bool> pred){
    var rm=t.Rows.Keys.Where(pred).ToHashSet();
    if(rm.Count==0)return;
    foreach(var k in rm)t.Rows.Remove(k);
    t.Param.Rows.RemoveAll(r=>rm.Contains(r.ID));
    t.Touch();
  }
  var priorVariations=new HashSet<int>();
  if(File.Exists(src+"/roster-links.tsv"))foreach(var line in File.ReadLines(src+"/roster-links.tsv")){
    var parts=line.Split('|');
    if(parts.Length>=7&&int.TryParse(parts[6],out var destVar))priorVariations.Add(destVar);
  }
  Strip(npc,id=>id is >=987000000 and <989000000);
  Strip(ai,id=>id is >=987000000 and <989000000);
  Strip(atk,id=>id is >=816000000 and <817000000);
  Strip(bullets,id=>id is >=816000000 and <817000000);
  if(priorVariations.Count>0){
    var vanillaVars=npc.Rows.Values.Select(n=>N(n,"behaviorVariationId")).ToHashSet();
    priorVariations.ExceptWith(vanillaVars);
    Strip(beh,id=>priorVariations.Contains(id%100000000/1000));
  }
  var used=beh.Rows.Values.Select(b=>b.ID%100000000/1000).Concat(npc.Rows.Values.Select(n=>N(n,"behaviorVariationId"))).ToHashSet();
  var player=target.IDs("AtkParam_Pc");
  var tiers=TowerScalingAssets.Tiers(src);
  int nextAttack=816000000,nextBullet=816000000;
  int Fresh(Table t,ref int next){while(t.Rows.ContainsKey(next))next++;return next++;}
  var trace=new List<string>();
  var warnings=new HashSet<string>();
  int Missing(string pack,string type,int id){warnings.Add($"{pack}|{type}|{id}");return -1;}
  foreach(var group in actors.GroupBy(a=>a.Pack)){
   var pack=group.Key;
   var data=new Tables(donors[pack],defs,true);
   bool converted=File.Exists(donors[pack]+"/roster.tsv");
   int SourceNpc(Actor x)=>converted?x.Npc:x.Source;
   int SourceThink(Actor x)=>converted?x.Ai:x.Think;
   var n=data.Get("NpcParam",group.Select(SourceNpc).ToHashSet());
   var a=data.Get("NpcThinkParam",group.Select(SourceThink).ToHashSet());
   var model=data.Get("ChrModelParam");var resistance=data.Get("ResistCorrectParam");
   var actions=data.Get("BehaviorParam").Rows.Values.ToLookup(r=>r.ID%100000000/1000);
   var attacks=data.Get("AtkParam_Npc");var shots=data.Get("Bullet");
   var variants=new Dictionary<int,int>();var copied=new Dictionary<int,int>();var missiles=new Dictionary<int,int>();
   int Effect(int id){
    if(id<=0)return id;
    int dest=remap.GetValueOrDefault((pack,"SpEffectParam",id),id);
    if(!effects.Contains(dest))return Missing(pack,"effect",id);
    return dest;
   }
   void RewriteEffects(PARAM.Row row){
    for(int j=0;j<5;j++){var key="spEffectId"+j;Set(row,key,Effect(N(row,key)));}
   }
   int Attack(int id){
    if(id<=0)return id;
    if(copied.TryGetValue(id,out var dest))return dest;
    if(!attacks.Rows.ContainsKey(id)){
      return atk.Rows.ContainsKey(id)||player.Contains(id)?id:Missing(pack,"attack",id);
    }
    dest=atk.Rows.ContainsKey(id)?Fresh(atk,ref nextAttack):id;copied.Add(id,dest);
    var copy=atk.Add(attacks[id],dest);
    RewriteEffects(copy);
    if(pack=="convergence"&&id/1000 is 3310 or 4400){
     var fields=new[]{"atkPhys","atkMag","atkFire","atkThun","atkDark"};
     int total=fields.Sum(k=>N(copy,k));
     if(total>400)foreach(var k in fields)Set(copy,k,N(copy,k)*400/total);
    }
    return dest;
   }
   int Shot(int id){
    if(id<=0)return id;
    if(missiles.TryGetValue(id,out var dest))return dest;
    if(!shots.Rows.ContainsKey(id)){return bullets.Rows.ContainsKey(id)?id:Missing(pack,"bullet",id);}
    dest=bullets.Rows.ContainsKey(id)?Fresh(bullets,ref nextBullet):id;
    missiles.Add(id,dest);
    var row=bullets.Add(shots[id],dest);
    RewriteEffects(row);
    Set(row,"spEffectIDForShooter",Effect(N(row,"spEffectIDForShooter")));
    Set(row,"atkId_Bullet",Attack(N(row,"atkId_Bullet")));
    foreach(string key in new[]{"HitBulletID","intervalCreateBulletId"})Set(row,key,Shot(N(row,key)));
    return dest;
   }
   int Actions(int from){
    if(variants.TryGetValue(from,out var to))return to;
    if(!actions.Contains(from))throw new Exception($"Missing actions {pack} {from}");
    to=from;
    if(used.Contains(from)){
     to=Enumerable.Range(from/100*100+1,99).Reverse().First(i=>!used.Contains(i)&&!actions.Contains(i));
    }
    used.Add(to);variants.Add(from,to);
    foreach(var r in actions[from]){
      var copy=beh.Add(r,checked(r.ID+(to-from)*1000));
      Set(copy,"variationId",to);int id=N(r,"refId");
      // Scion animation 3024 has a projectile but its companion melee hit is absent in 3.0.4.1.
      if(pack=="convergence"&&from==44000&&id==4400245&&N(r,"refType")==0&&!attacks.Rows.ContainsKey(id))id=4400225;
      Set(copy,"refId",N(r,"refType") switch{0=>Attack(id),1=>Shot(id),2=>Effect(id),_=>throw new Exception("Bad behavior "+r.ID)});
    }
    return to;
   }
   int Claws(int model){
    int family=model*10;
    Check(!used.Contains(family)&&!actions.Contains(family),"Occupied claw actions "+family);
    used.Add(family);
    bool large=model==7111;
    var slots=large?new[]{0,1,10,11,21,100}:new[]{100,101,110,111,120,130};
    foreach(int slot in slots){
     bool left=large?slot is 1 or 11 or 21:slot is 101 or 110 or 130;
     int id=Fresh(atk,ref nextAttack);
     var damage=atk.Add(attacks[8750100],id,$"Claws {model} {slot}");
     Set(damage,"hit0_DmyPoly1",left?20:10);Set(damage,"hit0_DmyPoly2",left?21:11);
     Set(damage,"hit0_Radius",large?0.40f:0.29f);
     Set(damage,"atkPhys",large?(slot==100?182:121):(slot>=120?124:88));
     Set(damage,"atkStam",large?43:29);
     Set(damage,"atkAttribute",1);
     RewriteEffects(damage);
     var row=beh.Add(actions[87500].Single(b=>b.ID==287500100),200000000+family*1000+slot);
     Set(row,"variationId",family);Set(row,"behaviorJudgeId",slot);Set(row,"refId",id);
    }
    return family;
   }
   foreach(var x in group){
    try{
     if(model.Rows.TryGetValue(x.Src,out var m)&&!models.Rows.ContainsKey(x.Model))models.Add(m,x.Model);
     var row=npc.Add(n[SourceNpc(x)],x.Npc,x.Name);
     var thought=ai.Add(a[SourceThink(x)],x.Ai,x.Name);
     if(pack=="convergence"&&x.Tier is "boss" or "phase" or "add" or "core"){
      Set(thought,"eye_dist",Math.Max(100,N(thought,"eye_dist")));
      if(x.Entity==Core)Set(row,"teamType",6);
      if(x.Model==4072)Set(row,"superArmorDurability",40);
     }
     Check(N(thought,"battleGoalID")>1&&Convert.ToDouble(row["hitHeight"].Value)>0,"Invalid character "+x.Label);
     if(x.Model==4435)Set(thought,"battleGoalID",443500);
     if(x.Model is 9452 or 8890)Set(thought,"logicId",10000);
     if(x.Model is 8600 or 8610 or 9370 or 8561 or 7710 or 5861){
      for(int i=1;i<=8;i++){
       var key="partsDamageRate"+i;
       if(Convert.ToSingle(row[key].Value)<0.85f)Set(row,key,0.85f);
      }
      foreach(var style in new[]{"neutral","slash","blow","thrust","magic","fire","thunder","dark"}){
       string key=style+"DamageCutRate";
       if(Convert.ToSingle(row[key].Value)<0.70f)Set(row,key,0.70f);
      }
     }
     if(x.Model==5835){Set(thought,"battleGoalID",583500);Set(thought,"logicId",10000);}
     var original=converted?N(row,"behaviorVariationId"):x.Model switch{5252=>52500,8610=>86100,8530=>85300,9452=>94520,_=>N(row,"behaviorVariationId")};
     if(!converted&&x.Model is 7110 or 7111){
      original=x.Model*10;
      Set(row,"behaviorVariationId",Claws(x.Model));
      Set(thought,"logicId",10000);Set(thought,"battleGoalID",x.Model*100);
      var tall=x.Model==7111;
      foreach(var field in new[]{"hitHeight","chrHitHeight"})Set(row,field,tall?2.8f:1.5f);
      foreach(var field in new[]{"hitRadius","chrHitRadius"})Set(row,field,tall?0.68f:0.38f);
     }else if(x.Entity!=Core)Set(row,"behaviorVariationId",Actions(original));
     if(!converted&&x.Model==9300){
      var orb=actions[93010].Single(b=>N(b,"refType")==1&&N(b,"behaviorJudgeId")==700);
      var family=N(row,"behaviorVariationId");
      var shot=Shot(N(orb,"refId"));Check(shot>0,"Missing floating chaos");
      var entry=beh.Add(orb,200000000+family*1000+799);
      Set(entry,"variationId",family);Set(entry,"behaviorJudgeId",799);Set(entry,"refId",shot);
     }
     foreach(var c in row.Cells){
       string key=c.Def.InternalName;
       if(key.StartsWith("spEffectID")&&int.TryParse(key[10..],out _)){
        int effect=N(row,key);
        Set(row,key,pack=="convergence"&&x.Model is 4135 or 4400&&effect==4410?-1:Effect(effect));
       }
       if(key.StartsWith("resistCorrectId_")){
         int id=N(row,key);if(id>0&&!resist.Rows.ContainsKey(id))resist.Add(resistance[id],id);
       }
     }
     if(N(row,"teamType") is not (6 or 7 or 33 or 48 or 66))Set(row,"teamType",6);
     int tier=x.Tier switch{"weak"=>0,"core"=>2,"boss" or "phase" or "trial"=>2,_=>1};
     int runes=tier switch{0=>new[]{0,650,1100,1800}[x.Act],2=>new[]{0,9000,18000,30000}[x.Act],_=>new[]{0,1800,3200,5500}[x.Act]};
     Set(row,"hp",x.Hp);Set(row,"getSoul",x.Tier is "debug" or "add" or "trial" or "core"||x.Model is 8671 or 7910 or 4135 or 4390?0:runes*8/5);
     foreach(string field in new[]{"itemLotId_enemy","itemLotId_map","sleepCollectorItemLotId_enemy","sleepCollectorItemLotId_map"})Set(row,field,-1);
     Set(row,"isSoulGetByBoss",0);Set(row,"disableRespawn",0);
     TowerScalingAssets.Apply(row,tiers[x.Act][tier]);
     if(x.Model==8500&&x.Tier=="boss"){
      var reinforcement=Placements.Single(t=>t.Slot==720);
      var ally=npc.Add(row,reinforcement.Npc,"深渊监视者·援军");Set(ally,"hp",reinforcement.Hp);Set(ally,"getSoul",0);
     }
     trace.Add($"{x.Label}|{x.Npc}|{x.Ai}|{N(thought,"logicId")}|{N(thought,"battleGoalID")}|{original}|{N(row,"behaviorVariationId")}|{(x.Model is 7110 or 7111?6:actions[original].Count()+(!converted&&x.Model==9300?1:0))}");
    }catch(Exception ex){throw new Exception($"Import {pack} {x.Label} {x.Name}",ex);}
   }
   var ids=group.Select(x=>x.Src).ToHashSet();
   foreach(var r in data.Get("ThrowParam").Rows.Values.Where(r=>ids.Contains(N(r,"AtkChrId"))||ids.Contains(N(r,"DefChrId")))){
    if(throws.Rows.ContainsKey(r.ID))continue;
    var row=throws.Add(r,r.ID);
    if(pack=="erte")foreach(string key in new[]{"AtkChrId","DefChrId"})if(N(row,key)==4342)Set(row,key,4349);
   }
   Console.WriteLine($"{pack} {group.Count()} actors, {variants.Count} action groups, {copied.Count} attacks, {missiles.Count} bullets");
  }
  File.WriteAllLines(Dest("roster-warnings.tsv"),warnings);
  File.WriteAllLines(Dest("roster-links.tsv"),trace);
  File.WriteAllLines(Dest("roster.tsv"),actors.Select(x=>$"{x.Pack}|{x.Src}|{x.Model}|{x.Source}|{x.Think}|{x.Act}|{x.Tier}|{x.Hp}|{x.Name}|{x.En}|{x.Slot}"),new UTF8Encoding(false));
  target.Save(Dest("regulation.bin"));
  foreach(string lang in new[]{"zhocn","zhotw","engus"}){
   var rel="msg/"+lang+"/item_dlc02.msgbnd.dcx";var b=BND4.Read(src+"/"+rel);
   var names=b.Files.First(f=>f.Name.Contains("NpcName"));var fm=FMG.Read(names.Bytes);
   fm.Entries.RemoveAll(t=>t.ID is >=9670000 and <9680000);
   foreach(var x in actors){
    int id=9670000+x.Model;
    Check(!fm.Entries.Any(t=>t.ID==id),"Name collision "+id);
    fm.Entries.Add(new FMG.Entry(id,lang=="engus"?x.En:x.Name));
   }
   fm.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));names.Bytes=fm.Write();b.Write(Dest(rel));
   var verified=FMG.Read(BND4.Read(Dest(rel)).Files.Single(f=>f.ID==names.ID).Bytes);
   Check(actors.All(x=>verified.Entries.Any(t=>t.ID==9670000+x.Model&&t.Text==(lang=="engus"?x.En:x.Name))),lang);
  }
  Console.WriteLine("Params and bar names verified");
 }
}
