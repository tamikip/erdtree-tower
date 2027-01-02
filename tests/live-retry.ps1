param([Parameter(Mandatory)][string]$Package,[switch]$Launch,[ValidateSet('perf-vanilla','perf-tower','perf-stock-atlas','camp-suite','plague','orbs','camp','camp4','mage4','battlecamp','roll','detail','retry','affinity','nightlord','dreglord','4901','7500','7511','7561','7600','7620','7520','3709','9380','9381','9382','9383','9385','9386','9387','9431','4911','2500','9190','8580','8500','7910','8671','9400','8540')][string]$Scenario='retry',
    [ValidateSet('ME3','YAFSML')][string]$Loader='ME3',[string]$FastLoadZip,[string]$AffinityZip,[switch]$InstalledPlugins,[ValidateSet('Both','Affinity','FastLoad')][string]$PluginSet='Both',[switch]$UseLoaderHeap,[switch]$UseGameHeap)
$ErrorActionPreference='Stop'
if($UseLoaderHeap -and $UseGameHeap){throw 'Choose only one heap override'}
$pkg=(Resolve-Path -LiteralPath $Package).Path
$repo=Split-Path $PSScriptRoot -Parent
if($Scenario -eq 'camp-suite'){
    if(!$Launch){throw 'camp-suite requires -Launch'}
    $options=@{} + $PSBoundParameters
    $failed=@()
    foreach($case in 'camp','camp4','mage4'){
        $options['Scenario']=$case
        & $PSCommandPath @options
        if($LASTEXITCODE){
            $failed+=$case
            if(Get-Process eldenring -ErrorAction SilentlyContinue){break}
        }
    }
    if($failed.Count){throw "Failed live scenarios: $($failed -join ', ')"}
    exit 0
}
$profileText=[IO.File]::ReadAllText("$pkg\preview.me3")
$shura=[IO.File]::ReadAllText("$pkg\pack.id").Trim() -eq 'erte-convergence-shs'
$profileCheck=$profileText.Trim()
if($shura){
    $tail='\s+\[\[natives\]\]\s+path = ''dll/SHSHurtbox\.dll''\s+\[\[natives\]\]\s+path = ''dll/SHSTime\.dll''$'
    if($profileCheck -notmatch $tail -or $profileCheck -notmatch 'savefile = "ER_TOWER_ECS\.sl2"'){throw 'Expected offline Shura profile'}
    $profileCheck=$profileCheck -replace $tail,''
}
if($profileCheck -notmatch '(?s)^profileVersion = "v1"\s+savefile = "ER_TOWER_(?:ERTE|CONVERGENCE|ERC|ECS)\.sl2"\s+start_online = false\s+\[\[supports\]\]\s+game = "eldenring"\s+\[\[natives\]\]\s+path = ''(erdtree_tower_preview_v\d+\.dll)''\s+\[\[packages\]\]\s+path = ''scene-assets''$'){throw 'Expected supported offline expansion profile'}
$dll=$Matches[1]
if($Scenario -like 'perf-*'){
    if($Loader -ne 'ME3' -or $InstalledPlugins -or $PluginSet -ne 'Both' -or $FastLoadZip -or $AffinityZip){throw 'Perf comparison requires ME3 without plugins'}
    if($Scenario -eq 'perf-vanilla'){$profileText=$profileText.Substring(0,$profileText.IndexOf('[[packages]]'))}
}
if($Launch -and (Get-Process eldenring -ErrorAction SilentlyContinue)){throw 'Game already running'}
[IO.Directory]::CreateDirectory("$repo\tmp") | Out-Null
Push-Location "$repo\native"
try {
    $ErrorActionPreference="Continue"
    cargo build --offline --profile fast --features live-test --target-dir "$repo\tmp\live-target" *> "$repo\tmp\live-separate.log"
    $ErrorActionPreference="Stop"
    if($LASTEXITCODE){throw "Build failed, see tmp/live-separate.log"}
} finally {Pop-Location}
$root=(New-Item -ItemType Directory -Path "$repo\tmp\tower-live-$([guid]::NewGuid().ToString('N'))").FullName
foreach($name in 'scene-assets','loader'){
    if($Scenario -eq 'perf-stock-atlas' -and $name -eq 'scene-assets'){
        # Keep the game's stock texture banks. Never edit a package junction.
        $assets=(New-Item -ItemType Directory -Path "$root\scene-assets").FullName
        foreach($entry in Get-ChildItem -LiteralPath "$pkg\scene-assets" -Force){
            if($entry.Name -eq 'menu'){
                $menu=(New-Item -ItemType Directory -Path "$assets\menu").FullName
                Get-ChildItem -LiteralPath $entry.FullName -File | Copy-Item -Destination $menu
            }elseif($entry.PSIsContainer){
                New-Item -ItemType Junction -Path "$assets\$($entry.Name)" -Target $entry.FullName | Out-Null
            }else{
                Copy-Item -LiteralPath $entry.FullName -Destination $assets
            }
        }
        continue
    }
    if($name -eq 'loader'){
        [IO.Directory]::CreateDirectory("$root\loader") | Out-Null
        foreach($child in Get-ChildItem -LiteralPath "$pkg\loader" -Directory){
            if($child.Name -ne 'affinity'){New-Item -ItemType Junction -Path "$root\loader\$($child.Name)" -Target $child.FullName | Out-Null}
        }
        if($Scenario -notlike 'perf-*'){Copy-Item -LiteralPath "$repo\loader\affinity" -Destination "$root\loader\affinity" -Recurse}
        continue
    }
    New-Item -ItemType Junction -Path "$root\$name" -Target "$pkg\$name" | Out-Null
}
Copy-Item -LiteralPath "$repo\Launch-Preview.ps1" -Destination $root
$files=@('Tower.IconCodec.dll','pack.id')
foreach($name in $files){
    Copy-Item -LiteralPath "$pkg\$name" -Destination $root
}
Copy-Item -LiteralPath "$repo\distribution\Tower-Loader.ps1" -Destination $root
Copy-Item -LiteralPath "$repo\tmp\live-target\fast\erdtree_tower_preview.dll" -Destination "$root\$dll"
if($shura){
    [IO.Directory]::CreateDirectory("$root\dll") | Out-Null
    foreach($name in 'SHSHurtbox.dll','SHSHurtbox.ini','SHSTime.dll','SHSTime.ini'){
        Copy-Item -LiteralPath "$pkg\dll\$name" -Destination "$root\dll"
    }
}
# Legacy DLLs are migration fixtures only. The generated profile must replace them.
function Add-TestPlugin($archive,$folder,$files) {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip=[IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $archive).Path)
    try {
        $dest=[IO.Directory]::CreateDirectory("$root\$(Split-Path $folder -Leaf)").FullName
        foreach($file in $files){
            $entry=$zip.GetEntry("$folder/$file")
            if(!$entry){throw "Missing plugin file $file"}
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,"$dest\$file")
        }
    } finally {$zip.Dispose()}
}
if($InstalledPlugins -or $PluginSet -ne 'Both'){
    if($FastLoadZip -or $AffinityZip){throw 'Select either installed plugins or ZIPs'}
    $source=Join-Path (Split-Path (Split-Path $pkg -Parent) -Parent) 'plugins'
    $manifest=[IO.File]::ReadAllText("$source\natives.toml")
    $selected=foreach($entry in [regex]::Matches($manifest,'(?ms)^\s*\[\[natives\]\].*?(?=^\s*\[\[|\z)')){
        if($entry.Value -match '(?m)^\s*path\s*=\s*[''"]plugins/(faster_startup_and_loading/er_fast_load|KnowYourAffinity/KnowYourAffinity)\.dll[''"]\s*$'){
            $folder=$Matches[1].Split('/')[0]
            if(($PluginSet -eq 'Affinity' -and $folder -ne 'KnowYourAffinity') -or ($PluginSet -eq 'FastLoad' -and $folder -ne 'faster_startup_and_loading')){continue}
            [IO.Directory]::CreateDirectory("$root\plugins\$folder") | Out-Null
            Copy-Item -LiteralPath "$source\$($Matches[1]).dll" -Destination "$root\plugins\$folder"
            if($folder -eq 'faster_startup_and_loading'){Copy-Item -LiteralPath "$source\$folder\er_fast_load.ini" -Destination "$root\plugins\$folder"}
            $entry.Value
        }
    }
    $expected=if($PluginSet -eq 'Both'){2}else{1}
    if(@($selected).Count -ne $expected){throw 'Missing requested installed plugins'}
    [IO.File]::WriteAllText("$root\plugins\natives.toml",($selected -join [Environment]::NewLine))
}
if($FastLoadZip){
    Add-TestPlugin $FastLoadZip 'faster_startup_and_loading' @('er_fast_load.dll','er_fast_load.ini','LICENSE','README.md')
    $profileText=$profileText.Replace('[[natives]]',"[[natives]]`r`npath = 'faster_startup_and_loading/er_fast_load.dll'`r`n`r`n[[natives]]")
}
if($AffinityZip){
    Add-TestPlugin $AffinityZip 'Game/mods/KnowYourAffinity' @('KnowYourAffinity.dll','README.md','CHANGELOG.md','THIRD-PARTY-NOTICES.txt')
    $profileText+="`r`n[[natives]]`r`npath = 'KnowYourAffinity/KnowYourAffinity.dll'`r`n"
}
[IO.File]::WriteAllText("$root\preview.me3",($profileText -replace 'ER_TOWER_(?:ERTE|CONVERGENCE|ERC|ECS)\.sl2','ER_TOWER_LIVEQA.sl2'))
$checked=& "$root\Launch-Preview.ps1" -CheckOnly -Loader $Loader
if($checked.PackageDirectory -ne $root){throw 'Test package mismatch'}
Write-Output $root
if(!$Launch){return}
$saves=@(Get-ChildItem "$env:APPDATA\EldenRing" -Directory | ForEach-Object {Get-ChildItem -LiteralPath $_.FullName -File -Filter ER_TOWER_ERTE.sl2})
if($saves.Count -ne 1){throw 'Expected one source save'}
$save=$saves[0]
$qa=Join-Path $save.DirectoryName 'ER_TOWER_LIVEQA.sl2'
if(Test-Path -LiteralPath $qa){
    if(!(Test-Path -LiteralPath "$qa.tower-test")){throw 'Unmanaged QA save'}
}
if(Get-Process eldenring -ErrorAction SilentlyContinue){throw 'Game already running'}
$temp="$qa.$([guid]::NewGuid().ToString('N'))"
[IO.File]::Copy($save.FullName,$temp)
if(Test-Path -LiteralPath $qa){[IO.File]::Replace($temp,$qa,[NullString]::Value)}else{[IO.File]::Move($temp,$qa)}
if((Get-FileHash $qa).Hash -ne (Get-FileHash $save.FullName).Hash){throw 'Save copy mismatch'}
[IO.File]::WriteAllText("$qa.tower-test",$root)
$env:TOWER_TEST_LOADER=$Loader
$env:TOWER_TEST_HEAP=if($UseLoaderHeap){'loader'}elseif($UseGameHeap){'game'}else{'auto'}
$env:TOWER_TEST_ROOT=$root
$env:TOWER_TEST_SCENARIO=$Scenario.ToLowerInvariant()
python "$PSScriptRoot\live-retry.py" $root
exit $LASTEXITCODE
