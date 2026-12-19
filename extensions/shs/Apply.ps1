param($Source,$stage,$Game,$Tools,$Defs,$Tower)
$ErrorActionPreference='Stop'
function Assert-Digest($file,$expected){
 if((Get-FileHash -LiteralPath $file).Hash -ne $expected){throw "Unsupported version: $file"}
}
Assert-Digest "$Source/regulation.bin" C8A8EDAD8DA694F8D4211E1818DFB0A085B111CBE6A0E6E15E83E819B2E37CA1
Assert-Digest "$Source/action/script/c0000.hks" 18F3A0F5D7B44EBC98011D83280910A3F7FC110446C52EF6FBAEC3ED63297929
Assert-Digest "$Source/menu/01_000_fe.gfx" DEE09E5FC79C020F6C76AAB55276F2501C75F088D8A771AC3049E6EF843314E0
Assert-Digest "$Source/menu/01_001_fe_soul.gfx" E2B9DDCD0479AFD92720060EEB3FF034CEB7F25F81D889CDFEE38F2B4115D3AF

Assert-Digest "$Game/regulation.bin" B8CDAB84C0772F66811FDC5176A381877CA6657B37D420CC2C1562A90D63870E
$env:SFROOT=(Get-Item -LiteralPath $Tools).FullName
$env:PATH="$Game;$Tools/x64;"+$env:PATH
dotnet build "$PSScriptRoot/Convert.csproj" -c Release --nologo
if($LASTEXITCODE){throw 'Build failed'}

dotnet "$PSScriptRoot/bin/Release/net10.0/Convert.dll" $Source $Game "$stage/scene-assets" $Defs
if($LASTEXITCODE){throw "Conversion failed"}
dotnet "$PSScriptRoot/bin/Release/net10.0/Convert.dll" $Source $Game "$stage/scene-assets" $Defs ui
if($LASTEXITCODE){throw "HUD conversion failed"}
python "$PSScriptRoot/HudScale.py" "$Source/menu/01_000_fe.gfx" "$stage/scene-assets/menu/01_000_fe.gfx"
if($LASTEXITCODE){throw "HUD scaling failed"}
$utf=New-Object System.Text.UTF8Encoding($false)
$plugins=@{
 SHSWeaponSwap='96B481A4B10DD748EFEF762455C4734DC04B2DFC51EB5E3DFF0A3DCC11EACAAD'
 SHSTime='57FCA0A129B1A1F83DE92D8D038F8F8A3F0A4BE5F6F35937304DA76E073F78CE'
 SHSProximityProbe='B0B9AF14ED47B9012742DEAD67464AAE123A55D4C4EB340ED6872B7F4E25664D'
 SHSHurtbox='55D8DFB9AE4534BDE913562066C361E486A535A3DC7278F3304B8B359B6DADF2'
}
$profile=[IO.File]::ReadAllText("$stage/preview.me3").Replace('ER_TOWER_PREVIEW.sl2','ER_TOWER_SHS.sl2')
New-Item -ItemType Directory "$stage/dll"|Out-Null
foreach($name in $plugins.Keys|Sort-Object){
 Assert-Digest "$Source/../dll/$name.dll" $plugins[$name]
 foreach($ext in 'ini','dll'){Copy-Item -LiteralPath "$Source/../dll/$name.$ext" -Destination "$stage/dll"}
 $profile+="`r`n[[natives]]`r`npath = 'dll/$name.dll'`r`n"
}
[IO.File]::WriteAllText("$stage/asset-mode.txt",'full',$utf)
[IO.File]::WriteAllText("$stage/preview.me3",$profile,$utf)

& "$PSScriptRoot/Verify.ps1" $stage $Source $Tower
