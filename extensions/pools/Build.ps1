param($Stage,$Main,$Pack,$Defs,$Convergence,$Output)
$ErrorActionPreference='Stop'
$env:TowerMain=$Main
if($Pack.Split('-') -contains 'convergence'){
 if(!$Convergence){$Convergence=$env:TOWER_CONVERGENCE}
 $saved=Join-Path (Split-Path $Stage) 'convergence-source.txt'
 if(!$Convergence -and (Test-Path -LiteralPath $saved)){$Convergence=[IO.File]::ReadAllText($saved).Trim()}
 if(!$Convergence -or !(Test-Path -LiteralPath "$Convergence/regulation.bin")){throw 'Set TOWER_CONVERGENCE to the Convergence 3.0.4.1 mod folder first.'}
}else{$Convergence='-'}
if(Test-Path -LiteralPath $Output){throw "Use an empty output: $Output"}
dotnet build "$PSScriptRoot/Pools.csproj" -c Release --nologo
if($LASTEXITCODE){throw 'Pool tool build failed'}
dotnet "$PSScriptRoot/bin/Release/net10.0/Pools.dll" $Pack $Stage "$Main/scene-assets" $Convergence $Defs $Output build
if($LASTEXITCODE){throw "Pool generation failed: $Pack"}
