# Сборка Luch. PowerShell 7.
#   .\build.ps1            — debug
#   .\build.ps1 release    — release
param([string]$Mode = "debug")

$ErrorActionPreference = "Stop"

$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"

# Rust GNU-тулчейну нужен полный mingw-w64 (assembler `as` для dlltool).
$mingw = Get-ChildItem (Join-Path $env:LOCALAPPDATA "Microsoft\WinGet\Packages") -Recurse `
    -Filter "x86_64-w64-mingw32-gcc.exe" -ErrorAction SilentlyContinue |
    Select-Object -First 1
if (-not $mingw) {
    Write-Host "mingw-w64 не найден. Установи: winget install --id BrechtSanders.WinLibs.POSIX.UCRT -e" -ForegroundColor Yellow
    exit 1
}

$env:Path = "$($mingw.DirectoryName);$cargoBin;" + $env:Path

Push-Location $PSScriptRoot
try {
    if ($Mode -eq "release") {
        cargo build --release
    } else {
        cargo build
    }
    exit $LASTEXITCODE
} finally {
    Pop-Location
}
