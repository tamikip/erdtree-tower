param([string]$Tower,[switch]$CheckOnly)
$ErrorActionPreference='Stop'
if(!$Tower){
 $Tower=Split-Path $PSScriptRoot
 if(!(Test-Path -LiteralPath "$Tower/ErdtreeTowerLauncher.exe")){
  Add-Type -AssemblyName System.Windows.Forms
  $dialog=New-Object Windows.Forms.OpenFileDialog
  $dialog.Filter='ErdtreeTowerLauncher.exe|ErdtreeTowerLauncher.exe'
  if($dialog.ShowDialog() -ne 'OK'){return}
  $Tower=Split-Path $dialog.FileName
 }
}
$Tower=(Get-Item -LiteralPath $Tower).FullName
if(!$CheckOnly -and (Get-Process eldenring,ErdtreeTowerLauncher -ErrorAction SilentlyContinue)){throw 'Please exit the game and launcher first.'}
$queue=@()
$files=@('erdtree_tower_preview_v146.dll','scene-assets/regulation.bin','scene-assets/affix-v2-audit.tsv','scene-assets/affix-v2-catalog.txt','scene-assets/affix-v2-details.tsv','scene-assets/affix-v2-rarities.tsv','scene-assets/reward-details.tsv','scene-assets/weapon-instance-ice.tsv')
foreach($lang in 'zhocn','zhotw','engus'){$files+="scene-assets/msg/$lang/item_dlc02.msgbnd.dcx"}
$found=0
foreach($item in (Get-Content -Raw -Encoding UTF8 -LiteralPath "$PSScriptRoot/manifest.json" | ConvertFrom-Json)){
 $id=$item.pack
 if($id -notin 'erte','shs','convergence','erte-convergence','erte-shs','convergence-shs','erte-convergence-shs' -or $item.path -notin $files){throw 'Invalid patch path'}
 $base=Join-Path $Tower "expansions/$id"
 if(!(Test-Path -LiteralPath "$base/pack.id")){continue}
 if([IO.File]::ReadAllText("$base/pack.id").Trim() -cne $id){throw "Wrong pack: $id"}
 $found++
 $source=Join-Path "$PSScriptRoot/files/$id" $item.path
 $target=Join-Path $base $item.path
 if((Get-FileHash -LiteralPath $source).Hash -ne $item.after){throw "Damaged patch: $source"}
 $old=(Get-FileHash -LiteralPath $target).Hash
 if($old -eq $item.after){continue}
 if($old -ne $item.before){throw "Version mismatch: $target"}
 $queue+=[pscustomobject]@{source=$source;target=$target;relative="$id/$($item.path)";hash=$item.after}
}
if(!$found){throw 'No matching expansion found'}
Write-Host "Checked $found files. Pending changes: $($queue.Count)"
if($CheckOnly -or !$queue.Count){return}
$backup=Join-Path $Tower ('patch-backups/weapon-quality-'+[guid]::NewGuid().ToString('N'))
$done=@()
try{
 foreach($q in $queue){
  $bak=Join-Path $backup $q.relative
  [IO.Directory]::CreateDirectory((Split-Path $bak)) | Out-Null
  $temp=$q.target+'.new-'+[guid]::NewGuid().ToString('N')
  [IO.File]::Copy($q.source,$temp)
  if((Get-FileHash -LiteralPath $temp).Hash -ne $q.hash){throw 'Copy verification failed'}
  [IO.File]::Replace($temp,$q.target,$bak)
  $done+=$q
 }
}catch{
 foreach($q in $done){[IO.File]::Copy((Join-Path $backup $q.relative),$q.target,$true)}
 throw
}
Write-Host "Installed. Backup: $backup"
