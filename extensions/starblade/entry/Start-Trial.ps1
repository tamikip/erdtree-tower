param([Parameter(Mandatory)][ValidateSet('Solo','Coop')][string]$Mode,[switch]$CheckOnly)
$ErrorActionPreference='Stop'
$path=Join-Path $PSScriptRoot 'GamePath.txt'
$game=[IO.File]::ReadAllText($path,[Text.Encoding]::UTF8).Trim().Trim('"')
if(!$game -or ![IO.File]::Exists([IO.Path]::Combine($game,'eldenring.exe'))){
    throw "GamePath.txt 中的游戏目录无效，请检查 eldenring.exe 所在目录。"
}
if($Mode -eq 'Coop'){
    & "$PSScriptRoot/Launch-Charms-Coop.ps1" -GameDir $game -Loader ME3 -Network Steam -CheckOnly:$CheckOnly
}else{
    & "$PSScriptRoot/Launch-Preview.ps1" -GameDir $game -Loader ME3 -CheckOnly:$CheckOnly
}