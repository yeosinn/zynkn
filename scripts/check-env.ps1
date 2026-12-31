Write-Output "=== DISCOS ==="
Get-PSDrive -PSProvider FileSystem |
    Select-Object Name, Root, @{N='FreeGB';E={[math]::Round($_.Free/1GB,2)}}, @{N='UsedGB';E={[math]::Round($_.Used/1GB,2)}} |
    Format-Table -AutoSize

Get-Volume -DriveLetter C,F -ErrorAction SilentlyContinue |
    Select-Object DriveLetter, FileSystem, DriveType, HealthStatus, @{N='SizeGB';E={[math]::Round($_.Size/1GB,2)}}, @{N='FreeGB';E={[math]::Round($_.SizeRemaining/1GB,2)}} |
    Format-Table -AutoSize

Write-Output "=== F:\ZynkN ==="
if (Test-Path "F:\ZynkN") {
    Get-ChildItem -Force "F:\ZynkN" | Select-Object Name, Mode, Length | Format-Table -AutoSize
} else {
    Write-Output "F:\ZynkN no existe"
}

Write-Output "=== TOOLCHAIN ==="
foreach ($cmd in @('rustc','cargo','rustup','git','cmake','ninja','cl','node','npm','python','ollama')) {
    $found = Get-Command $cmd -ErrorAction SilentlyContinue
    if ($found) {
        $ver = (& $cmd --version 2>&1 | Select-Object -First 1)
        Write-Output "$cmd : $($found.Source) | $ver"
    } else {
        Write-Output "$cmd : NOT FOUND"
    }
}

Write-Output "=== VARIABLES DE ENTORNO ==="
foreach ($v in @('CARGO_HOME','RUSTUP_HOME','CEF_PATH','CARGO_TARGET_DIR')) {
    $val = [Environment]::GetEnvironmentVariable($v, 'User')
    if (-not $val) { $val = [Environment]::GetEnvironmentVariable($v) }
    Write-Output "$v = $val"
}

Write-Output "=== VISUAL STUDIO / MSVC ==="
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (Test-Path $vswhere) {
    & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property displayName
    & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
} else {
    Write-Output "vswhere no encontrado"
}
