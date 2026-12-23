$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$version = (Get-Content -Raw src-tauri/tauri.prod.conf.json | ConvertFrom-Json).version
$setup = (Resolve-Path "artifacts/Text Chat Overlay Setup $version.exe").Path
$portable = (Resolve-Path "artifacts/Text Chat Overlay Portable $version.exe").Path
$installed = "$env:LOCALAPPDATA\Text Chat Overlay"
$profileRoot = "$env:LOCALAPPDATA\text-chat-overlay"
$legacy = "$env:LOCALAPPDATA\Programs\Fallout Chat Mod"

function Assert-Signed($Path) {
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate -or
        $signature.SignerCertificate.Subject -cne $env:SIGNING_PUBLISHER) {
        throw "Invalid signature, timestamp or publisher for $Path"
    }
    node packaging/release/inspect.mjs $Path
}

function Invoke-Installer($Path) {
    $result = Start-Process $Path -ArgumentList '/S' -Wait -PassThru
    if ($result.ExitCode -ne 0) { throw "Installer failed: $Path" }
}

function Test-Launch($Path, $Root) {
    $log = "$Root\logs\main.log"
    if (Test-Path $log) { Remove-Item -LiteralPath $log }
    $app = Start-Process $Path -WorkingDirectory (Split-Path $Path) -PassThru
    try {
        Start-Sleep 15
        $lines = Get-Content -Raw -LiteralPath $log
        if ($app.HasExited -or !$app.Responding -or $lines -match ' ERROR |panic|fatal' -or
            !$lines.Contains(" started $version windows") -or !$lines.Contains(" page ready $version windows")) {
            throw "Startup failed: $Path"
        }
        Write-Output "Verified started and page ready in $log"
    } finally {
        if (!$app.HasExited) { $app.Kill($true); $app.WaitForExit() }
    }
}

Assert-Signed $setup
Assert-Signed $portable
foreach ($path in $installed, $profileRoot, "$env:APPDATA\text-chat-overlay", $legacy) {
    if (Test-Path $path) { throw "Expected clean runner: $path" }
}
# A sentinel stands in for the legacy installation on the hosted runner.
New-Item -Type Directory -Path $legacy -Force | Out-Null
$sentinel = "$legacy\Fallout Chat Mod.exe"
Set-Content $sentinel 'legacy'
$uninstaller = "$installed\uninstall.exe"
foreach ($pass in 1, 2) {
    $marker = "$profileRoot\upgrade-marker.txt"
    if ($pass -eq 2) { Set-Content -LiteralPath $marker 'preserve' }
    Invoke-Installer $setup
    if ($pass -eq 2 -and (Get-Content -LiteralPath $marker) -cne 'preserve') {
        throw 'Upgrade did not preserve the installed profile'
    }
    $app = "$installed\text-chat-overlay.exe"
    Assert-Signed $app
    Assert-Signed $uninstaller
    Test-Launch $app $profileRoot
    if (!(Test-Path "$env:APPDATA\text-chat-overlay")) { throw 'Missing installed configuration' }
}
Invoke-Installer $uninstaller
if ((Test-Path $app) -or (Test-Path $uninstaller) -or (Get-Content $sentinel) -cne 'legacy') {
    throw 'Invalid removal or damaged legacy installation'
}

$folder = (New-Item -Type Directory "$env:RUNNER_TEMP\portable").FullName
Copy-Item $portable "$folder\overlay.exe"
Test-Launch "$folder\overlay.exe" "$folder\TCOData\prod"
if (!(Test-Path "$folder\TCOData\prod\Session")) { throw 'Missing portable session' }
