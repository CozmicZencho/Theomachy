# Builds the Rust simulation as a native plugin and copies it into Unity.
# Usage: scripts\build-native.ps1 [-DebugBuild]
# Unity keeps native plugins loaded until the editor quits, so close Unity
# before rebuilding (Windows locks the loaded DLL).
param([switch]$DebugBuild)
$ErrorActionPreference = "Stop"

$root = Resolve-Path (Join-Path $PSScriptRoot "..")
Push-Location $root
try {
    if ($DebugBuild) {
        cargo build -p theomachy-ffi
        $buildProfile = "debug"
    } else {
        cargo build -p theomachy-ffi --release
        $buildProfile = "release"
    }
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

    $dest = Join-Path $root "unity/Assets/Plugins/x86_64"
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    Copy-Item (Join-Path $root "target/$buildProfile/theomachy_ffi.dll") (Join-Path $dest "theomachy_ffi.dll") -Force
    Write-Host "Copied theomachy_ffi.dll to $dest. Restart Unity if it was open."
} finally {
    Pop-Location
}
