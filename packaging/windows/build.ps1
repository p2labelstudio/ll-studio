# Makes LL-Studio-Setup.exe from a folder with the built app (LL Studio.exe and pdfium.dll):
#   packaging\windows\build.ps1 -Edition community -Source dist\community
# Needs Inno Setup 6 (GitHub's Windows runners have it).
param([Parameter(Mandatory)][ValidateSet('community', 'official')][string]$Edition, [Parameter(Mandatory)][string]$Source)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$Source = (Resolve-Path $Source).Path
$version = [regex]::Match((Get-Content (Join-Path $root 'Cargo.toml') -Raw), '(?m)^version = "(\d+\.\d+\.\d+)"').Groups[1].Value
if (-not $version) { throw 'No version in Cargo.toml' }
$iscc = (Get-Command iscc -ErrorAction SilentlyContinue).Source
foreach ($dir in "${env:ProgramFiles(x86)}\Inno Setup 6", "$env:ProgramFiles\Inno Setup 6", "$env:LOCALAPPDATA\Programs\Inno Setup 6") {
    if (-not $iscc -and (Test-Path "$dir\ISCC.exe")) { $iscc = "$dir\ISCC.exe" }
}
if (-not $iscc) { throw 'Inno Setup 6 is not installed (https://jrsoftware.org/isdl.php)' }
& $iscc /Qp "/DEdition=$Edition" "/DAppVersion=$version" "/DSource=$Source" "/O$Source" (Join-Path $PSScriptRoot 'installer.iss')
if ($LASTEXITCODE -ne 0) { throw 'The installer could not be made' }
Write-Host "Made $Source\LL-Studio-Setup.exe ($Edition $version)"
