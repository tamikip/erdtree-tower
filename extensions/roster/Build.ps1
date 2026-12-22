param(
 [Parameter(Mandatory)] [string]$Pack,
 [Parameter(Mandatory)] [string]$Tower,
 [Parameter(Mandatory)] [string]$Work,
 [Parameter(Mandatory)] [string]$Erte,
 [Parameter(Mandatory)] [string]$Convergence,
 [string]$Main=(Resolve-Path "$PSScriptRoot/../..").Path
)
$ErrorActionPreference='Stop'
if($Pack -notin 'erte','convergence','erte-shs','convergence-shs','erte-convergence','erte-convergence-shs'){throw 'Unknown expansion'}
$original="$Tower/expansions/$Pack"
$stage="$Work/stage/$Pack"
if((Test-Path $stage) -or (Test-Path "$original/scene-assets/roster-links.tsv")){throw 'Use an unmodified expansion and a fresh stage'}
$config=Get-Content -Raw "$Tower/expansions/build-paths.json" | ConvertFrom-Json
$env:SFROOT=$config.Tools
$env:Path="$($config.Game);$env:SFROOT/x64;"+$env:Path
& "$PSScriptRoot/Prepare.ps1" $Main $Work
robocopy $original $stage /E /XJ /XD seamless-entry /MT:4 /NFL /NDL /R:1 /W:1
if($LASTEXITCODE -ge 8){throw 'Failed to stage original'}
foreach($mode in 'maps','params','assets','verify'){
 dotnet "$Work/converter/bin/Release/net10.0/Roster.dll" $Pack $original "$stage/scene-assets" $config.Defs $Erte $Convergence "$PSScriptRoot/actors.tsv" $mode
 if($LASTEXITCODE){throw "Roster $mode failed"}
}
$ext="$Tower/extensions"
$source=[IO.File]::ReadAllText("$ext/BuildNative.ps1").Replace('$PSScriptRoot','$env:ROSTER_EXT')
. "$PSScriptRoot/AdaptNative.ps1"
$source=Get-RosterNativeSource $source $Main $ext $Work
$marker="foreach("+ '$f' +" in 'Cargo.toml','Cargo.lock'"
if(!$source.Contains($marker)){throw 'Unsupported build script'}
$env:ROSTER_EXT=$ext
$env:ROSTER_CODE=$PSScriptRoot
$insert=@'
python -X utf8 "$env:ROSTER_CODE/install.py" $build $Pack
if($LASTEXITCODE){throw 'Roster patch failed'}
'@
$source=$source.Replace($marker,$insert+[Environment]::NewLine+$marker)
$check=@'
cargo test --locked --release --manifest-path "$project/native/Cargo.toml" --target-dir $target --lib -- enemies:: boss_phases:: roster_stage_ignores --test-threads=1
if($LASTEXITCODE){throw 'Roster tests failed'}
'@
if(!$source.Contains(' cargo build --locked --release')){throw 'Unsupported cargo command'}
$source=$source.Replace(' cargo build --locked --release',$check+[Environment]::NewLine+' cargo build --locked --release')
& ([scriptblock]::Create($source)) $stage $Main $Pack "$Work/target"
Copy-Item "$Work/target/release/erdtree_tower_preview.dll" "$stage/erdtree_tower_preview_v146.dll" -Force
python -X utf8 "$ext/pools/Check.py" $Pack $stage
if($LASTEXITCODE){throw 'Pool validation failed'}
& "$stage/Launch-Preview.ps1" -GameDir $config.Game -CheckOnly
