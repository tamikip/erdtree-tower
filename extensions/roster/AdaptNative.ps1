function Get-RosterNativeSource([string]$Source,[string]$Main,[string]$Ext,[string]$Work){
 $Source=$Source.Replace('--no-index --whitespace=nowarn','--no-index --ignore-space-change --whitespace=nowarn')
 $prefix='pub fn item_quality(id:u32)->u8 {'
 $guard='if super::terra_legendary::legendary(id){return 3;}'
 if(![IO.File]::ReadAllText("$Main/native/src/reward_ui.rs").Contains($prefix+$guard)){return $Source}
 $dir=[IO.Directory]::CreateDirectory("$Work/native-patches").FullName
 foreach($name in 'runtime-opt.patch','jewel-legendary.patch'){
  $text=[IO.File]::ReadAllText("$Ext/$name")
  $text=$text.Replace($prefix+'erdtree_tower::spell_affixes::variant',$prefix+$guard+'erdtree_tower::spell_affixes::variant')
  if($name -eq 'jewel-legendary.patch' -and !$text.Contains('+'+$prefix+$guard)){
   $text=$text.Replace('+'+$prefix,'+'+$prefix+$guard)
  }
  [IO.File]::WriteAllText("$dir/$name",$text)
  $Source=$Source.Replace('$env:ROSTER_EXT/'+$name,'$env:ROSTER_PATCH_DIR/'+$name)
 }
 $env:ROSTER_PATCH_DIR=$dir
 return $Source
}
