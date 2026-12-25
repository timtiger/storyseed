Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

param(
    [string]$TargetDir = "zzbuild-live"
)

$repoRoot = Split-Path -Parent $PSScriptRoot
$packageDir = Join-Path $repoRoot "packages\storyseed-python"

Write-Host "==> Building StorySeed Rust MCP binary"
$env:CARGO_TARGET_DIR = $TargetDir
& "$env:USERPROFILE\.cargo\bin\cargo.exe" build -p storyseed-mcp --release

Write-Host "==> Reinstalling StorySeed Python package"
pip install --upgrade --force-reinstall $packageDir

Write-Host ""
Write-Host "StorySeed local reinstall completed."
Write-Host "Next step: reload your MCP server in the client."
