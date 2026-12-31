param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$CargoArgs = @("check")
)

$ErrorActionPreference = "Stop"

$vsCmake = "C:\Program Files\Microsoft Visual Studio\18\Community\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin"
$vsNinja = "C:\Program Files\Microsoft Visual Studio\18\Community\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja"

if ((Test-Path $vsCmake) -and ($env:PATH -notlike "*$vsCmake*")) {
    $env:PATH = "$vsCmake;$env:PATH"
}
if ((Test-Path $vsNinja) -and ($env:PATH -notlike "*$vsNinja*")) {
    $env:PATH = "$vsNinja;$env:PATH"
}

if (-not $env:CEF_PATH) {
    $userCef = [Environment]::GetEnvironmentVariable("CEF_PATH", "User")
    if ($userCef) {
        $env:CEF_PATH = $userCef
    } else {
        $env:CEF_PATH = "F:\dev\cef"
    }
}

Write-Host "[ZynkN] CEF_PATH=$env:CEF_PATH"
Write-Host "[ZynkN] Running: cargo $($CargoArgs -join ' ')"
& cargo @CargoArgs
exit $LASTEXITCODE
