# Installs a published release through winget, from the listing tools/release/winget.mjs writes into
# -Out, checks that Windows lists it, and removes it. For a clean Windows (GitHub's machines): it
# changes a Windows policy and removes the app, so do not run it where LL Studio is in use.
param(
    [Parameter(Mandatory)][ValidateSet('official', 'community')][string]$Edition,
    [Parameter(Mandatory)][string]$Version,
    [string]$Out = 'listing'
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (-not $env:GITHUB_ACTIONS) { throw 'Only for a clean machine of GitHub Actions' }
$name = $Edition -eq 'community' ? 'LL Studio Community' : 'LL Studio'

$listing = node "$PSScriptRoot/../../tools/release/winget.mjs" $Version --edition $Edition --out $Out
winget --version
winget settings --enable LocalManifestFiles
# GitHub's winget is older than the listing format and only warns about its number (this
# exit code); an error in the listing still stops here.
$PSNativeCommandUseErrorActionPreference = $false
winget validate --manifest $listing
if ($LASTEXITCODE -notin 0, -1978335192) { throw "The listing is not valid ($LASTEXITCODE)" }
$PSNativeCommandUseErrorActionPreference = $true

# winget trusts what comes from its own catalogue, but not a listing from a file: Windows
# would ask "Do you want to run this file?" on this machine, where nobody can answer.
$policy = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Policies\Associations'
New-Item $policy -Force | Out-Null
Set-ItemProperty $policy LowRiskFileTypes '.exe'
$arguments = "install --manifest $listing --silent --accept-package-agreements --accept-source-agreements --disable-interactivity"
$install = Start-Process winget $arguments -NoNewWindow -PassThru
if (-not $install.WaitForExit(120000)) {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $area = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = [Drawing.Bitmap]::new($area.Width, $area.Height)
    [Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
    $picture.Save((Join-Path (Resolve-Path $Out) 'stuck.png'))
    throw 'winget install waits for something: see stuck.png in the artifact'
}
if ($install.ExitCode -ne 0) { throw "winget install failed ($($install.ExitCode))" }

$entry = { Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | Where-Object DisplayName -eq $name }
$app = & $entry
if (-not $app) { throw "$name is not in Windows' list of apps" }
if ($app.DisplayVersion -ne $Version) { throw "Windows lists $($app.DisplayVersion), not $Version" }
winget list --name $name --exact --accept-source-agreements --disable-interactivity

winget uninstall --manifest $listing --silent --disable-interactivity
if (& $entry) { throw "$name is still listed after its removal" }
