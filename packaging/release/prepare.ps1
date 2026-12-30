param([ValidateSet('prod', 'dev')][string]$Channel = 'prod')
$ErrorActionPreference = 'Stop'
$required = 'AZURE_CLIENT_ID','AZURE_TENANT_ID','AZURE_SUBSCRIPTION_ID',
    'SIGNING_ENDPOINT','SIGNING_ACCOUNT','SIGNING_PROFILE','SIGNING_TIMESTAMP_URL',
    'SIGNING_PUBLISHER'
$missing = $required | Where-Object { [string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($_)) }
if ($missing) { throw "Missing variables: $($missing -join ', ')" }

function Get-SigningPackage($Name, $Version, $Hash) {
    $archive = "$env:RUNNER_TEMP\$Name.zip"
    Invoke-WebRequest "https://api.nuget.org/v3-flatcontainer/$Name/$Version/$Name.$Version.nupkg" -OutFile $archive
    if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $Hash) { throw "Invalid digest for $Name" }
    Expand-Archive $archive "$env:RUNNER_TEMP\$Name"
}
Get-SigningPackage microsoft.artifactsigning.client 1.0.151 35375a4bc4e1102da729fc3d8d9925f774c3baae6b8b7ff6398d948ca9ab0d8a
Get-SigningPackage microsoft.windows.sdk.buildtools 10.0.26100.3916 9cb064e5815cd3f3ae89ee223c82f7091be0caa07507e38b871137e4ea3d5d33
@{
    Endpoint = $env:SIGNING_ENDPOINT
    CodeSigningAccountName = $env:SIGNING_ACCOUNT
    CertificateProfileName = $env:SIGNING_PROFILE
} | ConvertTo-Json | Set-Content "$env:RUNNER_TEMP\signing.json"

$config = if ($Channel -eq 'prod') { 'src-tauri/tauri.prod.conf.json' } else { 'src-tauri/tauri.conf.json' }
$settings = Get-Content -Raw $config | ConvertFrom-Json -AsHashtable
if (!$settings.bundle.windows) { $settings.bundle.windows = @{} }
$settings.bundle.windows.signCommand = @{
    cmd = 'pwsh'
    args = @('-NoProfile', '-File', "$PSScriptRoot\sign.ps1", '%1')
}
$settings | ConvertTo-Json -Depth 100 | Set-Content $config
