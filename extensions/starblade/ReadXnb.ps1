param($Images,$Fna,$Output,[int[]]$Items=@(757,65,2880),[ValidateSet("Item","Projectile")]$Kind="Item")
$ErrorActionPreference='Stop'
$type=[Reflection.Assembly]::LoadFrom($Fna).GetType('Microsoft.Xna.Framework.Content.LzxDecoder',$true)
foreach($id in $Items){
 $b=[IO.File]::ReadAllBytes("$Images/${Kind}_$id.xnb")
 if($b.Length -lt 14 -or [Text.Encoding]::ASCII.GetString($b,0,4) -ne 'XNBw' -or $b[5] -notin 0,1,128,129 -or [BitConverter]::ToInt32($b,6) -ne $b.Length){throw "Unsupported image $id"}
 $decoded=[IO.MemoryStream]::new()
 if($b[5] -band 128){
  $size=[BitConverter]::ToInt32($b,10)
  if($size -le 0 -or $size -gt 16777216){throw "Bad length $id"}
  $source=[IO.MemoryStream]::new($b)
  $decoder=$type.GetConstructors(60)[0].Invoke(@([int]16))
  $offset=14
  while($decoded.Length -lt $size){
   $length=32768
   if($b[$offset] -eq 255){
    $length=[int]$b[$offset+1]*256+$b[$offset+2]
    $offset+=3
   }
   $n=[int]$b[$offset]*256+$b[$offset+1]
   $offset+=2
   if($n -le 0 -or $offset+$n -gt $b.Length -or $length -le 0 -or $length -gt 32768){throw "Invalid block $id"}
   $source.Position=$offset
   $expected=$decoded.Length+$length
   $rc=$type.GetMethod('Decompress',60).Invoke($decoder,@($source,$n,$decoded,$length))
   if($rc -ne 0 -or $decoded.Length -ne $expected){throw "Invalid texture $id"}
   $offset+=$n
  }
  if($decoded.Length -ne $size){throw "Invalid total length $id"}
 }else{
  $decoded.Write($b,10,$b.Length-10)
 }
 $decoded.Position=0;$r=[IO.BinaryReader]::new($decoded)
 if($r.ReadByte() -ne 1 -or !$r.ReadString().Contains('Texture2DReader')){throw 'Unexpected reader'}
 if($r.ReadInt32() -ne 0 -or $r.ReadByte() -ne 0 -or $r.ReadByte() -ne 1 -or $r.ReadInt32() -ne 0){throw 'Unexpected texture format'}
 $w=$r.ReadInt32();$h=$r.ReadInt32()
 if($r.ReadInt32() -ne 1 -or $r.ReadInt32() -ne $w*$h*4 -or $decoded.Length-$decoded.Position -ne $w*$h*4){throw 'Unexpected size'}
 [void][IO.Directory]::CreateDirectory($Output)
 [IO.File]::WriteAllBytes("$Output/$id.rgba",$r.ReadBytes($w*$h*4))
 "$id $w $h" |Set-Content "$Output/$id.txt" -Encoding ascii
 "$id $w x $h"
}
