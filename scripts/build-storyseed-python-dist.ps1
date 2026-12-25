Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

param(
    [string]$TargetDir = "zzbuild-live"
)

$repoRoot = Split-Path -Parent $PSScriptRoot
$packageDir = Join-Path $repoRoot "packages\storyseed-python"
$binaryPath = Join-Path $repoRoot "$TargetDir\release\storyseed.exe"

Write-Host "==> Building StorySeed Rust MCP binary"
$env:CARGO_TARGET_DIR = $TargetDir
& "$env:USERPROFILE\.cargo\bin\cargo.exe" build -p storyseed-mcp --release

Write-Host "==> Preparing Python package build"
$env:STORYSEED_PACKAGE_BINARY = $binaryPath

Write-Host "==> Building Python sdist and wheel"
python -m build $packageDir

Write-Host ""
Write-Host "Python package build completed."
Write-Host "Artifacts should be available under packages\storyseed-python\dist"
