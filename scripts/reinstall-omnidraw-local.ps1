Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

param(
    [string]$TargetDir = "zzbuild-live"
)

$repoRoot = Split-Path -Parent $PSScriptRoot
$packageDir = Join-Path $repoRoot "packages\omnidraw-python"

Write-Host "==> Building OmniDraw Rust MCP binary"
$env:CARGO_TARGET_DIR = $TargetDir
& "$env:USERPROFILE\.cargo\bin\cargo.exe" build -p omnidraw-mcp --release

Write-Host "==> Reinstalling OmniDraw Python package"
pip install --upgrade --force-reinstall $packageDir

Write-Host ""
Write-Host "OmniDraw local reinstall completed."
Write-Host "Next step: reload your MCP server in the client."
