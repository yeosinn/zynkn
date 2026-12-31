# Renders an 18-second 1080p promo video ad for ZynkN using FFmpeg 9.1 + brand assets.
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$Ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
if (-not $Ffmpeg) {
    $Ffmpeg = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages" -Recurse -Filter "ffmpeg.exe" -ErrorAction SilentlyContinue |
        Select-Object -First 1 -ExpandProperty FullName
}
if (-not $Ffmpeg) {
    throw "ffmpeg.exe not found"
}

$Hero = Join-Path $Root "docs\assets\zynkn-hero.jpg"
$Logo = Join-Path $Root "docs\assets\zynkn-256.png"
$OutDir = Join-Path $Root "dist"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutMp4 = Join-Path $OutDir "zynkn-promo.mp4"

$FontBold = "C\:/Windows/Fonts/segoeuib.ttf"
$FontReg  = "C\:/Windows/Fonts/segoeui.ttf"
$FontMono = "C\:/Windows/Fonts/consolab.ttf"

$filter = @"
[0:v]scale=2112:1188,zoompan=z='min(zoom+0.0005,1.10)':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=540:s=1920x1080:fps=30,format=rgba,eq=brightness=-0.04:contrast=1.08:saturation=1.12[bg];
[1:v]scale=136:136,format=rgba,split=2[logo1][logo2];
[bg][logo1]overlay=x=(W-w)/2:y=290:enable='between(t,0,3.6)':format=auto[v1];
[v1]drawtext=fontfile='$FontBold':text='ZynkN':fontsize=116:fontcolor=white:x=(w-text_w)/2:y=455:alpha='if(lt(t,0.5),t/0.5,if(lt(t,3.1),1,(3.6-t)/0.5))':enable='between(t,0,3.6)',
drawtext=fontfile='$FontReg':text='El navegador nativo en Rust a 120 FPS':fontsize=38:fontcolor=0xB8C2D9:x=(w-text_w)/2:y=605:alpha='if(lt(t,0.8),max(0,(t-0.3)/0.5),if(lt(t,3.1),1,(3.6-t)/0.5))':enable='between(t,0,3.6)',
drawbox=x=0:y=0:w=iw:h=ih:color=0x090a0e@0.72:t=fill:enable='between(t,3.6,7.4)',
drawtext=fontfile='$FontMono':text='RENDIMIENTO REAL  ·  WINDOWS x64':fontsize=24:fontcolor=0x22D3EE:x=(w-text_w)/2:y=245:alpha='if(lt(t,4.0),(t-3.6)/0.4,if(lt(t,7.0),1,(7.4-t)/0.4))':enable='between(t,3.6,7.4)',
drawtext=fontfile='$FontBold':text='479 ms':fontsize=86:fontcolor=white:x=200:y=410:enable='between(t,3.7,7.4)',
drawtext=fontfile='$FontReg':text='Arranque inicial':fontsize=26:fontcolor=0x98A0B2:x=210:y=515:enable='between(t,3.7,7.4)',
drawtext=fontfile='$FontBold':text='43 MB':fontsize=86:fontcolor=0x34D399:x=645:y=410:enable='between(t,4.0,7.4)',
drawtext=fontfile='$FontReg':text='RAM de interfaz UI':fontsize=26:fontcolor=0x98A0B2:x=650:y=515:enable='between(t,4.0,7.4)',
drawtext=fontfile='$FontBold':text='120 FPS':fontsize=86:fontcolor=0x8B7CFF:x=1045:y=410:enable='between(t,4.3,7.4)',
drawtext=fontfile='$FontReg':text='GPUI Direct3D 11':fontsize=26:fontcolor=0x98A0B2:x=1055:y=515:enable='between(t,4.3,7.4)',
drawtext=fontfile='$FontBold':text='179 ms':fontsize=86:fontcolor=0xE06C75:x=1475:y=410:enable='between(t,4.6,7.4)',
drawtext=fontfile='$FontReg':text='Cierre limpio':fontsize=26:fontcolor=0x98A0B2:x=1485:y=515:enable='between(t,4.6,7.4)',
drawbox=x=0:y=0:w=iw:h=ih:color=0x090a0e@0.72:t=fill:enable='between(t,7.4,11.2)',
drawtext=fontfile='$FontBold':text='Grupos cápsula  +  Auto-sleep':fontsize=70:fontcolor=white:x=(w-text_w)/2:y=390:alpha='if(lt(t,7.9),(t-7.4)/0.5,if(lt(t,10.7),1,(11.2-t)/0.5))':enable='between(t,7.4,11.2)',
drawtext=fontfile='$FontReg':text='Cierra procesos inactivos y libera RAM real al instante.':fontsize=34:fontcolor=0x22D3EE:x=(w-text_w)/2:y=495:alpha='if(lt(t,8.1),max(0,(t-7.6)/0.5),if(lt(t,10.7),1,(11.2-t)/0.5))':enable='between(t,7.4,11.2)',
drawtext=fontfile='$FontReg':text='Pantalla dividida 50/50  ·  Pestañas arrastrables  ·  Dock flotante':fontsize=28:fontcolor=0x98A0B2:x=(w-text_w)/2:y=585:alpha='if(lt(t,8.3),max(0,(t-7.8)/0.5),if(lt(t,10.7),1,(11.2-t)/0.5))':enable='between(t,7.4,11.2)',
drawbox=x=0:y=0:w=iw:h=ih:color=0x090a0e@0.72:t=fill:enable='between(t,11.2,14.6)',
drawtext=fontfile='$FontBold':text='Privado.  Traducido.  Tuyo.':fontsize=72:fontcolor=white:x=(w-text_w)/2:y=390:alpha='if(lt(t,11.7),(t-11.2)/0.5,if(lt(t,14.1),1,(14.6-t)/0.5))':enable='between(t,11.2,14.6)',
drawtext=fontfile='$FontReg':text='Escudo anti-rastreadores  ·  Traductor in-place  ·  Extensiones v1':fontsize=30:fontcolor=0x8B7CFF:x=(w-text_w)/2:y=505:alpha='if(lt(t,11.9),max(0,(t-11.4)/0.5),if(lt(t,14.1),1,(14.6-t)/0.5))':enable='between(t,11.2,14.6)',
drawtext=fontfile='$FontMono':text='SYNC CON CUENTA PROPIA  ·  AXUM + POSTGRESQL 17 + ARGON2ID':fontsize=24:fontcolor=0x34D399:x=(w-text_w)/2:y=585:alpha='if(lt(t,12.1),max(0,(t-11.6)/0.5),if(lt(t,14.1),1,(14.6-t)/0.5))':enable='between(t,11.2,14.6)'[v2];
[v2][logo2]overlay=x=(W-w)/2:y=250:enable='between(t,14.6,18.0)':format=auto[v3];
[v3]drawtext=fontfile='$FontBold':text='ZynkN':fontsize=96:fontcolor=white:x=(w-text_w)/2:y=415:enable='between(t,14.6,18.0)',
drawtext=fontfile='$FontBold':text='Descárgalo gratis':fontsize=42:fontcolor=0x22D3EE:x=(w-text_w)/2:y=545:enable='between(t,14.8,18.0)',
drawtext=fontfile='$FontMono':text='n.zynkapp.es   ·   github.com/yeosinn/zynkn':fontsize=30:fontcolor=0xC4CBD9:x=(w-text_w)/2:y=620:enable='between(t,15.0,18.0)',
fade=t=in:st=0:d=0.6,fade=t=out:st=17.2:d=0.8[vout]
"@

$filterOneLine = ($filter -replace "`r?`n", "")

Write-Host "[ZynkN] Rendering 1080p promo video to $OutMp4..."
& $Ffmpeg -y `
    -loop 1 -t 18 -i $Hero `
    -loop 1 -t 18 -i $Logo `
    -f lavfi -t 18 -i "aevalsrc=0.06*sin(2*PI*110*t)*(0.6+0.4*sin(2*PI*0.25*t))+0.04*sin(2*PI*165*t)+0.025*sin(2*PI*220*t)*exp(-mod(t\,3.6)*1.4):s=48000" `
    -filter_complex $filterOneLine `
    -map "[vout]" -map 2:a `
    -af "afade=t=in:st=0:d=1.2,afade=t=out:st=16.5:d=1.5,lowpass=f=900" `
    -c:v libx264 -preset medium -crf 20 -pix_fmt yuv420p -movflags +faststart `
    -c:a aac -b:a 128k `
    -t 18 $OutMp4

if ($LASTEXITCODE -ne 0) {
    throw "ffmpeg failed with exit code $LASTEXITCODE"
}
$mb = [Math]::Round((Get-Item $OutMp4).Length / 1MB, 2)
Write-Host "[ZynkN] Promo video created: $OutMp4 ($mb MB)"
