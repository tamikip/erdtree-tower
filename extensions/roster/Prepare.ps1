param([string]$Main,[string]$Work)
$ErrorActionPreference='Stop'
$dir=Join-Path $Work 'converter'
[void][IO.Directory]::CreateDirectory($dir)
Copy-Item "$PSScriptRoot/*.cs","$PSScriptRoot/Roster.csproj","$PSScriptRoot/actors.tsv" $dir -Force
function Get-RosterSection($path,$first,$last){
 $s=[IO.File]::ReadAllText($path)
 $start=$s.IndexOf($first)
 $end=$s.IndexOf($last,$start)
 if($start -lt 0 -or $end -le $start){throw "Unexpected source in $path"}
 $s.Substring($start,$end-$start)
}
$base="$Main/scene-builder"
$code="using SoulsFormats;`nusing SoulsFormats.Cryptography;`n"
$code+=Get-RosterSection "$PSScriptRoot/../pools/Program.cs" 'sealed class Tables(' 'sealed partial class Pools'
$code=$code.Replace('Tables(string dir,string defs)','Tables(string dir,string defs,bool donor=false)').Replace('if(keys!=null)p.Rows.RemoveAll','if(donor){var seen=new HashSet<int>();p.Rows.RemoveAll(r=>!seen.Add(r.ID));}if(keys!=null)p.Rows.RemoveAll')
$code+=Get-RosterSection "$base/PersonalEvents.cs" 'static class PersonalEvents {' '    public static void Verify('
$code+="}`n"
$events=Get-RosterSection "$base/PartyEnemyEvents.cs" 'static class PartyEnemyEvents {' '    public static void Verify('
$code+=$events.Replace('ExtendedSlots=600','ExtendedSlots=779').Replace('45027000+(entity-ExtendedFirst-500)','entity-ExtendedFirst<600?45027000+(entity-ExtendedFirst-500):entity-ExtendedFirst<700?45029200+(entity-ExtendedFirst-600):entity-ExtendedFirst<750?45027600+(entity-ExtendedFirst-700):entity-ExtendedFirst<758?45027900+(entity-ExtendedFirst-750):45029850+(entity-ExtendedFirst-758)').Replace('45027100+(entity-ExtendedFirst-500)','entity-ExtendedFirst<600?45027100+(entity-ExtendedFirst-500):entity-ExtendedFirst<700?45029300+(entity-ExtendedFirst-600):entity-ExtendedFirst<750?45027650+(entity-ExtendedFirst-700):entity-ExtendedFirst<758?45027908+(entity-ExtendedFirst-750):45029871+(entity-ExtendedFirst-758)').Replace('45027200+(e-500)*4','e<600?45027200+(e-500)*4:e<700?45029400+(e-600)*4:e<750?45027700+(e-700)*4:e<758?45027916+(e-750)*4:45029892+(e-758)*4')
$code+="}`n"
$code+=Get-RosterSection "$base/TowerScalingAssets.cs" 'static class TowerScalingAssets {' '    static PARAM.Row TowerTier'
$code+=Get-RosterSection "$base/TowerScalingAssets.cs" '    public static Dictionary<int,int[]> Tiers' '    public static List<Target> Targets'
$code+=Get-RosterSection "$base/TowerScalingAssets.cs" '    static string[] Slots' '    static PARAM.Row Growth'
$code+="}`n"
[IO.File]::WriteAllText("$dir/Shared.cs",$code)
Copy-Item "$base/PartyModels.cs" $dir -Force
dotnet build "$dir/Roster.csproj" -c Release --nologo
if($LASTEXITCODE){throw 'Roster compile failed'}
