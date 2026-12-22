$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
function Pick-Folder($label,$candidate,$file){
 if($candidate -and (Test-Path -LiteralPath "$candidate/$file" -PathType Leaf)){return $candidate}
 $dialog=[Windows.Forms.FolderBrowserDialog]::new()
 $dialog.Description="$label  ·  $file"
 $dialog.ShowNewFolderButton=$false
 try{
  if($dialog.ShowDialog() -ne 'OK'){throw '已取消'}
  $path=$dialog.SelectedPath
  if(!(Test-Path -LiteralPath "$path/$file" -PathType Leaf)){throw "目录不对，缺少 $file"}
  return $path
 }finally{$dialog.Dispose()}
}
$packs=@{'1'='erte';'2'='convergence';'3'='shs';'4'='configure'}
$pack=$packs[(Read-Host '选择拓展包  1. 魂3拓展包   2. 法魂   3. 剑心修罗   4. 仅配置合并工具')]
if(!$pack){throw '请选择 1、2、3 或 4'}
if($pack -ne 'configure'){$source=Pick-Folder '选择原 Mod 中直接含 regulation.bin 的目录' '' 'regulation.bin'}
$tower=Pick-Folder '选择已经完成资源还原的 v146 启动器目录' (Split-Path $PSScriptRoot) 'ErdtreeTowerLauncher.exe'
$game=Pick-Folder '选择法环 Game 目录' $env:ER_GAME_DIR 'eldenring.exe'
$main=Pick-Folder '选择 main 源码（最新 main，或 6346d07 旧快照）' $env:TOWER_MAIN 'native/Cargo.lock'
$tools=Pick-Folder '选择 SceneBuilder 依赖目录' $env:SFROOT 'SoulsFormats.dll'
$defs=Pick-Folder '选择 eldenring 参数定义目录' $env:ER_PARAMDEFS 'EquipParamWeapon.xml'
if($pack -eq 'configure'){
 [IO.Directory]::CreateDirectory("$tower/expansions") | Out-Null
 @{Main=$main;Game=$game;Tools=$tools;Defs=$defs} | ConvertTo-Json | Set-Content -LiteralPath "$tower/expansions/build-paths.json" -Encoding utf8
 Write-Host '配置完成，请重新打开拓展包面板'
 return
}
& "$PSScriptRoot/Convert.ps1" -Pack $pack -Source $source -Tower $tower -Game $game -Main $main -Tools $tools -Defs $defs
