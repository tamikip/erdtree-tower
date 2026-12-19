param($stage,$Main)
$ErrorActionPreference="Stop"
$build=Join-Path (Split-Path $stage) ('.build-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path "$build/native" | Out-Null
Copy-Item -LiteralPath "$Main/src" -Destination "$build/src" -Recurse
if(Select-String -SimpleMatch 'unknown weapon parameter type' -LiteralPath "$build/src/weapon_training.rs"){
 git -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/weapon-types.patch"
 if($LASTEXITCODE){throw "Weapon type compatibility patch failed"}
}

$links=@('scene-builder','native/vendor')
foreach($dir in 'localization','native/src'){
 Copy-Item -LiteralPath "$Main/$dir" -Destination "$build/$dir" -Recurse
}
git -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/shadowblade.patch"
if($LASTEXITCODE){throw "Shadowblade starting gear patch failed"}
if(Test-Path -LiteralPath "$stage/scene-assets/expansion-encounters.tsv"){
 git -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/pools/native.patch"
 if($LASTEXITCODE){throw "Expansion runtime patch failed"}
}
git -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/ember-classes.patch"
if($LASTEXITCODE){throw "Shadowblade ember class patch failed"}
git -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/challenge-switch.patch"
if($LASTEXITCODE){throw "Challenge switch patch failed"}
if((Split-Path -Leaf $stage) -eq 'erte-convergence-shs'){
 git -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/training/native-training.patch"
 if($LASTEXITCODE){throw "Native training patch failed"}
}
git -C $build apply --no-index --whitespace=nowarn "$PSScriptRoot/chest-notice.patch"
if($LASTEXITCODE){throw "Co-op chest notice patch failed"}
foreach($f in 'src/lib.rs','native/src/lib.rs'){[IO.File]::SetLastWriteTimeUtc("$build/$f",[DateTime]::UtcNow)}
foreach($d in $links){
 New-Item -ItemType Junction -Path "$build/$d" -Target "$Main/$d" | Out-Null
}
New-Item -ItemType Junction -Path "$build/scene-assets" -Target "$stage/scene-assets" | Out-Null
foreach($f in 'Cargo.toml','Cargo.lock','ProductInfo.props','native/Cargo.toml','native/Cargo.lock','native/build.rs'){
 Copy-Item -LiteralPath "$Main/$f" -Destination "$build/$f"
}
$target=Join-Path (Split-Path $stage) '.cargo-target'
try {
 cargo build --locked --release --manifest-path "$build/native/Cargo.toml" --target-dir $target
 if($LASTEXITCODE){throw "Tower DLL build failed"}
} finally {
foreach($d in ($links+'scene-assets')){
 $junction=Get-Item -LiteralPath "$build/$d" -Force
 if($junction.LinkType -eq 'Junction'){[IO.Directory]::Delete($junction.FullName)}
}
}
