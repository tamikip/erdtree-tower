#Requires -Version 7.2
param([Parameter(Mandatory)][string]$Prepared,[Parameter(Mandatory)][string]$Source,
      [Parameter(Mandatory)][string]$Assets,[Parameter(Mandatory)][string]$Cache)
$ErrorActionPreference='Stop'
function Digest($path) {
    $stream=[IO.File]::OpenRead($path)
    try { [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)) }
    finally { $stream.Dispose() }
}
function Files($path) {
    if((Get-Item -LiteralPath $path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint){throw "Unexpected link: $path"}
    foreach($f in Get-ChildItem -LiteralPath $path -Force -Recurse){
        if($f.Attributes -band [IO.FileAttributes]::ReparsePoint){throw "Unexpected link: $($f.FullName)"}
        if(!$f.PSIsContainer){$f}
    }
}
$cacheRoot=[IO.Directory]::CreateDirectory($Cache).FullName
if((Get-Item -LiteralPath $cacheRoot).Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Cache link refused'}
$tree=Join-Path $cacheRoot 'source'
$marker=Join-Path $cacheRoot 'tower-ci-v1'
if(!(Test-Path -LiteralPath $marker)){
    if(Test-Path -LiteralPath $tree){throw "Not a managed CI tree: $tree"}
    [IO.File]::WriteAllText($marker,'')
}
if((Get-Item -LiteralPath $marker).Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Cache marker link refused'}
[void][IO.Directory]::CreateDirectory($tree)
$old=@{}
foreach($f in Files $tree){$old[[IO.Path]::GetRelativePath($tree,$f.FullName)]=$f.FullName}
$changed=$false
foreach($part in '','native/vendor','scene-builder'){
    $dir=if($part){Join-Path $Source $part}else{$Prepared}
    if($part -and (Get-Item -LiteralPath $dir).LinkType -eq 'Junction'){
        $dir=[IO.Directory]::ResolveLinkTarget($dir,$true).FullName
    }
    foreach($f in Files $dir){
        $rel=[IO.Path]::GetRelativePath($dir,$f.FullName)
        if($part){$rel=Join-Path $part $rel}
        $dst=Join-Path $tree $rel
        if(!$old.ContainsKey($rel) -or (Digest $dst) -ne (Digest $f.FullName)){
            [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($dst))
            [IO.File]::Copy($f.FullName,$dst,$true)
            [IO.File]::SetLastWriteTimeUtc($dst,[DateTime]::UtcNow)
            $changed=$true
        }
        $old.Remove($rel)
    }
}
foreach($path in $old.Values){
    if(!$path.StartsWith($tree+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw 'Invalid stale file'}
    Remove-Item -LiteralPath $path -Force
    $changed=$true
}
# Cargo checks mtimes. Imported tables can have older timestamps than an existing build.
$assetsRoot=(Get-Item -LiteralPath $Assets).FullName
$inputs=@(Get-ChildItem -LiteralPath $assetsRoot -File | Where-Object Extension -in '.txt','.tsv')
if(Test-Path -LiteralPath "$assetsRoot/fonts"){$inputs+=@(Files "$assetsRoot/fonts")}
$fingerprint=(@($assetsRoot)+@($inputs | Sort-Object FullName | ForEach-Object {"$($_.FullName) $(Digest $_.FullName)"})) -join "`n"
if($changed -or [IO.File]::ReadAllText($marker) -cne $fingerprint){
    foreach($file in 'src/lib.rs','native/src/lib.rs','native/build.rs'){
        [IO.File]::SetLastWriteTimeUtc("$tree/$file",[DateTime]::UtcNow)
    }
    [IO.File]::WriteAllText($marker,$fingerprint)
    $changed=$true
}
[pscustomobject]@{Tree=$tree;Changed=$changed}
