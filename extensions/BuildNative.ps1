param($stage,$Main,[Parameter(Mandatory)][ValidateSet('base','shs','erte','convergence','erte-shs','convergence-shs','erte-convergence','erte-convergence-shs')][string]$Pack,[string]$Target,[switch]$Verify,[string]$CiRoot)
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
if(Select-String -SimpleMatch 'unknown weapon parameter type' -LiteralPath "$build/src/weapon_training.rs"){
 git -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/weapon-types.patch"
 if($LASTEXITCODE){throw "Weapon type compatibility patch failed"}
}
git -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/shadowblade.patch"
if($LASTEXITCODE){throw "Shadowblade starting gear patch failed"}
if($hasPools){
 git -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/pools/native.patch"
 if($LASTEXITCODE){throw "Expansion runtime patch failed"}
}
git -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/ember-classes.patch"
if($LASTEXITCODE){throw "Shadowblade ember class patch failed"}
git -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/challenge-switch.patch"
if($LASTEXITCODE){throw "Challenge switch patch failed"}
git -c core.autocrlf=false -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/runtime-opt.patch"
if($LASTEXITCODE){throw "Runtime optimization patch failed"}
if(!$hasPools){
 git -c core.autocrlf=false -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/shs-catalog-test.patch"
 if($LASTEXITCODE){throw "SHS catalog test patch failed"}
}
if($Pack -eq 'erte-convergence-shs'){
 git -c core.autocrlf=false -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/training-opt.patch"
 if($LASTEXITCODE){throw "Native training patch failed"}
}
$retire=if($hasPools){'crystalian.patch'}else{'crystalian-shs.patch'}
$scope=@()
if($Pack -ne 'erte-convergence-shs'){$scope+='--exclude=native/src/training.rs'}
git -c core.autocrlf=false -C $build apply --no-index --whitespace=nowarn @scope "$PSScriptRoot/$retire"
if($LASTEXITCODE){throw "Crystalian pool update failed: $Pack"}
git -c core.autocrlf=false -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/deadeye-source.patch"
if($LASTEXITCODE){throw "Deadeye hit source patch failed: $Pack"}
if($Pack.Split('-') -contains 'convergence'){
 git -c core.autocrlf=false -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/jewel-legendary.patch"
 if($LASTEXITCODE){throw "Legendary jewel patch failed: $Pack"}
}
}
foreach($f in 'Cargo.toml','Cargo.lock','ProductInfo.props','native/Cargo.toml','native/Cargo.lock','native/build.rs'){
 Copy-Item -LiteralPath "$Main/$f" -Destination "$build/$f"
}
New-Item -ItemType Junction -Path "$build/scene-assets" -Target "$stage/scene-assets" | Out-Null
# Snapshot the converted atlases before build.rs restores them.
if(Test-Path -LiteralPath "$Main/distribution/atlas_parts.py" -PathType Leaf){
 New-Item -ItemType Directory "$build/distribution" | Out-Null
 Copy-Item -LiteralPath "$Main/distribution/atlas_parts.py" -Destination "$build/distribution/"
 python "$build/distribution/atlas_parts.py" split
 if($LASTEXITCODE){throw "Expansion atlas snapshot failed"}
}
if($CiRoot){
 [IO.Directory]::Delete("$build/scene-assets")
 $sync=& "$PSScriptRoot/ci/Sync.ps1" -Prepared $build -Source $Main -Assets "$stage/scene-assets" -Cache $parent
 $project=$sync.Tree
 Write-Output "CI_INPUT_CHANGED=$($sync.Changed)"
 New-Item -ItemType Junction -Path "$project/scene-assets" -Target "$stage/scene-assets" | Out-Null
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
 cargo build --locked --release --manifest-path "$project/native/Cargo.toml" --target-dir $target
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
