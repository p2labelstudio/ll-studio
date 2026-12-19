# Builds the community edition of the desktop app: tests, then dist\builds\community\windows.
# (The official edition is built from private\desktop\build.ps1.)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $env:LL_SYNC_URL = ''
    $env:LL_SYNC_PREVIOUS_URL = ''
    # Where updates come from (tools/release/community.env).
    foreach ($line in Get-Content 'tools\release\community.env') {
        if ($line -match '^\s*(LL_[A-Z_]+)=(.*)$') { Set-Item "env:$($Matches[1])" $Matches[2].Trim() }
    }
    # The PDF engine (PDF pages and shipping labels): the tests use it and it ships next to the app.
    $pdfium = 'vendor\pdfium\win-x64\bin\pdfium.dll'
    if (-not (Test-Path $pdfium)) { bash tools/fetch-pdfium.sh }
    cargo test --locked
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
    $out = if ($env:GITHUB_ACTIONS -eq 'true') { 'dist\community' } else { 'dist\builds\community\windows' }
    New-Item -ItemType Directory -Force -Path $out | Out-Null
    Copy-Item -LiteralPath 'target\release\label-studio.exe' -Destination "$out\LL Studio.exe"
    Copy-Item -LiteralPath $pdfium -Destination "$out\pdfium.dll"
    Write-Host "Built $out\LL Studio.exe (with pdfium.dll)"
} finally { Pop-Location }
