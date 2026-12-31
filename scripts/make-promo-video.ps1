# Renders the official 25-second 1080p 30 FPS ZynkN v0.3.3 promo trailer with FFmpeg 9.1.
param(
    [string]$ScenesDir = "C:\Users\jordi\.gemini\antigravity\brain\5c1a09fa-6e40-4e8a-b268-a091f0badf59\scratch\trailer_v4",
    [string]$OutMp4 = ""
)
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

$Hero = Join-Path $Root "website\assets\zynkn-hero.jpg"
$Logo = Join-Path $Root "website\assets\zynkn-256.png"
if (-not $OutMp4) {
    $OutMp4 = Join-Path $Root "website\assets\zynkn-promo.mp4"
}
New-Item -ItemType Directory -Force -Path (Split-Path $OutMp4) | Out-Null

$s1 = Join-Path $ScenesDir "s1_home.png"
$s2 = Join-Path $ScenesDir "s2_groups.png"
$s3 = Join-Path $ScenesDir "s3_vista.png"
$s4 = Join-Path $ScenesDir "s4_import.png"
$s5 = Join-Path $ScenesDir "s5_daylight.png"
$s6 = Join-Path $ScenesDir "s6_shield.png"
foreach ($f in @($Hero, $Logo, $s1, $s2, $s3, $s4, $s5, $s6)) {
    if (-not (Test-Path $f)) { throw "Missing asset: $f" }
}

$FontBold = "C\:/Windows/Fonts/segoeuib.ttf"
$FontReg  = "C\:/Windows/Fonts/segoeui.ttf"
$FontMono = "C\:/Windows/Fonts/consolab.ttf"

# Filtergraph: 9 animated clips joined via smooth xfade transitions (total = 25.1s @ 30fps)
$fc = @"
[0:v]scale=2112:1188,zoompan=z='1.0+0.08*on/105':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=105:s=1920x1080:fps=30,format=yuv420p,eq=brightness=-0.06:contrast=1.10:saturation=1.16[h0];
[1:v]scale=156:156,format=rgba,split=2[lgA][lgB];
[h0][lgA]overlay=x=(W-w)/2:y=255:format=auto,
drawtext=fontfile='$FontBold':text='ZynkN':fontsize=124:fontcolor=white:x=(w-text_w)/2:y=430:alpha='if(lt(t,0.45),t/0.45,1)',
drawtext=fontfile='$FontReg':text='El navegador nativo en Rust a 120 FPS':fontsize=38:fontcolor=0xCFD7EB:x=(w-text_w)/2:y=590:alpha='if(lt(t,0.65),max(0,(t-0.2)/0.45),1)',
drawtext=fontfile='$FontMono':text='v0.3.3  ·  WEBVIEW2  ·  H.264 / AAC / WIDEVINE DRM':fontsize=22:fontcolor=0xE06C8A:x=(w-text_w)/2:y=660:alpha='if(lt(t,0.85),max(0,(t-0.35)/0.5),1)',
fps=30,format=rgba[c0];

[0:v]scale=2112:1188,zoompan=z='1.06+0.04*on/99':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=99:s=1920x1080:fps=30,eq=brightness=-0.22:contrast=1.08:saturation=0.95,
drawbox=x=0:y=0:w=iw:h=ih:color=0x07080e@0.72:t=fill,
drawtext=fontfile='$FontMono':text='RENDIMIENTO REAL  ·  WINDOWS x64':fontsize=24:fontcolor=0x22D3EE:x=(w-text_w)/2:y=235,
drawtext=fontfile='$FontBold':text='19 MB':fontsize=90:fontcolor=0x34D399:x=190:y=400:enable='gte(t,0.12)',
drawtext=fontfile='$FontReg':text='RAM interfaz UI':fontsize=26:fontcolor=0xA6B0C6:x=205:y=512:enable='gte(t,0.12)',
drawtext=fontfile='$FontBold':text='12 MB':fontsize=90:fontcolor=white:x=625:y=400:enable='gte(t,0.34)',
drawtext=fontfile='$FontReg':text='Instalador ligero':fontsize=26:fontcolor=0xA6B0C6:x=635:y=512:enable='gte(t,0.34)',
drawtext=fontfile='$FontBold':text='120 FPS':fontsize=90:fontcolor=0x8B7CFF:x=1030:y=400:enable='gte(t,0.56)',
drawtext=fontfile='$FontReg':text='Direct3D 11 / GPUI':fontsize=26:fontcolor=0xA6B0C6:x=1050:y=512:enable='gte(t,0.56)',
drawtext=fontfile='$FontBold':text='98 ms':fontsize=90:fontcolor=0xE06C8A:x=1475:y=400:enable='gte(t,0.78)',
drawtext=fontfile='$FontReg':text='Cierre limpio':fontsize=26:fontcolor=0xA6B0C6:x=1485:y=512:enable='gte(t,0.78)',
fps=30,format=rgba[c1];

[2:v]scale=2304:1296,zoompan=z='1.08+0.09*on/93':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=93:s=1920x1080:fps=30,
drawbox=x=0:y=920:w=iw:h=160:color=0x06070c@0.78:t=fill,
drawbox=x=0:y=918:w=iw:h=2:color=0xE06C8A@0.75:t=fill,
drawtext=fontfile='$FontBold':text='Inicio estelar personalizable':fontsize=42:fontcolor=white:x=88:y=952,
drawtext=fontfile='$FontReg':text='Reloj en vivo, comandos @yt @tw @gh, rastreadores bloqueados y cero ruido':fontsize=25:fontcolor=0xB8C2D9:x=88:y=1010,
fps=30,format=rgba[c2];

[3:v]scale=2304:1296,zoompan=z='1.18+0.08*on/96':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=96:s=1920x1080:fps=30,
drawbox=x=0:y=920:w=iw:h=160:color=0x06070c@0.80:t=fill,
drawbox=x=0:y=918:w=iw:h=2:color=0x8B7CFF@0.80:t=fill,
drawtext=fontfile='$FontBold':text='Grupos cápsula + Auto-sleep real':fontsize=42:fontcolor=white:x=88:y=952,
drawtext=fontfile='$FontReg':text='Colapsa carpetas enteras y libera cientos de MB de RAM al instante':fontsize=25:fontcolor=0xB8C2D9:x=88:y=1010,
fps=30,format=rgba[c3];

[4:v]scale=2304:1296,zoompan=z='1.18+0.08*on/96':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=96:s=1920x1080:fps=30,
drawbox=x=0:y=920:w=iw:h=160:color=0x06070c@0.80:t=fill,
drawbox=x=0:y=918:w=iw:h=2:color=0x22D3EE@0.80:t=fill,
drawtext=fontfile='$FontBold':text='Split 50/50  ·  Dock lateral  ·  Peek / Glance':fontsize=42:fontcolor=white:x=88:y=952,
drawtext=fontfile='$FontReg':text='Multitarea flotante y ventanas completas independientes con Ctrl+N':fontsize=25:fontcolor=0xB8C2D9:x=88:y=1010,
fps=30,format=rgba[c4];

[5:v]scale=2304:1296,zoompan=z='1.18+0.08*on/90':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=90:s=1920x1080:fps=30,
drawbox=x=0:y=920:w=iw:h=160:color=0x06070c@0.80:t=fill,
drawbox=x=0:y=918:w=iw:h=2:color=0x22D3EE@0.75:t=fill,
drawtext=fontfile='$FontBold':text='Migración en 1 clic':fontsize=42:fontcolor=white:x=88:y=952,
drawtext=fontfile='$FontReg':text='Importa marcadores, historial y CSV cifrado desde Chrome, Comet, Edge, Brave y Firefox':fontsize=25:fontcolor=0xB8C2D9:x=88:y=1010,
fps=30,format=rgba[c5];

[6:v]scale=2304:1296,zoompan=z='1.15+0.08*on/90':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=90:s=1920x1080:fps=30,
drawbox=x=0:y=920:w=iw:h=160:color=0x0f172a@0.86:t=fill,
drawbox=x=0:y=918:w=iw:h=2:color=0x22D3EE@0.90:t=fill,
drawtext=fontfile='$FontBold':text='6 paquetes de tema en vivo':fontsize=42:fontcolor=white:x=88:y=952,
drawtext=fontfile='$FontReg':text='Midnight Cosmic, Obsidian OLED, Nord, Catppuccin, Cyber Violet y Daylight Claro':fontsize=25:fontcolor=0xE2E8F0:x=88:y=1010,
fps=30,format=rgba[c6];

[7:v]scale=2304:1296,zoompan=z='1.15+0.08*on/90':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=90:s=1920x1080:fps=30,
drawbox=x=0:y=920:w=iw:h=160:color=0x06070c@0.82:t=fill,
drawbox=x=0:y=918:w=iw:h=2:color=0x34D399@0.85:t=fill,
drawtext=fontfile='$FontBold':text='Escudo web  ·  DoH  ·  11 extensiones':fontsize=42:fontcolor=white:x=88:y=952,
drawtext=fontfile='$FontReg':text='Bloqueo de ads, rastreadores, phishing, cookies 3P y bóveda local DPAPI':fontsize=25:fontcolor=0xB8C2D9:x=88:y=1010,
fps=30,format=rgba[c7];

[0:v]scale=2112:1188,zoompan=z='1.10-0.08*on/114':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=114:s=1920x1080:fps=30,eq=brightness=-0.10:contrast=1.10:saturation=1.18[hend];
[hend][lgB]overlay=x=(W-w)/2:y=220:format=auto,
drawtext=fontfile='$FontBold':text='ZynkN':fontsize=108:fontcolor=white:x=(w-text_w)/2:y=395,
drawtext=fontfile='$FontBold':text='Descárgalo gratis':fontsize=44:fontcolor=0x22D3EE:x=(w-text_w)/2:y=535:alpha='if(lt(t,0.45),t/0.45,1)',
drawtext=fontfile='$FontMono':text='n.zynkapp.es   ·   github.com/yeosinn/zynkn':fontsize=29:fontcolor=0xE2E8F0:x=(w-text_w)/2:y=620:alpha='if(lt(t,0.65),max(0,(t-0.2)/0.45),1)',
drawtext=fontfile='$FontReg':text='Onboarding interactivo v4  ·  Windows 10 / 11 x64':fontsize=23:fontcolor=0x9AA5BD:x=(w-text_w)/2:y=685,
fps=30,format=rgba[c8];

[c0][c1]xfade=transition=fade:duration=0.5:offset=3.0[x1];
[x1][c2]xfade=transition=smoothleft:duration=0.5:offset=5.8[x2];
[x2][c3]xfade=transition=smoothleft:duration=0.5:offset=8.4[x3];
[x3][c4]xfade=transition=smoothright:duration=0.5:offset=11.1[x4];
[x4][c5]xfade=transition=wipeleft:duration=0.5:offset=13.8[x5];
[x5][c6]xfade=transition=fade:duration=0.5:offset=16.3[x6];
[x6][c7]xfade=transition=smoothleft:duration=0.5:offset=18.8[x7];
[x7][c8]xfade=transition=fade:duration=0.5:offset=21.3,
fade=t=in:st=0:d=0.5,fade=t=out:st=24.2:d=0.9,format=yuv420p[vout]
"@

$fcLine = ($fc -replace "`r?`n", "")

# Warm ambient synthwave chord progression (Am -> F -> C -> G) with gentle pulse
$audioExpr = "aevalsrc=0.055*sin(2*PI*(if(lt(mod(t\,12)\,3)\,110\,if(lt(mod(t\,12)\,6)\,87.31\,if(lt(mod(t\,12)\,9)\,130.81\,98))))*t)*(0.68+0.32*sin(2*PI*2.0*t))+0.036*sin(2*PI*(if(lt(mod(t\,12)\,3)\,164.81\,if(lt(mod(t\,12)\,6)\,130.81\,if(lt(mod(t\,12)\,9)\,196.0\,146.83))))*t)+0.028*sin(2*PI*(if(lt(mod(t\,12)\,3)\,220\,if(lt(mod(t\,12)\,6)\,174.61\,if(lt(mod(t\,12)\,9)\,261.63\,196.0))))*t)*(0.55+0.45*sin(2*PI*0.5*t))+0.018*sin(2*PI*440*t)*exp(-mod(t\,1.5)*2.8):s=48000:c=stereo"

Write-Host "[ZynkN] Rendering v0.3.3 promo trailer (25.1s 1080p30) -> $OutMp4 ..."
& $Ffmpeg -y `
    -loop 1 -t 4.0 -i $Hero `
    -loop 1 -t 4.0 -i $Logo `
    -loop 1 -t 3.5 -i $s1 `
    -loop 1 -t 3.6 -i $s2 `
    -loop 1 -t 3.6 -i $s3 `
    -loop 1 -t 3.4 -i $s4 `
    -loop 1 -t 3.4 -i $s5 `
    -loop 1 -t 3.4 -i $s6 `
    -f lavfi -t 25.1 -i $audioExpr `
    -filter_complex $fcLine `
    -map "[vout]" -map 8:a `
    -af "lowpass=f=1400,afade=t=in:st=0:d=1.0,afade=t=out:st=23.6:d=1.5" `
    -c:v libx264 -preset medium -crf 21 -pix_fmt yuv420p -movflags +faststart `
    -c:a aac -b:a 128k `
    -t 25.1 $OutMp4

if ($LASTEXITCODE -ne 0) {
    throw "ffmpeg failed with exit code $LASTEXITCODE"
}
$mb = [Math]::Round((Get-Item $OutMp4).Length / 1MB, 2)
Write-Host "[ZynkN] Trailer ready: $OutMp4 ($mb MB)"
