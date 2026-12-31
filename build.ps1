param(
    [switch]$Test,
    [switch]$Debug
)

$ErrorActionPreference = "Stop"

if ($Test) {
    Write-Host "Running QuickIP v2.0 unit tests..." -ForegroundColor Cyan
    cargo test
    exit $LASTEXITCODE
}

if ($Debug) {
    Write-Host "Building QuickIP v2.0 (debug)..." -ForegroundColor Cyan
    cargo build
    Copy-Item -Force "target\debug\QuickIP.exe" ".\QuickIP.exe"
} else {
    Write-Host "Building QuickIP v2.0 (release single-file)..." -ForegroundColor Cyan
    cargo build --release
    Copy-Item -Force "target\release\QuickIP.exe" ".\QuickIP.exe"
}

Write-Host "Build succeeded: .\QuickIP.exe" -ForegroundColor Green
