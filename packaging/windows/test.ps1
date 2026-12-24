# Installs, updates and removes LL Studio the way winget does, and checks what is left.
#   packaging\windows\test.ps1 -Edition community -Setup dist\community\LL-Studio-Setup.exe
# It uses the real install folder and settings of the person running it, so it is meant for
# a throwaway machine (GitHub's runners) and stops where LL Studio is installed.
param([Parameter(Mandatory)][ValidateSet('community', 'official')][string]$Edition, [Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'
$Setup = (Resolve-Path $Setup).Path
$name, $id = if ($Edition -eq 'official') { 'LL Studio', 'LLStudio' } else { 'LL Studio Community', 'LLStudioCommunity' }
$dir = "$env:LOCALAPPDATA\Programs\$name"
$exe = "$dir\LL Studio.exe"
$entry = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\${id}_is1"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\$name.lnk"
if ((Test-Path $dir) -or (Test-Path $entry)) { throw "$name is installed here. Run this on a machine without it." }

function Check($what, $ok) {
    if (-not $ok) { throw "FAILED: $what" }
    Write-Host "ok  $what"
}
function Start-Quiet($file, $arguments) {
    $p = Start-Process $file -ArgumentList $arguments -PassThru
    if (-not $p.WaitForExit(120000)) { $p.Kill(); throw "$file waits for something" }
    $p.ExitCode
}
function Wait-For($what, [scriptblock]$test, $seconds = 40) {
    for ($i = 0; $i -lt $seconds * 2 -and -not (& $test); $i++) { Start-Sleep -Milliseconds 500 }
    Check $what (& $test)
}
function Save-Screen($path) {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $area = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = [Drawing.Bitmap]::new($area.Width, $area.Height)
    [Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
    $picture.Save($path)
}
$quiet = '/SP-', '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'

$version = (Get-Item $Setup).VersionInfo.ProductVersion.Trim()
Check 'installs without questions' ((Start-Quiet $Setup $quiet) -eq 0)
Check 'the app and its PDF engine are there' ((Test-Path $exe) -and (Test-Path "$dir\pdfium.dll"))
Check 'it is in the Start menu' (Test-Path $menu)
$info = Get-ItemProperty $entry
Check "Windows lists $name $version by P2Label" ($info.DisplayName -eq $name -and $info.DisplayVersion -eq $version -and $info.Publisher -eq 'P2Label')
Check 'the program names itself' ((Get-Item $exe).VersionInfo.ProductName -eq $name -and (Get-Item $exe).VersionInfo.ProductVersion -eq $version)

# Nothing a new Windows lacks: the C runtime is inside.
$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($exe))
Check 'it needs no Visual C++ runtime' ($text -notmatch '(?i)(vcruntime140|msvcp140)[_\w]*\.dll')

# The app itself, on data of its own.
$env:LABEL_STUDIO_CLOUD = Join-Path $env:RUNNER_TEMP 'll-cloud'
$env:LABEL_STUDIO_LIBRARY = Join-Path $env:RUNNER_TEMP 'll-library'
Set-ItemProperty $entry DisplayVersion '0.0.1' # as if the app had updated itself since
$said = Join-Path $env:RUNNER_TEMP 'll-said.txt'
$app = Start-Process $exe -PassThru -RedirectStandardError $said
Wait-For 'it starts' { $app.HasExited -or (Test-Path "$env:LABEL_STUDIO_CLOUD\running.txt") }
Start-Sleep 8
Get-Content $said
Check 'it stays open' (-not $app.HasExited)
Check 'its window is there' ($app.Refresh() -or $app.MainWindowTitle -like '*LL Studio*')
Save-Screen (Join-Path (Split-Path $Setup) 'screen.png')
Wait-For 'it corrects its version in the list of apps' { (Get-ItemProperty $entry).DisplayVersion -eq $version }

# While it is open nothing is replaced, and nothing it holds is lost.
Check 'an update is refused while the app is open' ((Start-Quiet $Setup $quiet) -eq 7)
$remove = $info.UninstallString.Trim('"')
Start-Quiet $remove $quiet | Out-Null
Check 'it is not removed while it is open' ((Test-Path $exe) -and (Test-Path $entry) -and -not $app.HasExited)
$app.Kill(); $app.WaitForExit()

Check 'installs again over itself' ((Start-Quiet $Setup $quiet) -eq 0)
New-Item -ItemType Directory "$dir\.ll-studio-update" | Out-Null
Set-Content "$dir\.ll-studio-update\old-0" 'left by an update'
if (-not (Test-Path $run)) { New-Item $run | Out-Null }
Set-ItemProperty $run 'LL Studio' "`"$exe`" --background"
Start-Quiet $remove $quiet | Out-Null
# The uninstaller hands over to a copy of itself, which deletes the folder last.
Wait-For 'it is removed completely' { -not (Test-Path $dir) -and -not (Test-Path $entry) -and -not (Test-Path $menu) }
Check 'it no longer starts with Windows' ($null -eq (Get-ItemProperty $run).'LL Studio')
Check 'labels and settings stay' (Test-Path $env:LABEL_STUDIO_CLOUD)

# Another copy that starts with Windows (the zip version) keeps doing so.
Check 'installs a last time' ((Start-Quiet $Setup $quiet) -eq 0)
Set-ItemProperty $run 'LL Studio' '"C:\Tools\LL Studio.exe" --background'
Start-Quiet $remove $quiet | Out-Null
Wait-For 'it is removed again' { -not (Test-Path $dir) }
Check 'another copy still starts with Windows' ((Get-ItemProperty $run).'LL Studio' -like '*Tools*')
Remove-ItemProperty $run 'LL Studio'
Write-Host "$name ${version}: the installer works"
