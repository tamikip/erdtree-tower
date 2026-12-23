param($stage,$Main,[Parameter(Mandatory)][ValidateSet('base','shs','erte','convergence','erte-shs','convergence-shs','erte-convergence','erte-convergence-shs')][string]$Pack,[string]$Target,[switch]$Verify,[string]$CiRoot,[switch]$Fast)
$ErrorActionPreference="Stop"
if($Pack -eq 'base' -and !$CiRoot){throw 'Base is CI only'}
$stage=(Get-Item -LiteralPath $stage).FullName
$parent=(Get-Item -LiteralPath (Split-Path $stage)).FullName
if($CiRoot){
 if(!$Verify -or $Target -or $PSVersionTable.PSVersion -lt [version]'7.2'){throw 'CI needs PowerShell 7.2+, -Verify and a private target'}
 if($Pack -eq 'base'){$env:TOWER_PRODUCT_VERSION='2.6.1'}
 $parent=[IO.Directory]::CreateDirectory((Join-Path $CiRoot $Pack)).FullName
 $Target=Join-Path $parent 'target'
 $env:ERDTREE_TOWER_LOG_DIR=[IO.Directory]::CreateDirectory("$parent/test-runtime").FullName
}
$build=Join-Path $parent ('.build-'+[guid]::NewGuid().ToString('N'))
if(!$Target){$Target=Join-Path $parent '.cargo-target'}
if($Pack -ne 'base' -and !(Test-Path -LiteralPath "$stage/changes.tsv" -PathType Leaf)){throw 'Missing import manifest'}
$hasPools=Test-Path -LiteralPath "$stage/scene-assets/expansion-encounters.tsv" -PathType Leaf
if($hasPools -ne ($Pack -notin 'shs','base')){throw 'Unexpected encounter manifest'}
# 单 DLL 通用架构：主线已内置运行时资源表加载（src/assets.rs）时，所有拓展包直接复用同一份主线通用 DLL，不再按 2^N 组合重复编译！
if(!$CiRoot -and !$Verify -and (Test-Path -LiteralPath "$Main/src/assets.rs" -PathType Leaf)){
 $prevSkipAtlas=$env:TOWER_SKIP_ATLAS_RESTORE
 $env:TOWER_SKIP_ATLAS_RESTORE='1'
 try {
  $profile=if($Fast){'fast'}else{'release'}
  if($Fast){
   cargo build --locked --profile fast --manifest-path "$Main/native/Cargo.toml"
  }else{
   cargo build --locked --release --manifest-path "$Main/native/Cargo.toml"
  }
  if($LASTEXITCODE){throw 'Universal Tower DLL build failed'}
  $srcDll="$Main/native/target/$profile/erdtree_tower_preview.dll"
  $dstDir=Join-Path $Target $profile
  if(!(Test-Path -LiteralPath $dstDir)){New-Item -ItemType Directory -Path $dstDir -Force | Out-Null}
  Copy-Item -LiteralPath $srcDll -Destination (Join-Path $dstDir 'erdtree_tower_preview.dll') -Force
  Write-Output "UNIVERSAL_DLL_SYNCED=$Pack ($profile)"
  return
 } finally {
  if($null -eq $prevSkipAtlas){Remove-Item Env:TOWER_SKIP_ATLAS_RESTORE -ErrorAction SilentlyContinue}else{$env:TOWER_SKIP_ATLAS_RESTORE=$prevSkipAtlas}
 }
}
$links=@('scene-builder','native/vendor')
$built=$false
$project=$build
New-Item -ItemType Directory -Path "$build/native" | Out-Null
try {
foreach($dir in 'src','localization','native/src'){
 Copy-Item -LiteralPath "$Main/$dir" -Destination "$build/$dir" -Recurse
}
if($Pack -ne 'base'){
Copy-Item -LiteralPath "$stage/changes.tsv" -Destination "$build/changes.tsv"
# Main contains the ember class and challenge switch patches since 5956bbf. Older snapshots (6346d07) keep using legacy/.
$legacy=!(Test-Path -LiteralPath "$build/native/src/terra_legendary.rs" -PathType Leaf)
$patches=if($legacy){"$PSScriptRoot/legacy"}else{$PSScriptRoot}
function Add-Patch([string]$path,[string[]]$scope=@()){
 git -c core.autocrlf=false -C $build apply --no-index --whitespace=nowarn @scope $path
 if($LASTEXITCODE){throw "Patch failed: $Pack / $path"}
}
if($legacy -and (Select-String -SimpleMatch 'unknown weapon parameter type' -LiteralPath "$build/src/weapon_training.rs")){Add-Patch "$patches/weapon-types.patch"}
Add-Patch "$PSScriptRoot/shadowblade.patch"
if($hasPools){Add-Patch "$patches/pools/native.patch"}
if($legacy){
 Add-Patch "$patches/ember-classes.patch"
 Add-Patch "$patches/challenge-switch.patch"
}
Add-Patch "$patches/runtime-opt.patch"
if(!$hasPools){Add-Patch "$PSScriptRoot/shs-catalog-test.patch"}
if($legacy -and $Pack -eq 'erte-convergence-shs'){Add-Patch "$patches/training-opt.patch"}
if(!$hasPools){Add-Patch "$PSScriptRoot/crystalian-shs.patch"}
elseif($legacy -and $Pack -ne 'erte-convergence-shs'){Add-Patch "$patches/crystalian.patch" '--exclude=native/src/training.rs'}
else{Add-Patch "$patches/crystalian.patch"}
Add-Patch "$PSScriptRoot/deadeye-source.patch"
if($Pack.Split('-') -contains 'convergence'){Add-Patch "$patches/jewel-legendary.patch"}
if(!$legacy){Add-Patch "$PSScriptRoot/motion-spells.patch"}
}
foreach($f in 'Cargo.toml','Cargo.lock','ProductInfo.props','native/Cargo.toml','native/Cargo.lock','native/build.rs'){
 Copy-Item -LiteralPath "$Main/$f" -Destination "$build/$f"
}
New-Item -ItemType Junction -Path "$build/scene-assets" -Target "$stage/scene-assets" | Out-Null
# Skip redundant 220MB atlas split/restore during expansion native builds (atlases are already materialized in $stage/scene-assets).
$prevSkipAtlas=$env:TOWER_SKIP_ATLAS_RESTORE
$env:TOWER_SKIP_ATLAS_RESTORE='1'
if($CiRoot){
 [IO.Directory]::Delete("$build/scene-assets")
 $sync=& "$PSScriptRoot/ci/Sync.ps1" -Prepared $build -Source $Main -Assets "$stage/scene-assets" -Cache $parent
 $project=$sync.Tree
 Write-Output "CI_INPUT_CHANGED=$($sync.Changed)"
 New-Item -ItemType Junction -Path "$project/scene-assets" -Target "$stage/scene-assets" | Out-Null
}elseif($Fast){
 [IO.Directory]::Delete("$build/scene-assets")
 $devRoot=Join-Path $parent ".dev-src-$Pack"
 if(!(Test-Path -LiteralPath $devRoot)){New-Item -ItemType Directory -Path $devRoot | Out-Null}
 function _DevHash($p){
  $sha=[Security.Cryptography.SHA256]::Create()
  $fs=[IO.File]::OpenRead($p)
  try { ([BitConverter]::ToString($sha.ComputeHash($fs))).Replace('-','') } finally { $fs.Dispose(); $sha.Dispose() }
 }
 $existing=@{}
 foreach($sub in 'src','localization','native/src','distribution','atlas-parts'){
  $sp=Join-Path $devRoot $sub
  if(Test-Path -LiteralPath $sp){
   foreach($f in Get-ChildItem -LiteralPath $sp -Recurse -File){
    $existing[$f.FullName.Substring($devRoot.Length+1)]=$f.FullName
   }
  }
 }
 foreach($rf in 'Cargo.toml','Cargo.lock','ProductInfo.props','changes.tsv','native\Cargo.toml','native\Cargo.lock','native\build.rs'){
  $rp=Join-Path $devRoot $rf
  if(Test-Path -LiteralPath $rp -PathType Leaf){$existing[$rf]=$rp}
 }
 $changedCount=0
 foreach($f in Get-ChildItem -LiteralPath $build -Recurse -File){
  $rel=$f.FullName.Substring($build.Length+1)
  $dst=Join-Path $devRoot $rel
  if(!$existing.ContainsKey($rel) -or (_DevHash $dst) -ne (_DevHash $f.FullName)){
   $dstDir=Split-Path -Parent $dst
   if(!(Test-Path -LiteralPath $dstDir)){New-Item -ItemType Directory -Path $dstDir -Force | Out-Null}
   [IO.File]::Copy($f.FullName,$dst,$true)
   [IO.File]::SetLastWriteTimeUtc($dst,[DateTime]::UtcNow)
   $changedCount++
  }
  $existing.Remove($rel) | Out-Null
 }
 foreach($stale in $existing.Values){Remove-Item -LiteralPath $stale -Force; $changedCount++}
 foreach($d in $links){
  $j=Join-Path $devRoot $d
  if(!(Test-Path -LiteralPath $j)){New-Item -ItemType Junction -Path $j -Target "$Main/$d" | Out-Null}
 }
 $jAssets=Join-Path $devRoot 'scene-assets'
 if(Test-Path -LiteralPath $jAssets){
  $it=Get-Item -LiteralPath $jAssets -Force
  if($it.LinkType -eq 'Junction'){[IO.Directory]::Delete($it.FullName)}
 }
 New-Item -ItemType Junction -Path $jAssets -Target "$stage/scene-assets" | Out-Null
 $project=$devRoot
 Write-Output "FAST_SYNC_CHANGED=$changedCount"
}else{
 foreach($f in 'src/lib.rs','native/src/lib.rs'){[IO.File]::SetLastWriteTimeUtc("$build/$f",[DateTime]::UtcNow)}
 foreach($d in $links){
  New-Item -ItemType Junction -Path "$build/$d" -Target "$Main/$d" | Out-Null
 }
}
 if($Verify){
  cargo test --quiet --locked --release --manifest-path "$project/Cargo.toml" --target-dir $Target --lib -- --test-threads=4
  if($LASTEXITCODE){throw "Core tests failed: $Pack"}
  cargo test --quiet --locked --release --manifest-path "$project/native/Cargo.toml" --target-dir $Target --lib -- --test-threads=1
  if($LASTEXITCODE){throw "Native tests failed: $Pack"}
 }
 if($Fast){
  cargo build --locked --profile fast --manifest-path "$project/native/Cargo.toml" --target-dir $Target
 }else{
  cargo build --locked --release --manifest-path "$project/native/Cargo.toml" --target-dir $Target
 }
 if($LASTEXITCODE){throw "Tower DLL build failed"}
 if($CiRoot){
  $dll="$target/release/erdtree_tower_preview.dll"
  if($hasPools){
   Copy-Item -LiteralPath $dll -Destination "$build/erdtree_tower_preview_v146.dll"
   python -X utf8 "$PSScriptRoot/pools/Check.py" $Pack $build
   if($LASTEXITCODE){throw "Candidate pool readback failed: $Pack"}
  }
  Write-Output "CI_SHA256=$((Get-FileHash -LiteralPath $dll).Hash)"
 }
 $built=$true
} finally {
 if($null -eq $prevSkipAtlas){Remove-Item Env:TOWER_SKIP_ATLAS_RESTORE -ErrorAction SilentlyContinue}else{$env:TOWER_SKIP_ATLAS_RESTORE=$prevSkipAtlas}
 if($project -ne $build){
  $link=Get-Item -LiteralPath "$project/scene-assets" -Force -ErrorAction SilentlyContinue
  if($link -and $link.LinkType -eq 'Junction'){[IO.Directory]::Delete($link.FullName)}
 }
 foreach($d in ($links+'scene-assets')){
  $junction=Get-Item -LiteralPath "$build/$d" -Force -ErrorAction SilentlyContinue
  if($junction -and $junction.LinkType -eq 'Junction'){[IO.Directory]::Delete($junction.FullName)}
 }
 if($built -or $CiRoot){
  $dir=Get-Item -LiteralPath $build -Force
  if($dir.Parent.FullName -ne $parent -or $dir.Name -notmatch '^\.build-[0-9a-f]{32}$' -or ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Unexpected build path'}
  if(Get-ChildItem -LiteralPath $dir.FullName -Force -Recurse -Attributes ReparsePoint | Select-Object -First 1){throw 'Unexpected build link'}
  Remove-Item -LiteralPath $dir.FullName -Recurse -Force
 }
}
