# First-time setup on Windows: the same as setup.sh.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if ((Test-Path .env) -and (Select-String -Path .env -Pattern '^ADMIN_KEY=' -Quiet)) {
    Write-Host '.env already has a key; nothing to do.'; exit 0
}
$version = if ($env:CONVEX_VERSION) { $env:CONVEX_VERSION } else { 'latest' }
$bytes = [byte[]]::new(32); [Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
$secret = -join ($bytes | ForEach-Object { $_.ToString('x2') })
$name = 'llstudio'
$key = (docker run --rm --entrypoint ./generate_key "ghcr.io/convex/convex-backend:$version" $name $secret).Trim()
# The address your devices reach this machine at: file links (labels, fonts) use it.
$ip = (Get-NetIPConfiguration | Where-Object { $_.IPv4DefaultGateway } | Select-Object -First 1).IPv4Address.IPAddress
if (-not $ip) { $ip = '127.0.0.1' }
Add-Content .env "INSTANCE_NAME=$name`nINSTANCE_SECRET=$secret`nADMIN_KEY=$key`nPUBLIC_URL=http://${ip}:3210`nPUBLIC_SITE_URL=http://${ip}:3211"
Write-Host "Wrote .env (devices will use http://${ip}:3210). Start the server with: docker compose up -d"
