# Packs a release build into the files that go to GitHub Releases:
#   Luch-v<version>-x64.zip  Luch\luch.exe, LICENSE.txt, THIRD_PARTY_LICENSES.txt
#   SHA256SUMS.txt
# Usage: scripts/package.ps1 [-Out release]
# Run from anywhere after `cargo build --release --locked` and `cargo about generate` (see docs/development.md).
param([string]$Out = 'release')

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"' |
    Select-Object -First 1).Matches[0].Groups[1].Value
$dest = [IO.Path]::Combine($root, $Out)

Remove-Item $dest -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory $dest | Out-Null

# The archive holds one folder, so unpacking it never spills files next to others.
$stage = Join-Path ([IO.Path]::GetTempPath()) "luch-package-$PID"
$app = Join-Path $stage 'Luch'
New-Item -ItemType Directory $app -Force | Out-Null
Copy-Item (Join-Path $root 'target/release/luch.exe') (Join-Path $app 'luch.exe')
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $app 'LICENSE.txt')
Copy-Item (Join-Path $root 'THIRD_PARTY_LICENSES.txt') (Join-Path $app 'THIRD_PARTY_LICENSES.txt')
$zip = Join-Path $dest "Luch-v$version-x64.zip"
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip, [IO.Compression.CompressionLevel]::Optimal, $false)
Remove-Item $stage -Recurse -Force

$sums = Get-ChildItem $dest -File | ForEach-Object { '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name }
[IO.File]::WriteAllText((Join-Path $dest 'SHA256SUMS.txt'), ($sums -join "`n") + "`n")
Get-ChildItem $dest -File | ForEach-Object { '{0,-30} {1,10} bytes' -f $_.Name, $_.Length }
