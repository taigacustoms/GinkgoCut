# Builds GinkgoCutFL (the floor program) and its Windows installer.
#
#   powershell -ExecutionPolicy Bypass -File tools\package-floor.ps1
#
# Result: dist\GinkgoCutFL-<version>-setup.exe (and the program in
# dist\stage-floor). Needs Rust (cargo) and Inno Setup 6
# or 7.

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
if (-not $cargo) { $cargo = "$env:USERPROFILE\.cargo\bin\cargo.exe" }
$iscc = @(
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 7\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 7\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 7\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup 6 or 7 is not installed (ISCC.exe not found)." }

# The version of the floor crate.
$version = (Select-String -Path "crates\cut-floor\Cargo.toml" -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
Write-Host "GinkgoCutFL $version"

& $cargo build --release -p cut-floor
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$stage = Join-Path $root "dist\stage-floor"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "target\release\GinkgoCutFL.exe" $stage
Copy-Item "LICENSE" (Join-Path $stage "LICENSE.txt")
Copy-Item "crates\cut-floor\README.md" $stage

& $iscc "/DVersion=$version" "/DSource=$stage" "/DOutputDir=$(Join-Path $root 'dist')" "packaging\windows\floor.iss"
if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed" }
Write-Host "Done: dist\GinkgoCutFL-$version-setup.exe"
