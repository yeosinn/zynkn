param(
    [ValidateSet("webview2", "cef")]
    [string]$Backend = "webview2",
    [switch]$FromDebug,
    [switch]$SkipBuild,
    [switch]$SkipZip,
    [switch]$SkipInstaller,
    [string]$DownloadBaseUrl = "https://github.com/yeosinn/zynkn/releases/latest/download",
    [string]$ReleaseNotes = "ZynkN v0.6.0 para Windows x64: Setup oscuro personalizado, fix de scroll en Ajustes, RAM Budget, Auto Game Mode, Audio Ducking, Smart Tab Router y X-Ray A-F."
)

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$CargoToml = Get-Content (Join-Path $Root "Cargo.toml") -Raw
if ($CargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
} else {
    $Version = "0.1.0"
}

$ProfileName = if ($FromDebug) { "debug" } else { "release" }
$TargetDir = Join-Path $Root "target\$ProfileName"
$DistDir = Join-Path $Root "dist"
$StageName = "ZynkN-v$Version-win64"
$StageDir = Join-Path $DistDir $StageName

Write-Host "[ZynkN] Empaquetando v$Version ($ProfileName, backend=$Backend)..."

if (-not $SkipBuild) {
    if ($Backend -eq "webview2") {
        if ($FromDebug) {
            & cargo build --bin zynkn
        } else {
            & cargo build --release --bin zynkn
        }
    } else {
        $devScript = Join-Path $Root "scripts\dev.ps1"
        if ($FromDebug) {
            & powershell -ExecutionPolicy Bypass -File $devScript build --bin zynkn --no-default-features --features cef-backend
        } else {
            & powershell -ExecutionPolicy Bypass -File $devScript build --release --bin zynkn --no-default-features --features cef-backend
        }
    }
    if ($LASTEXITCODE -ne 0) {
        throw "La compilacion fallo con codigo $LASTEXITCODE."
    }
}

$ExePath = Join-Path $TargetDir "zynkn.exe"
if (-not (Test-Path $ExePath)) {
    throw "No se encontro $ExePath."
}

New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
if (Test-Path $StageDir) {
    Remove-Item -Recurse -Force $StageDir
}
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

if ($Backend -eq "cef") {
    # Runtime files only (excludes .pdb, .lib, .d, CMakeLists.txt, bootstrap*.exe, .zynkn-profile, debug.log)
    $RuntimeExtensions = @(".dll", ".pak", ".bin", ".dat", ".json")
    $RuntimeExact = @("zynkn.exe", "CREDITS.html")

    Get-ChildItem -Path $TargetDir -File | ForEach-Object {
        $keep = ($RuntimeExact -contains $_.Name) -or ($RuntimeExtensions -contains $_.Extension.ToLowerInvariant())
        if ($_.Name -eq "archive.json" -or $_.Name -eq "zynkn.d") { $keep = $false }
        if ($keep) {
            Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $StageDir $_.Name) -Force
        }
    }

    $LocalesSrc = Join-Path $TargetDir "locales"
    if (Test-Path $LocalesSrc) {
        Copy-Item -LiteralPath $LocalesSrc -Destination (Join-Path $StageDir "locales") -Recurse -Force
    }
} else {
    # WebView2 backend: lean staging (never bundle stale CEF DLLs/paks sitting in target\release!)
    Copy-Item -LiteralPath $ExePath -Destination (Join-Path $StageDir "zynkn.exe") -Force
}

$TrailerSrc = Join-Path $Root "website\assets\zynkn-promo.mp4"
if (Test-Path $TrailerSrc) {
    Copy-Item -LiteralPath $TrailerSrc -Destination (Join-Path $StageDir "zynkn-promo.mp4") -Force
} else {
    Write-Host "[ZynkN] Aviso: no se encontro $TrailerSrc; el onboarding usara fallback online." -ForegroundColor Yellow
}

$IconSrc = Join-Path $Root "crates\zynkn-ui\assets\zynkn.ico"
if (Test-Path $IconSrc) {
    Copy-Item -LiteralPath $IconSrc -Destination (Join-Path $StageDir "zynkn.ico") -Force
}

$StageExeHash = (Get-FileHash -Algorithm SHA256 -Path (Join-Path $StageDir "zynkn.exe")).Hash.ToLowerInvariant()
$StageSizeMb = [Math]::Round(((Get-ChildItem $StageDir -Recurse -File | Measure-Object Length -Sum).Sum / 1MB), 1)
Write-Host "[ZynkN] Staging listo en $StageDir ($StageSizeMb MB, zynkn.exe SHA-256: $StageExeHash)"

$Artifacts = @()

if (-not $SkipZip) {
    $ZipName = "$StageName-portable.zip"
    $ZipPath = Join-Path $DistDir $ZipName
    if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
    Write-Host "[ZynkN] Generando portable ZIP: $ZipName..."
    Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal
    $ZipHash = (Get-FileHash -Algorithm SHA256 -Path $ZipPath).Hash.ToLowerInvariant()
    $Artifacts += [pscustomobject]@{ File = $ZipName; Sha256 = $ZipHash }
}

$SetupExeName = "ZynkN-Setup-v$Version-win64.exe"
$SetupExePath = Join-Path $DistDir $SetupExeName
$SetupSha = $null

if (-not $SkipInstaller) {
    $Iscc = $null
    $cmd = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue
    if ($cmd) {
        $Iscc = $cmd.Source
    } else {
        foreach ($candidate in @(
            "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
            "C:\Program Files\Inno Setup 6\ISCC.exe",
            "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
        )) {
            if (Test-Path $candidate) { $Iscc = $candidate; break }
        }
    }

    if ($Iscc) {
        Write-Host "[ZynkN] Compilando instalador con Inno Setup ($Iscc)..."
        $IssPath = Join-Path $PSScriptRoot "zynkn.iss"
        & $Iscc "/DAppVersion=$Version" "/DStageDir=$StageDir" "/DOutputDir=$DistDir" $IssPath
        if ($LASTEXITCODE -ne 0) {
            throw "Inno Setup fallo con codigo $LASTEXITCODE."
        }
        $SetupSha = (Get-FileHash -Algorithm SHA256 -Path $SetupExePath).Hash.ToLowerInvariant()
        $Artifacts += [pscustomobject]@{ File = $SetupExeName; Sha256 = $SetupSha }
        Write-Host "[ZynkN] Instalador creado: $SetupExePath"
    } else {
        Write-Host "[ZynkN] Inno Setup (ISCC.exe) no esta instalado." -ForegroundColor Yellow
        Write-Host "        Instalar con: winget install JRSoftware.InnoSetup" -ForegroundColor Yellow
        Write-Host "        Luego re-ejecuta: powershell -ExecutionPolicy Bypass -File .\installer\build-release.ps1 -SkipBuild" -ForegroundColor Yellow
    }
}

$SumsPath = Join-Path $DistDir "SHA256SUMS.txt"
$SumsLines = @("$StageExeHash  zynkn.exe")
foreach ($a in $Artifacts) {
    $SumsLines += "$($a.Sha256)  $($a.File)"
}
$Utf8NoBom = New-Object System.Text.UTF8Encoding $false
[System.IO.File]::WriteAllText($SumsPath, ($SumsLines -join "`n") + "`n", $Utf8NoBom)

$ManifestUrl = if ($SetupSha) {
    "$DownloadBaseUrl/$SetupExeName"
} else {
    "$DownloadBaseUrl/$StageName-portable.zip"
}
$ManifestSha = if ($SetupSha) {
    $SetupSha
} elseif ($Artifacts.Count -gt 0) {
    $Artifacts[0].Sha256
} else {
    $StageExeHash
}

$Manifest = [ordered]@{
    version = $Version
    channel = "stable"
    releasedAt = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    notes = $ReleaseNotes
    url = $ManifestUrl
    sha256 = $ManifestSha
}
$ManifestPath = Join-Path $DistDir "latest.json"
[System.IO.File]::WriteAllText($ManifestPath, ($Manifest | ConvertTo-Json -Depth 4) + "`n", $Utf8NoBom)

Write-Host "[ZynkN] Manifiesto generado: $ManifestPath"
Write-Host "[ZynkN] Checksums: $SumsPath"
