#Requires -Version 7.2
$ErrorActionPreference='Stop'
$root=Join-Path ([IO.Path]::GetTempPath()) ('tower-ci-test-'+[guid]::NewGuid().ToString('N'))
$src="$root/input"
$work="$root/cache"
foreach($dir in 'prepared/src','prepared/native/src','native/vendor','scene-builder','assets/fonts'){
    [void][IO.Directory]::CreateDirectory("$src/$dir")
}
foreach($f in 'prepared/src/lib.rs','prepared/native/src/lib.rs','prepared/native/build.rs','native/vendor/file.rs','scene-builder/data.cs','assets/data.tsv','assets/fonts/font.otf','prepared/changes.tsv'){
    [IO.File]::WriteAllText("$src/$f",'first')
}
function Sync-Inputs {& "$PSScriptRoot/Sync.ps1" -Prepared "$src/prepared" -Source $src -Assets "$src/assets" -Cache $work}
function Require($ok,$why){if(!$ok){throw $why}}
$first=Sync-Inputs
Require $first.Changed 'cold sync must be dirty'
$stamp=[IO.File]::GetLastWriteTimeUtc("$work/source/src/lib.rs")
[IO.File]::SetLastWriteTimeUtc("$src/prepared/src/lib.rs",[DateTime]::UtcNow.AddHours(1))
Require (!(Sync-Inputs).Changed) 'timestamp-only update must be clean'
Require ($stamp -eq [IO.File]::GetLastWriteTimeUtc("$work/source/src/lib.rs")) 'rewrote unchanged source'
foreach($f in 'prepared/src/lib.rs','prepared/native/src/lib.rs','native/vendor/file.rs','scene-builder/data.cs','assets/data.tsv','assets/fonts/font.otf','prepared/changes.tsv'){
    [IO.File]::WriteAllText("$src/$f",'other')
    [IO.File]::SetLastWriteTimeUtc("$src/$f",$stamp.AddDays(-1))
    Require (Sync-Inputs).Changed "missed change $f"
    Require (!(Sync-Inputs).Changed) "unstable cache $f"
}
[IO.File]::WriteAllText("$work/source/src/lib.rs",'corrupt')
Require (Sync-Inputs).Changed 'corrupt copy not repaired'
Require ([IO.File]::ReadAllText("$work/source/src/lib.rs") -eq 'other') 'bad recovery'
[IO.File]::WriteAllText("$work/source/obsolete.rs",'unused')
Require (Sync-Inputs).Changed 'stale source not detected'
Require (!(Test-Path -LiteralPath "$work/source/obsolete.rs")) 'obsolete file survived'
New-Item -ItemType Junction -Path "$work/source/trap" -Target "$src/assets" | Out-Null
$blocked=$false
try{Sync-Inputs}catch{if($_.Exception.Message -notmatch 'link'){throw};$blocked=$true}
if((Get-Item -LiteralPath "$work/source/trap").LinkType -eq 'Junction'){[IO.Directory]::Delete("$work/source/trap")}
Require $blocked 'linked output accepted'
Require (Test-Path -LiteralPath "$src/assets/data.tsv") 'modified input'
if((Split-Path $root -Leaf) -notmatch '^tower-ci-test-[a-f0-9]{32}$' -or
   (Get-Item -LiteralPath $root).Attributes -band [IO.FileAttributes]::ReparsePoint -or
   (Get-ChildItem -LiteralPath $root -Force -Recurse -Attributes ReparsePoint | Select-Object -First 1)){throw 'Unsafe fixture directory'}
Remove-Item -LiteralPath $root -Recurse -Force
Write-Output 'PASS cold/warm, timestamps, source, vendor, builder, asset, font, manifest, repair, removal and junction safety'
