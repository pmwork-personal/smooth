# How long the graphics card works for each frame of the program in pace.rs, in milliseconds. It only reads a counter of the window manager.
#   .\cost.ps1 -set 'old.exe|SMOOTH_PLAIN=1','new.exe|','old.exe|'
# Each entry is a program and, after the line, variables for it, with commas between them. Compare in turns: the numbers drift with what else is running.
param([string[]]$set)
$dwm=(Get-Process dwm|select -First 1).Id
function used { ((Get-Counter "\GPU Engine(pid_${dwm}_*engtype_3D)\Running Time" -EA 0).CounterSamples|measure RawValue -Sum).Sum/1e4 }
foreach($e in $set){ $exe,$vars=$e -split '\|'
 $old=@{}; foreach($v in ($vars -split ',')){ if($v){$k,$x=$v -split '='; Set-Item "env:$k" $x; $old[$k]=1} }
 $a=used; Start-Process $exe "--render pace scale=1.625" -NoNewWindow -Wait -RedirectStandardOutput "$env:TEMP\cost.txt"; $o=Get-Content "$env:TEMP\cost.txt"; $b=used
 foreach($k in $old.Keys){ Remove-Item "env:$k" }
 $f=0;$l=0; foreach($line in $o){ if("$line" -match ': (\d+) frames, (\d+) late'){ $f+=[int]$matches[1]; $l+=[int]$matches[2] } }
 "{0,-26} {1:N2} ms of graphics per frame, {2} of {3} late" -f (Split-Path $e -Leaf),(($b-$a)/$f),$l,$f }
