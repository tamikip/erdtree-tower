param([switch]$CheckOnly)
$ErrorActionPreference='Stop'
if ($env:ERDTREE_TOWER_SEAMLESS_ENTRY) {throw 'Training requires a separate offline process.'}
if (!$CheckOnly -and (Get-Process eldenring -ErrorAction SilentlyContinue)) {throw 'Exit Elden Ring before starting training.'}
if ((Get-FileHash -LiteralPath "$PSScriptRoot/preview.me3").Hash -ne '7D9997F5435F36DA7D272CDF1D68BFEF24A79AD9C83C3D0E2FCC0CB23A50A364') {throw 'Training profile changed. Verify the offline save before launching.'}
if (Test-Path "$PSScriptRoot/plugins/natives.toml") {throw 'Extra native plugins are not allowed in training.'}
foreach ($name in 'SHSHurtbox','SHSProximityProbe','SHSTime','SHSWeaponSwap') {
    if (!(Test-Path -LiteralPath "$PSScriptRoot/dll/$name.dll" -PathType Leaf)) {throw "Missing $name.dll"}
}
$previous=$env:ERDTREE_TOWER_TRAINING
try {
    $env:ERDTREE_TOWER_TRAINING='1'
    & "$PSScriptRoot/Launch-Preview.ps1" -Loader ME3 -CheckOnly:$CheckOnly
} finally {
    $env:ERDTREE_TOWER_TRAINING=$previous
}
