$ErrorActionPreference='Stop'
$loaderScript=[IO.Path]::GetFullPath("$PSScriptRoot/../distribution/Tower-Loader.ps1")
$loaderBytes=[IO.File]::ReadAllBytes($loaderScript)
if($loaderBytes[0] -ne 239 -or $loaderBytes[1] -ne 187 -or $loaderBytes[2] -ne 191){throw 'Loader requires UTF-8 BOM for Windows PowerShell 5.1'}
$parseCommand='$tokens=$null;$errors=$null;[System.Management.Automation.Language.Parser]::ParseFile('''+$loaderScript.Replace("'","''")+''',[ref]$tokens,[ref]$errors)>$null;if($errors.Count){$errors | ForEach-Object {$_.Message};exit 1}'
& powershell.exe -NoProfile -NonInteractive -Command $parseCommand
if($LASTEXITCODE -ne 0){throw 'Loader failed Windows PowerShell 5.1 parsing'}
. "$PSScriptRoot/../distribution/Tower-Loader.ps1"
. "$PSScriptRoot/../distribution/Tower-SessionGate.ps1"
$root=Join-Path ([IO.Path]::GetTempPath()) ('tower-loader-test-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path "$root/assets","$root/SeamlessCoop" -Force | Out-Null
foreach($name in 'tower.dll','extra.dll','SeamlessCoop/ersc.dll','SeamlessCoop/Tower.SeamlessGate.dll'){[IO.File]::WriteAllText((Join-Path $root $name),'test')}
function Assert($condition,[string]$message){if(!$condition){throw $message}}
try {
    $profile=@'
profileVersion = "v1"
start_online = false
savefile = "ER_TOWER_PREVIEW.sl2"
[[supports]]
game = "eldenring"
[[natives]]
path = 'tower.dll'
load_after = [{ id = "ersc.dll", optional = false }]
[[natives]]
path = 'SeamlessCoop/ersc.dll'
[[natives]]
path = 'extra.dll'
enabled = false
[[packages]]
path = 'assets'
'@
    $legacy=@"
[[natives]]
path = 'plugins\ER_FAST_LOAD.DLL'
[[natives]]
path = "plugins/addon/KnowYourAffinity.dll"
enabled = true
"@
    $mixed=$profile.Replace('[[packages]]',$legacy+[Environment]::NewLine+'[[packages]]')
    Assert ((Set-TowerBuiltinNatives $mixed $root) -ceq $profile) 'Unexpected legacy fallback or unrelated change'
    $previousVision=$env:ERDTREE_TOWER_SKIP_SOULS_VISION
    try {
        $vision=$profile.Replace('extra.dll','plugins/vision/SOULS_VISION.dll')
        $env:ERDTREE_TOWER_SKIP_SOULS_VISION=$null
        Assert ((Set-TowerBuiltinNatives $vision $root) -ceq $vision) 'Normal launch must preserve Souls Vision'
        $env:ERDTREE_TOWER_SKIP_SOULS_VISION='1'
        Assert (Test-TowerSkipPlugin $root 'plugins\vision\souls_vision.dll') 'Plugin list retained Souls Vision'
        Assert (!(Test-TowerSkipPlugin $root 'plugins\other_souls_vision.dll')) 'Unexpected plugin disabled'
        $retried=Set-TowerBuiltinNatives $vision $root
        Assert ($retried -notmatch 'souls_vision' -and $retried.Contains('tower.dll') -and $retried.Contains('ersc.dll') -and $retried.Contains('[[packages]]')) 'Recovery changed unrelated profile entries'
    } finally { $env:ERDTREE_TOWER_SKIP_SOULS_VISION=$previousVision }
    New-Item -ItemType Directory -Path "$root/loader/affinity" -Force | Out-Null
    [IO.File]::WriteAllText("$root/loader/affinity/KnowYourAffinity.dll",'test')
    $built=Set-TowerBuiltinNatives $mixed $root
    Assert ((Set-TowerBuiltinNatives $built $root) -ceq $built) 'Built-in profile must be idempotent'
    Assert ($built.StartsWith($profile)) 'Other plugins or packages changed'
    foreach($text in $built,(Add-TowerSessionGate $built)){
        $converted=ConvertTo-TowerYafsmlConfig $text $root
        Assert ([regex]::Matches($converted,'(?i)KnowYourAffinity\.dll').Count -eq 1) 'Expected exactly one affinity DLL'
        Assert ($converted.Contains('loader/affinity/KnowYourAffinity.dll') -and $converted -notmatch 'er_fast_load') 'Unexpected DLL in generated profile'
    }
    $previousHeap=$env:ERDTREE_TOWER_NATIVE_HEAP
    try {
        $env:ERDTREE_TOWER_NATIVE_HEAP=$null
        Assert (!(Test-TowerGameHeap $root)) 'Base package heap changed'
        foreach($pack in 'erte','convergence','erte-convergence','erte-shs','convergence-shs','erte-convergence-shs','shs'){
            [IO.File]::WriteAllText("$root/pack.id",$pack)
            Assert ((Test-TowerGameHeap $root) -eq ($pack -ne 'shs')) "Unexpected heap for $pack"
            $packIni=ConvertTo-TowerYafsmlConfig $profile $root
            $expected=if($pack -eq 'shs'){1}else{0}
            foreach($key in 'patch_mem','patch_mem_dedicated_heap'){
                Assert ($packIni.Contains("$key=$expected")) "Unexpected YAFSML setting for $pack $key"
            }
            Assert (Test-TowerSkipPlugin $root 'plugins/er_fast_load.dll') "Legacy fast load enabled for $pack"
            Assert (Test-TowerSkipPlugin $root 'plugins/KnowYourAffinity.dll') "Duplicate affinity enabled for $pack"
        }
        $env:ERDTREE_TOWER_NATIVE_HEAP='0'
        [IO.File]::WriteAllText("$root/pack.id",'erte')
        Assert (!(Test-TowerGameHeap $root)) 'Loader heap override ignored'
        Assert ((ConvertTo-TowerYafsmlConfig $profile $root).Contains('patch_mem=1')) 'YAFSML loader heap override ignored'
        $env:ERDTREE_TOWER_NATIVE_HEAP=$null
        [IO.File]::WriteAllText("$root/SeamlessCoop/pack.id",'erte-convergence')
        Remove-Item -LiteralPath "$root/pack.id"
        Assert ((ConvertTo-TowerYafsmlConfig $profile $root "$root/SeamlessCoop").Contains('patch_mem=0')) 'YAFSML ignored separate package root'
        $env:ERDTREE_TOWER_NATIVE_HEAP='1'
        Assert (Test-TowerGameHeap $root) 'Native heap override ignored'
        $nativeIni=ConvertTo-TowerYafsmlConfig $profile $root
        $env:ERDTREE_TOWER_NATIVE_HEAP=$null
        $ini=ConvertTo-TowerYafsmlConfig $profile $root
        foreach($key in 'patch_mem','patch_mem_dedicated_heap'){
            Assert ($nativeIni.Contains("$key=0") -and $ini.Contains("$key=1")) "Unexpected heap setting for $key"
        }
    } finally { $env:ERDTREE_TOWER_NATIVE_HEAP=$previousHeap }
    Assert ($ini.Contains('replace_save_filename=ER_TOWER_PREVIEW.sl2')) 'Solo save was changed'
    Assert ($ini.IndexOf('ersc.dll') -lt $ini.IndexOf('tower.dll')) 'Seamless must load first'
    $gated=ConvertTo-TowerYafsmlConfig (Add-TowerSessionGate $profile) $root
    Assert ($gated -match '(?m)^native0=.*Tower\.SeamlessGate\.dll\r?$') 'Gate must initialize synchronously first'
    Assert ($gated -match '(?m)^native1=.*ersc\.dll\|after,native0\r?$') 'ERSC must follow gate initialization'
    Assert ($gated -match '(?m)^native2=.*tower\.dll\|after,native1\r?$') 'Tower must follow ERSC'
    Assert (!$ini.Contains('extra.dll')) 'Disabled plugin was loaded'
    Assert ($ini.Contains('tower='+[IO.Path]::GetFullPath("$root/assets").Replace('\','/'))) 'Assets must use an absolute root'
    New-Item -ItemType Directory -Path "$root/scene-assets/locales/en-US/menu" -Force | Out-Null
    [IO.File]::WriteAllText("$root/tower-options.ini",'language=en-US')
    $localized=Add-TowerLanguagePackage $profile $root $root
    Assert ($localized.Contains("id = 'tower-language'")) 'English package missing'
    $localizedIni=ConvertTo-TowerYafsmlConfig $localized $root
    Assert ($localizedIni.IndexOf('overlay1=') -gt $localizedIni.IndexOf('tower=')) 'Language override must load after base assets'
    Assert ((Add-TowerLanguagePackage $localized $root $root) -eq $localized) 'Language package must be idempotent'
    [IO.File]::WriteAllText("$root/tower-options.ini",'language=zh-CN')
    Assert (!(Add-TowerLanguagePackage $localized $root $root).Contains("id = 'tower-language'")) 'Chinese selection retained English override'
    $game=Join-Path $root 'steamapps/common/ELDEN RING/Game'
    New-Item -ItemType Directory -Path $game -Force | Out-Null
    [IO.File]::WriteAllText("$root/tower-options.ini",'language=auto')
    [IO.File]::WriteAllText("$root/steamapps/appmanifest_1245620.acf",'"UserConfig" { "language" "english" }')
    Assert ((Add-TowerLanguagePackage $profile $root $game).Contains("id = 'tower-language'")) 'Auto did not read Steam English language'
    [IO.File]::WriteAllText("$root/steamapps/appmanifest_1245620.acf",'"UserConfig" { "language" "schinese" }')
    Assert (!(Add-TowerLanguagePackage $profile $root $game).Contains("id = 'tower-language'")) 'Auto selected English for Chinese game'
    $coop=ConvertTo-TowerYafsmlConfig ($profile -replace 'savefile = "ER_TOWER_PREVIEW.sl2"','') $root
    Assert ($coop.Contains("replace_save_filename=`n")) 'Seamless must keep its own save extension'
    Assert ($coop.Contains("replace_seamless_coop_save_filename=`n")) 'Seamless save name was overridden'
    $plugin=ConvertTo-TowerYafsmlConfig ($profile -replace 'enabled = false','enabled = true') $root
    Assert ($plugin.Contains('extra.dll')) 'Enabled plugin missing'
    foreach($bad in @(
        ($profile -replace 'ersc.dll", optional = false','missing.dll", optional = false'),
        ($profile -replace "path = 'assets'","path = 'missing-assets'"),
        ($profile -replace 'start_online = false','start_online = true'),
        ($profile -replace "path = 'tower.dll'","path = 'tower.dll'`ninitializer = { function = 'Init' }"),
        ($profile -replace "path = 'SeamlessCoop/ersc.dll'","path = 'SeamlessCoop/ersc.dll'`nload_after = [{ id = 'tower.dll', optional = false }]"))) {
        $rejected=$false;try{ConvertTo-TowerYafsmlConfig $bad $root | Out-Null}catch{$rejected=$true}
        Assert $rejected 'Invalid or unsupported profile was silently accepted'
    }
    $optional=ConvertTo-TowerYafsmlConfig ($profile -replace 'ersc.dll", optional = false','missing.dll", optional = true') $root
    Assert ($optional.Contains('tower.dll')) 'Missing optional dependency blocked launch'
    Copy-Item -LiteralPath "$PSScriptRoot/../distribution/Start-Tower.ps1" -Destination "$root/Start-Tower.ps1"
    [IO.File]::WriteAllText("$root/eldenring.exe",'fixture')
    $entry='param($GameDir,$Loader,$Network,[switch]$CheckOnly,$PartyConfig,$Expansion,$ExpansionVersion); if(!$CheckOnly){throw "Must not launch"}; Write-Output "$Loader$Expansion"'
    [IO.File]::WriteAllText("$root/Launch-Preview.ps1",$entry)
    [IO.File]::WriteAllText("$root/Launch-Seamless-Tower.ps1",$entry)
    foreach($mode in 'Solo','Seamless'){foreach($loader in 'ME3','YAFSML'){
        $result=& "$root/Start-Tower.ps1" -GameDir $root -Mode $mode -Network Steam -Loader $loader -LegacyProfile -CheckOnly
        Assert ($result -eq $loader) "Loader selection lost for $mode"
    }}
    foreach($choice in 'convergence','shs'){
        $pack=if($choice -eq 'shs'){'erte-convergence-shs'}else{'erte-convergence'}
        New-Item -ItemType Directory -Path "$root/expansions/$pack" -Force | Out-Null
        [IO.File]::WriteAllText("$root/expansions/$pack/pack.id",$pack)
        $result=& "$root/Start-Tower.ps1" -GameDir $root -Network Steam -Loader YAFSML -Expansion $choice -CheckOnly
        Assert ($result -eq "ME3$pack") "Main profile selection lost for $choice"
    }
    Assert (!(Test-Path -LiteralPath "$root/GamePath.txt")) 'CheckOnly unexpectedly changed settings'
    Write-Output 'YAFSML profile tests passed: save names, order, plugins, absolute paths, invalid settings and cycle rejection.'
} finally {
    $resolved=[IO.Path]::GetFullPath($root)
    $temp=[IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')+'\'
    if(!$resolved.StartsWith($temp,[StringComparison]::OrdinalIgnoreCase) -or !(Split-Path -Leaf $resolved).StartsWith('tower-loader-test-')){throw 'Unsafe cleanup path'}
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
