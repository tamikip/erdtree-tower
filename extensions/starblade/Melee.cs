using SoulsFormats;

static class Melee {
 internal record Spec(int Item,int Id,int Base,(float,float,float,float) Grip,string Zh,string Tw,string En,string Desc,string Trad,string Help);
 internal static readonly Spec[] Items=[
  new(1569,1990000,1030000,(2.8f,13.4f,.027f,.7854f),"吸血鬼刀","吸血鬼刀","Vampire Knives",
   "挥出三把飞刀，重攻击增至五把。飞刀命中回复少量生命。","揮出三把飛刀，重攻擊增至五把。飛刀命中回復少量生命。","Throws three knives, or five on heavy attacks. Knife hits restore a little HP."),
  new(1327,19990000,19000000,(6.8f,25f,.054f,.7854f),"死神镰刀","死神鐮刀","Death Sickle",
   "发出缓行的贯穿刀轮，重攻击的刀轮更大、停留更久。","發出緩行的貫穿刀輪，重攻擊的刀輪更大、停留更久。","Launches a slow piercing disc. Heavy attacks enlarge the disc and extend its lifetime."),
  new(3543,16990000,16010000,(7.5f,16.5f,.067f,.7854f),"破晓之光","破曉之光","Daybreak",
   "投射日矛。6秒内对同一敌人积累三层后引爆，重攻击积累两层。","投射日矛。6秒內對同一敵人累積三層後引爆，重攻擊累積兩層。","Solar spears explode at three stacks on the same enemy. Heavy hits build two stacks. Stacks expire after 6s."),
  new(1826,3990000,3000000,(3.7f,23.6f,.043f,.7854f),"无头骑士剑","無頭騎士劍","The Horseman's Blade",
   "近战命中召来追踪目标的火焰怨魂。重攻击命中召来三个。","近戰命中召來追蹤目標的火焰怨魂。重攻擊命中召來三個。","Melee hits call a homing fiery spirit. Heavy hits call three."),
  new(3063,3980000,3020000,(4.3f,25f,.043f,.735f),"喵刀","喵刀","Meowmere",
   "发射弹跳光弹，重攻击增加一次弹跳。","發射彈跳光彈，重攻擊增加一次彈跳。","Fires a bouncing orb. Heavy attacks add one bounce."),
  new(3018,2990000,2000000,(4.2f,29.2f,.033f,.605f),"种子弯刀","種子彎刀","Seedler",
   "射出种荚，破裂时向四周散射六枚碎片，重攻击增加到十枚。","射出種莢，破裂時向四周散射六枚碎片，重攻擊增加到十枚。","Fires a pod that bursts into six fragments, or ten on heavy attacks."),
  new(3473,20990000,20000000,(2.5f,12.5f,.039f,1.05f),"日耀喷发剑","日耀噴發劍","Solar Eruption",
   "鞭击沿前方引发三段火焰爆炸。重攻击延伸至五段。","鞭擊沿前方引發三段火焰爆炸。重攻擊延伸至五段。","Whip strikes erupt in three bursts of flame. Heavy attacks extend the line to five."),
  new(4956,2970000,2040000,(4.4f,23.6f,.036f,.7854f),"天顶剑","天頂劍","Zenith",
   "召唤三道剑光环绕目标交错斩击，重攻击召唤六道。","召喚三道劍光環繞目標交錯斬擊，重攻擊召喚六道。","Summons three crossing blades around a target. Heavy attacks summon six."),
  new(5005,2960000,2040000,(3.4f,22.6f,.039f,.785398f),"泰拉棱镜","泰拉稜鏡","Terraprisma",
   "每次挥剑召唤一把棱镜，最多九把。飞剑连续穿刺附近敌人，无目标时才回到身后。换武器保留，死亡或传送后消散。","每次揮劍召喚一把稜鏡，最多九把。飛劍連續穿刺附近敵人，無目標時才回到身後。換武器保留，死亡或傳送後消散。","Each swing summons a prism blade, up to nine. Blades keep striking nearby foes and return only when none remain. They persist when switching weapons and vanish on death or warp.")
 ];
 const int Start=9748200;
 static int N(PARAM.Row row,string key)=>Convert.ToInt32(row[key].Value);
 static void Set(PARAM.Row row,string key,object v)=>row[key].Value=Convert.ChangeType(v,row[key].Value.GetType());
 static PARAM.Row Copy(PARAM p,int src,int id){
  if(p.Rows.Any(r=>r.ID==id))throw new InvalidDataException($"Occupied ID {id}");
  var r=new PARAM.Row(p.Rows.Single(r=>r.ID==src)){ID=id,Name="Starblade trial melee "+id};
  p.Rows.Add(r);return r;
 }
 public static void Patch(PARAM weapons,PARAM sp,PARAM beh,PARAM bullets,PARAM atk){
  for(int i=0;i<Items.Length;i++){
   var item=Items[i];
   if(weapons.Rows.Any(r=>r.ID/10000==item.Id/10000||N(r,"equipModelId")==9960+i||N(r,"iconId")==49400+i))throw new Exception(item.En);
   var w=Copy(weapons,item.Base,item.Id);
   Set(w,"equipModelId",9960+i);Set(w,"iconId",49400+i);Set(w,"sellValue",0);
   Set(w,"sortId",N(w,"sortId")+7+i);Set(w,"disableGemAttr",1);
   Set(w,"attackBasePhysics",new[]{75,110,105,126,132,100,95,122,80}[i]);
   foreach(var c in w.Cells.Where(c=>c.Def.InternalName.StartsWith("originEquipWep")&&Convert.ToInt32(c.Value)==item.Base))Set(w,c.Def.InternalName,item.Id);
   // All models have one edge and two trail anchors.
   Set(w,"traceDmyIdHead0",300);Set(w,"traceDmyIdTail0",301);
   Console.WriteLine($"{item.En} {item.Id} model={9960+i} icon={49400+i}");
  }
  PARAM.Row Shot(int slot,int visual,string element,int power,float speed,float life,float radius,int homing=0,int count=1,int step=0,int child=-1){
   int id=Start+slot;
   if(slot<=16||slot==22){
    var trigger=Copy(sp,9670044,id);Set(trigger,"behaviorId",id);
    var action=Copy(beh,9670044,id);Set(action,"refId",id);
   }
   var shot=Copy(bullets,10400000,id);
   var effect=bullets.Rows.Single(r=>r.ID==visual);
   foreach(var field in new[]{"sfxId_Bullet","sfxId_Hit"})Set(shot,field,N(effect,field));
   var damage=Copy(atk,40000,id);
   Set(damage,"atkMag",0);Set(damage,element,power);
   Set(damage,"atkSuperArmor",power>=160?5f:1f);
   Set(damage,"dmgLevel",power>=160?1:0);
   Set(shot,"atkId_Bullet",id);
   foreach(var name in new[]{"initVellocity","minVellocity","maxVellocity"})Set(shot,name,speed);
   foreach(var name in new[]{"accelInRange","accelOutRange","accelTime"})Set(shot,name,0);
   Set(shot,"life",life);Set(shot,"hitRadius",radius);Set(shot,"dist",999);
   Set(shot,"numShoot",count);Set(shot,"shootAngleInterval",step);Set(shot,"shootAngle",-step*(count-1)/2);
   Set(shot,"homingAngle",homing);Set(shot,"isEnableAutoHoming",homing>0?1:0);
   if(child>=0)Set(shot,"HitBulletID",Start+child);
   return shot;
  }
  for(int heavy=0;heavy<=1;heavy++){
   bool h=heavy==1;
   Shot(heavy,10680000,"atkPhys",h?95:82,35,.49f,.21f,2,h?5:3,9);
   var wheel=Shot(2+heavy,10670000,"atkMag",h?130:105,h?4:6,h?2.1f:1.45f,h?1.25f:.9f);
   Set(wheel,"isPenetrateChr",1);Set(wheel,"dmgHitRecordLifeTime",.42f);Set(wheel,"isEndlessHit",1);
   Shot(4+heavy,10439003,"atkFire",h?185:123,36,.8f,.31f,5);
   Shot(6+heavy,10483001,"atkFire",h?110:143,17,1.4f,.34f,45,1,0,21);
   Shot(10+heavy,10400000,"atkPhys",h?151:117,21,.65f,.38f,4,1,0,h?20:19);
   var flare=Shot(12+heavy,10600001,"atkFire",h?150:113,0,.19f,h?1.28f:1.07f);
   Set(flare,"isPenetrateChr",1);Set(flare,"dmgHitRecordLifeTime",1f);
   var blade=Shot(14+heavy,10439003,"atkMag",h?105:91,26,.37f,.43f,12);
   Set(blade,"isPenetrateChr",1);Set(blade,"dmgHitRecordLifeTime",.6f);
  }
  foreach(var slot in new[]{8,9,17,18}){
   var orb=Shot(slot,10440000,"atkMag",slot==9?190:135,17,1.2f,.4f,0,1,0,slot switch{8=>18,9=>17,17=>18,_=>-1});
   Set(orb,"shootAngleXZ",slot>=17?30:9);Set(orb,"gravityInRange",32);Set(orb,"gravityOutRange",32);
  }
  var nova=Shot(16,10600001,"atkFire",325,0,.28f,2.65f);
  Set(nova,"isPenetrateChr",1);Set(nova,"dmgHitRecordLifeTime",1);
  Shot(19,10680000,"atkPhys",93,18,.29f,.24f,0,6,60);
  Shot(20,10680000,"atkPhys",111,19,.34f,.24f,0,10,36);
  var blast=Shot(21,10600001,"atkFire",76,0,.2f,1.3f);
  Set(blast,"isPenetrateChr",1);Set(blast,"dmgHitRecordLifeTime",1);
  var prism=Shot(22,10439003,"atkMag",122,40,.46f,.42f,18);
  Set(prism,"isPenetrateChr",1);Set(prism,"dmgHitRecordLifeTime",1f);
 }
}
