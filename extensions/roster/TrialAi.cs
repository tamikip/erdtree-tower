using SoulsFormats;
using System.Text;
partial class Roster {
 static void TrialAi(string template,string path,int goal){
  var bundle=BND4.Read(template);
  var key=goal switch{854000=>"GOAL_BossDaughter_854000_Battle",711000=>"GOAL_TowerClawsSmall_Battle",711100=>"GOAL_TowerClawsLarge_Battle",_=>"GOAL_TowerMatriarchSnake_Battle"};
  var name="TowerTrial"+goal;
  var attack=goal==854000?"""
    local roll = ai:GetRandam_Int(1, 100)
    local hp = ai:GetHpRate(TARGET_SELF)
    if distance > 4.5 then
        goal:AddSubGoal(GOAL_COMMON_ApproachTarget, 3, TARGET_ENE_0, 2.8, TARGET_SELF, false, -1)
    elseif hp <= 0.55 and roll <= 28 and ai:IsFinishTimer(3) then
        ai:SetTimer(3, 7)
        goal:AddSubGoal(GOAL_COMMON_AttackTunableSpin, 6, 3014, TARGET_ENE_0, 999, 0.4, 90)
    elseif distance < 2.5 and roll <= 55 then
        goal:AddSubGoal(GOAL_COMMON_ComboAttackTunableSpin, 5, 3001, TARGET_ENE_0, 4, 0.3, 100, 0, 0)
        goal:AddSubGoal(GOAL_COMMON_ComboFinal, 5, 3002, TARGET_ENE_0, 999, 0, 0)
    else
        local move = 3003
        if roll > 75 then move = 3006 elseif distance > 3 then move = 3008 end
        goal:AddSubGoal(GOAL_COMMON_AttackTunableSpin, 5, move, TARGET_ENE_0, 999, 0.4, 90)
    end
""":"""
    if distance > 2.2 then
        goal:AddSubGoal(GOAL_COMMON_ApproachTarget, 3, TARGET_ENE_0, 1.4, TARGET_SELF, false, -1)
    else
        goal:AddSubGoal(GOAL_COMMON_AttackTunableSpin, 5, 3000, TARGET_ENE_0, 999, 0.4, 90)
    end
""";
  if(goal is 711000 or 711100){
   var reach=goal==711000?"2.1":"3.0";
   var moves=goal==711000?"3000,3001,3002,3003":"3023,3024,3026,3027,3030";
   attack=$$"""
    if distance > {{reach}} then
        goal:AddSubGoal(GOAL_COMMON_ApproachTarget, 3, TARGET_ENE_0, {{reach}} - 0.45, TARGET_SELF, false, -1)
    else
        local moves = { {{moves}} }
        local pick = ai:GetRandam_Int(1, {{(goal==711000?4:5)}})
        goal:AddSubGoal(GOAL_COMMON_AttackTunableSpin, 6, moves[pick], TARGET_ENE_0, 999, 0.5, 120)
        goal:AddSubGoal(GOAL_COMMON_Wait, 0.55, TARGET_NONE, 0, 0, 0)
    end
""";
  }
  var code=$"""
RegisterTableGoal({key}, "{name}")
REGISTER_GOAL_NO_SUB_GOAL({key}, true)
Goal.Initialize = function (self, ai, goal)
end
function {name}_Choose(ai, goal)
    Init_Pseudo_Global(ai, goal)
    local distance = ai:GetDist(TARGET_ENE_0)
{attack}
end
Goal.Activate = function (self, ai, goal)
    {name}_Choose(ai, goal)
end
Goal.Update = function (self, ai, goal)
    return Update_Default_NoSubGoal(self, ai, goal)
end
Goal.Terminate = function (self, ai, goal)
end
Goal.Interrupt = function (self, ai, goal)
    return false
end
""";
  var script=bundle.Files.Single(f=>f.ID==1000);
  var globals=bundle.Files.Single(f=>f.ID==1000000);
  var list=LUAGNL.Read(globals.Bytes);
  list.Globals.Clear();list.Globals.Add(name+"_Choose");
  globals.Bytes=list.Write();Check(LUAGNL.Read(globals.Bytes).Globals.Single()==name+"_Choose","AI global");
  script.Bytes=Encoding.ASCII.GetBytes(code+"\n");
  foreach(var f in bundle.Files)f.Name=f.Name.Replace("853000_battle",goal+"_battle").Replace("210500_battle",goal+"_battle");
  Check(bundle.Files.Count==2&&script.Name.EndsWith(goal+"_battle.lua"),"Trial AI template");
  bundle.Write(path);
  Check(BND4.Read(path).Files.Single(f=>f.ID==1000).Bytes.SequenceEqual(script.Bytes),"Trial script readback");
 }
}
