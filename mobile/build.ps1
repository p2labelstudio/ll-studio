# Builds the Android app: the Rust engine for each CPU type, then the APKs.
#   .\build.ps1                      community edition (asks for a server)
#   .\build.ps1 -Edition official    official edition (needs private/ checked out: it adds
#                                    private/android/official and the Cloud address from
#                                    private/config/official.env)
# Output: dist\builds\<edition>\android\<debug or release>\LL-Studio-<abi>.apk
param([switch]$Debug, [ValidateSet('community', 'official')][string]$Edition = 'community')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$env:ANDROID_HOME = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { 'C:\Dev\android' }
$ndk = Get-ChildItem "$env:ANDROID_HOME\ndk" -Directory | Sort-Object Name -Descending | Select-Object -First 1
$env:ANDROID_NDK_HOME = $ndk.FullName

# The server the build connects to by default (none for the community edition).
$env:LL_SYNC_URL = ''
$env:LL_SYNC_PREVIOUS_URL = ''
# Where updates come from: tools\release\community.env, or the official settings.
$config = Join-Path $root 'tools\release\community.env'
if ($Edition -eq 'official') {
    $config = Join-Path $root 'private\config\official.env'
    if (-not (Test-Path $config)) { throw "The official edition needs $config (private repository)" }
}
foreach ($line in Get-Content $config) {
    if ($line -match '^\s*(LL_[A-Z_]+)=(.*)$') { Set-Item "env:$($Matches[1])" $Matches[2].Trim() }
}

Push-Location "$PSScriptRoot\core"
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -P 26 -o ..\android\app\src\main\jniLibs build --release
if ($LASTEXITCODE) { throw 'Rust engine build failed' }
Pop-Location

$flavor = (Get-Culture).TextInfo.ToTitleCase($Edition)
Push-Location "$PSScriptRoot\android"
$task = if ($Debug) { "assemble${flavor}Debug" } else { "assemble${flavor}Release" }
.\gradlew.bat $task --console=plain
if ($LASTEXITCODE) { throw 'Android build failed' }
Pop-Location

$kind = if ($Debug) { 'debug' } else { 'release' }
$out = "$root\dist\builds\$Edition\android\$kind"
New-Item -ItemType Directory -Force $out | Out-Null
Get-ChildItem "$PSScriptRoot\android\app\build\outputs\apk\$Edition\$kind\*.apk" | ForEach-Object {
    $abi = $_.BaseName -replace '^app-', '' -replace "^$Edition-", '' -replace "-$kind$", ''
    Copy-Item $_.FullName "$out\LL-Studio-$abi.apk" -Force
}
Get-ChildItem $out | Format-Table Name, @{ n = 'MB'; e = { '{0:N1}' -f ($_.Length / 1MB) } }
