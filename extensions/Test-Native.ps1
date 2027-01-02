#Requires -Version 7.2
param(
    [string]$Tower=(Split-Path $PSScriptRoot),
    [string]$BaseSource,
    [ValidateSet('base','shs','erte','convergence','erte-shs','convergence-shs','erte-convergence','erte-convergence-shs')]
    [string[]]$Packs=@('erte-convergence-shs','shs','erte','convergence','erte-shs','convergence-shs','erte-convergence'),
    [ValidateRange(1,4)][int]$Jobs=2,
    [string]$CacheRoot,
    [switch]$Offline
)
$ErrorActionPreference='Stop'
$timer=[Diagnostics.Stopwatch]::StartNew()
$Tower=(Get-Item -LiteralPath $Tower).FullName
$packsRoot=Join-Path $Tower 'expansions'
$cfg=Get-Content -LiteralPath "$packsRoot/build-paths.json" -Raw -Encoding utf8 | ConvertFrom-Json
$main=(Get-Item -LiteralPath $cfg.Main).FullName
$runner=Join-Path $PSScriptRoot 'BuildNative.ps1'
$shell=Join-Path $PSHOME 'pwsh.exe'
if($BaseSource -and !$PSBoundParameters.ContainsKey('Packs')){$Packs=@('base')+$Packs}
if($Packs -contains 'base'){
    if(!$BaseSource){throw 'Specify -BaseSource for standalone 2.6.1'}
    $BaseSource=(Get-Item -LiteralPath $BaseSource).FullName
    foreach($file in 'src/lib.rs','native/src/lib.rs','Cargo.lock','native/Cargo.lock'){
        if(!(Test-Path -LiteralPath "$BaseSource/$file" -PathType Leaf)){throw "Missing base/$file"}
    }
}
if(!$Packs.Count -or @($Packs|Sort-Object -Unique).Count -ne $Packs.Count){throw 'Select at least one pack, without duplicates'}
$Packs=@($Packs | ForEach-Object {$_.ToLowerInvariant()})
if(!$CacheRoot){$CacheRoot=Join-Path (Split-Path $main) '.tower-ci'}
$cache=[IO.Path]::TrimEndingDirectorySeparator($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($CacheRoot))
for($dir=[IO.DirectoryInfo]::new($cache);$dir;$dir=$dir.Parent){
    if($dir.Exists -and ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Linked cache path: $dir"}
}
foreach($root in $Tower,$main,$BaseSource){
    if(!$root){continue}
    if($cache -eq $root -or $cache.StartsWith("$root\",[StringComparison]::OrdinalIgnoreCase)){throw 'Cache must be outside the game package and source'}
}
foreach($exe in 'git','cargo','python',$shell){[void](Get-Command $exe -ErrorAction Stop)}
[void][IO.Directory]::CreateDirectory($cache)
if((Get-Item -LiteralPath $cache).Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Linked cache root'}
$locks=@()
$previousOffline=$env:CARGO_NET_OFFLINE
$previousJobs=$env:CARGO_BUILD_JOBS
try {
    foreach($path in "$cache/ci.lock","$packsRoot/.combine.lock"){
        $locks+=[IO.File]::Open($path,'OpenOrCreate','ReadWrite','None')
    }
    foreach($pack in $Packs){
        foreach($path in "$cache/logs","$cache/$pack","$cache/$pack/target","$cache/$pack/test-runtime"){
            $entry=Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
            if($entry -and ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Linked cache: $path"}
        }
        if($pack -eq 'base'){continue}
        $stage=Join-Path $packsRoot $pack
        foreach($file in 'pack.id','changes.tsv','scene-assets/reward-catalog.txt','scene-assets/script/aicommon.luabnd.dcx'){
            if(!(Test-Path -LiteralPath "$stage/$file" -PathType Leaf)){throw "Missing $pack/$file"}
        }
        if([IO.File]::ReadAllText("$stage/pack.id").Trim() -cne $pack){throw "Wrong pack identity: $pack"}
        $kind=if($pack.Split('-') -contains 'convergence'){'combined'}else{'erte'}
        $expected=@((Get-FileHash -LiteralPath "$Tower/extensions/goals-$kind.dcx").Hash)
        if($pack -eq 'erte'){$expected+=@('FEBC5CB3A067961CCF9B39B41DF7749A63308E7C92E11E772169FD38B61D7515','2FF2A670BF371480EA67338CA21F72DD4EF4ED34AE90E39FEDF9874A2725ED33')}
        if($pack -in 'convergence','convergence-shs'){$expected+='9C964B897E0097C032A12E2DB56E6334288DF9D23879162BF4E9111EE8529927'}
        if($pack -eq 'erte-shs'){$expected+=@('0D4CE158074137289ABD0421B63DDB96C14F7536842334F2D68C48688FE6C1A0','37F228B0C18754B17FE7BC9CEB05F424F15CE2754817ECC63587D66C4037718E')}
        if($pack -in 'erte-convergence','erte-convergence-shs'){$expected+=@(
            '4659177A01236A9A42BBA9EE36D7B76372BD7CB7309E11664209FFB237C83167',
            'FED2E671871BC3D99544B83C8CA5A8940ABA3696DB580F5E079305E32441114A',
            'AA82FA3DCEEE2791175E3EC57096EB6DBF8666D987DE44E7DB54D8CEE0E91752'
        )}
        if((Get-FileHash -LiteralPath "$stage/scene-assets/script/aicommon.luabnd.dcx").Hash -notin $expected){throw "AI registry mismatch: $pack"}
    }
    if($Offline){$env:CARGO_NET_OFFLINE='true'}
    if(!$env:CARGO_BUILD_JOBS){$env:CARGO_BUILD_JOBS=[Math]::Max(1,[Math]::Min(4,[int][Math]::Floor([Environment]::ProcessorCount/$Jobs)))}
    $logs=[IO.Directory]::CreateDirectory("$cache/logs/$(Get-Date -Format yyyyMMdd-HHmmss-fff)").FullName
    Write-Host "Native CI: $($Packs.Count) packs, $Jobs workers. Logs: $logs"
    $rows=@($Packs | ForEach-Object -Parallel {
        $ErrorActionPreference='Stop'
        $pack=$_
        $log=Join-Path $using:logs "$pack.log"
        $watch=[Diagnostics.Stopwatch]::StartNew()
        $row=[ordered]@{pack=$pack;passed=$false;changed=$null;core=0;native=0;ignored=0;seconds=0;build=$null;sha256=$null;log=$log;error=$null}
        try {
            $stage=if($pack -eq 'base'){$using:BaseSource}else{Join-Path $using:packsRoot $pack}
            $reference=if($pack -eq 'base'){$using:Tower}else{$stage}
            $source=if($pack -eq 'base'){$using:BaseSource}else{$using:main}
            Write-Host "BUILD $pack"
            & $using:shell -NoProfile -NonInteractive -File $using:runner -Stage $stage -Main $source -Pack $pack -Verify -CiRoot $using:cache *> $log
            if($LASTEXITCODE){throw "Build or test failed ($LASTEXITCODE)"}
            $text=Get-Content -LiteralPath $log -Raw -Encoding utf8
            $tests=[regex]::Matches($text,'(?m)^test result: ok\. (\d+) passed; 0 failed; (\d+) ignored; 0 measured; 0 filtered out;')
            if($tests.Count -ne 2 -or $text -match 'test result: FAILED'){throw 'Incomplete test results'}
            $row.core=[int]$tests[0].Groups[1].Value
            $row.native=[int]$tests[1].Groups[1].Value
            $row.ignored=[int]$tests[0].Groups[2].Value+[int]$tests[1].Groups[2].Value
            if(!$row.core -or !$row.native){throw 'Empty test suite'}
            if($text -notmatch '(?m)^CI_INPUT_CHANGED=(True|False)'){throw 'Missing input report'}
            $row.changed=$Matches[1] -eq 'True'
            if($text -notmatch '(?m)^CI_SHA256=([A-F0-9]{64})'){throw 'Missing artifact hash'}
            $row.sha256=$Matches[1]
            $dll=Join-Path $using:cache "$pack/target/release/erdtree_tower_preview.dll"
            if((Get-FileHash -LiteralPath $dll).Hash -ne $row.sha256){throw 'Candidate hash mismatch'}
            $bytes=[Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($dll))
            $row.build=[regex]::Match($bytes,'SESSION_START build=([a-f0-9]{16}) protocol=').Groups[1].Value
            # Main has its own training ground (PRACTICE); older snapshots only get one from legacy/training-opt.patch (TRAINING).
            $practice=Test-Path -LiteralPath "$source/native/src/training.rs" -PathType Leaf
            if(!$row.build -or $bytes.Contains('PRACTICE ') -ne $practice -or
               $bytes.Contains('TRAINING ') -ne (!$practice -and $pack -eq 'erte-convergence-shs')){throw 'Wrong runtime flavor'}
            foreach($file in 'changes.tsv','scene-assets/reward-catalog.txt','scene-assets/boss-pool.txt'){
                if($pack -eq 'base' -and $file -eq 'changes.tsv'){continue}
                $expected=[Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes("$reference/$file"))
                if(!$expected -or (!$bytes.Contains($expected) -and !$bytes.Contains($expected.Replace("`r`n","`n")))){throw "Wrong embedded table: $file"}
            }
            $row.passed=$true
        }catch{
            $row.error=$_.Exception.Message
            Write-Host "FAIL $pack : $($row.error) -- $log"
            if(Test-Path -LiteralPath $log){Get-Content -LiteralPath $log -Tail 15 | ForEach-Object {Write-Host $_}}
        }
        $row.seconds=[Math]::Round($watch.Elapsed.TotalSeconds,2)
        Write-Host "DONE $pack passed=$($row.passed) seconds=$($row.seconds)"
        [pscustomobject]$row
    } -ThrottleLimit $Jobs)
    $rows=$rows | Sort-Object pack
    $summary=[ordered]@{seconds=[Math]::Round($timer.Elapsed.TotalSeconds,2);jobs=$Jobs;packs=@($rows)}
    $summary | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$logs/summary.json" -Encoding utf8
    $rows | Format-Table pack,passed,changed,core,native,ignored,seconds
    if(@($rows).Count -ne $Packs.Count -or @($rows|Where-Object {!$_.passed}).Count){throw "Native CI failed. See $logs"}
    Write-Output "PASS $($Packs.Count) packs in $($summary.seconds)s. Report: $logs/summary.json"
} finally {
    $env:CARGO_NET_OFFLINE=$previousOffline
    $env:CARGO_BUILD_JOBS=$previousJobs
    foreach($lock in $locks){$lock.Dispose()}
}
