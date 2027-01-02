param(
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$CargoToml = Get-Content (Join-Path $Root "Cargo.toml") -Raw
if ($CargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
} else {
    throw "No se pudo leer la version de Cargo.toml"
}
$MsixVersion = "$Version.0"
$DistDir = Join-Path $Root "dist"
$StageDir = Join-Path $DistDir "msix-stage-v$Version"
$AssetsDir = Join-Path $StageDir "Assets"
$OutMsix = Join-Path $DistDir "ZynkN-v$Version-win64.msix"

$MakeAppx = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin" -Filter "makeappx.exe" -Recurse -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match "\\x64\\" } |
    Sort-Object FullName -Descending |
    Select-Object -First 1 -ExpandProperty FullName
if (-not $MakeAppx) {
    throw "No se encontro makeappx.exe en Windows Kits\10\bin."
}

if (-not $SkipBuild) {
    Write-Host "[ZynkN MSIX] Compilando zynkn release con feature store-msix (v$Version)..."
    & cargo build --release --bin zynkn --features zynkn-ui/store-msix
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build release (store-msix) fallo con codigo $LASTEXITCODE."
    }
}

$ExePath = Join-Path $Root "target\release\zynkn.exe"
if (-not (Test-Path $ExePath)) {
    throw "No se encontro $ExePath"
}

if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
New-Item -ItemType Directory -Force -Path $AssetsDir | Out-Null

Copy-Item -LiteralPath $ExePath -Destination (Join-Path $StageDir "zynkn.exe") -Force
$IconIco = Join-Path $Root "crates\zynkn-ui\assets\zynkn.ico"
if (Test-Path $IconIco) {
    Copy-Item -LiteralPath $IconIco -Destination (Join-Path $StageDir "zynkn.ico") -Force
}
$Trailer = Join-Path $Root "website\assets\zynkn-promo.mp4"
if (Test-Path $Trailer) {
    Copy-Item -LiteralPath $Trailer -Destination (Join-Path $StageDir "zynkn-promo.mp4") -Force
}

# Generate crisp MSIX visual assets from zynkn-256.png via System.Drawing
Add-Type -AssemblyName System.Drawing
$SrcPngPath = Join-Path $Root "crates\zynkn-ui\assets\zynkn-256.png"
$SrcImg = [System.Drawing.Image]::FromFile($SrcPngPath)
$BgColor = [System.Drawing.Color]::FromArgb(255, 13, 14, 20)

function Save-CenteredPng([string]$OutPath, [int]$W, [int]$H, [int]$IconSize, [bool]$FillBg) {
    $bmp = New-Object System.Drawing.Bitmap $W, $H, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    if ($FillBg) { $g.Clear($BgColor) } else { $g.Clear([System.Drawing.Color]::Transparent) }
    $x = [int](($W - $IconSize) / 2)
    $y = [int](($H - $IconSize) / 2)
    $g.DrawImage($SrcImg, $x, $y, $IconSize, $IconSize)
    $g.Dispose()
    $bmp.Save($OutPath, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

Save-CenteredPng (Join-Path $AssetsDir "StoreLogo.png") 50 50 42 $false
Save-CenteredPng (Join-Path $AssetsDir "Square44x44Logo.png") 44 44 40 $false
Save-CenteredPng (Join-Path $AssetsDir "Square44x44Logo.targetsize-44.png") 44 44 40 $false
Save-CenteredPng (Join-Path $AssetsDir "Square44x44Logo.targetsize-256.png") 256 256 232 $false
Save-CenteredPng (Join-Path $AssetsDir "Square150x150Logo.png") 150 150 104 $true
Save-CenteredPng (Join-Path $AssetsDir "Wide310x150Logo.png") 310 150 104 $true
Save-CenteredPng (Join-Path $AssetsDir "SplashScreen.png") 620 300 132 $true
$SrcImg.Dispose()

$Template = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot "msix\AppxManifest.xml.template"), [System.Text.UTF8Encoding]::new($false))
$Manifest = $Template.Replace("__VERSION__", $MsixVersion)
[System.IO.File]::WriteAllText((Join-Path $StageDir "AppxManifest.xml"), $Manifest, [System.Text.UTF8Encoding]::new($false))

if (Test-Path $OutMsix) { Remove-Item -Force $OutMsix }
Write-Host "[ZynkN MSIX] Empaquetando con $MakeAppx..."
& $MakeAppx pack /o /h SHA256 /d $StageDir /p $OutMsix
if ($LASTEXITCODE -ne 0) {
    throw "makeappx pack fallo con codigo $LASTEXITCODE."
}

$Hash = (Get-FileHash -Algorithm SHA256 -Path $OutMsix).Hash.ToLowerInvariant()
$Bytes = (Get-Item $OutMsix).Length
Write-Host "[ZynkN MSIX] OK: $OutMsix ($Bytes bytes, SHA-256: $Hash)"
Write-Host "[ZynkN MSIX] Sube este archivo .msix tal cual a Microsoft Partner Center (Microsoft lo firma automaticamente)."
