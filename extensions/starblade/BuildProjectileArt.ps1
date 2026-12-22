param([Parameter(Mandatory)]$Images,[Parameter(Mandatory)]$Fna,[Parameter(Mandatory)]$Output)
$ErrorActionPreference='Stop'
$raw=Join-Path $Output 'raw'
& "$PSScriptRoot/ReadXnb.ps1" $Images $Fna "$raw/items" @(4956,757,65,2880,1826,3063,3018) Item
& "$PSScriptRoot/ReadXnb.ps1" $Images $Fna $raw @(304,274,636,1001,502,483,484,9,132,451,726,567,568,933,503,12,612,953,321,985,611,997,984,946) Projectile
python -X utf8 "$PSScriptRoot/Projectiles.py" $raw $Output
if($LASTEXITCODE){throw 'Projectile atlas build failed'}
