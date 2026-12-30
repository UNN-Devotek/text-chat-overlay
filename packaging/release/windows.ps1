param([ValidateSet('prod', 'dev')][string]$Channel = 'prod', [switch]$Unsigned)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$source = if ($Channel -eq 'prod') { 'tauri.prod.conf.json' } else { 'tauri.conf.json' }
$config = Get-Content -Raw "src-tauri/$source" | ConvertFrom-Json
$version = $config.version
$logged = [regex]::Escape($version)
$product = $config.productName
$setup = (Resolve-Path "artifacts/$product Setup $version.exe").Path
$portable = (Resolve-Path "artifacts/$product Portable $version.exe").Path
$installed = "$env:LOCALAPPDATA\$product"
$profileRoot = "$env:LOCALAPPDATA\$($config.identifier)"
$roaming = "$env:APPDATA\$($config.identifier)"
$startup = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$legacy = "$env:LOCALAPPDATA\Programs\Fallout Chat Mod"

function Assert-Package($Path) {
    node packaging/release/inspect.mjs $Path
    if ($Unsigned) { return }
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne 'Valid' -or !$signature.TimeStamperCertificate -or
        $signature.SignerCertificate.Subject -cne $env:SIGNING_PUBLISHER) {
        throw "Invalid signature, timestamp or publisher for $Path"
    }
}

function Invoke-Installer($Path) {
    $code = (Start-Process $Path -ArgumentList '/S' -Wait -PassThru).ExitCode
    if ($code -ne 0) { throw "Installer failed with ${code}: $Path" }
}

function Assert-Closed($App) {
    if (!$App.HasExited) { throw 'The installer did not close the running overlay' }
}

function Test-Launch($Path, $Root) {
    $log = "$Root\logs\main.log"
    if (Test-Path $log) { Remove-Item -LiteralPath $log }
    $app = Start-Process $Path -WorkingDirectory (Split-Path $Path) -PassThru
    try {
        $deadline = (Get-Date).AddSeconds(60)
        do {
            Start-Sleep 1
            $lines = if (Test-Path $log) { Get-Content -Raw -LiteralPath $log }
        } until ($app.HasExited -or $lines -match " page ready $logged windows" -or (Get-Date) -gt $deadline)
        $app.Refresh()
        if ($app.HasExited -or !$app.Responding -or $lines -match ' ERROR |panic|fatal' -or
            $lines -notmatch " started $logged windows" -or $lines -notmatch " page ready $logged windows") {
            throw "Startup failed: $Path (exited: $($app.HasExited), responding: $($app.Responding))`n$lines"
        }
        Write-Output "Verified started and page ready in $log"
    } finally {
        if (!$app.HasExited) { $app.Kill($true); $app.WaitForExit() }
    }
}

Assert-Package $setup
Assert-Package $portable
foreach ($path in $installed, $profileRoot, $roaming, $legacy) {
    if (Test-Path $path) { throw "Expected clean runner: $path" }
}
# A sentinel stands in for the legacy installation on the hosted runner.
New-Item -Type Directory -Path $legacy -Force | Out-Null
$sentinel = "$legacy\Fallout Chat Mod.exe"
Set-Content $sentinel 'legacy'
$app = "$installed\$($config.mainBinaryName).exe"
$uninstaller = "$installed\uninstall.exe"
foreach ($pass in 1, 2) {
    $marker = "$profileRoot\upgrade-marker.txt"
    if ($pass -eq 2) {
        Set-Content -LiteralPath $marker 'preserve'
        $running = Start-Process $app -PassThru
        Start-Sleep 10
    }
    Invoke-Installer $setup
    if ($pass -eq 2) {
        Assert-Closed $running
        if ((Get-Content -LiteralPath $marker) -cne 'preserve') { throw 'Upgrade did not preserve the installed profile' }
    }
    Assert-Package $app
    Assert-Package $uninstaller
    Test-Launch $app $profileRoot
    if (!(Test-Path $roaming)) { throw 'Missing installed configuration' }
    if (!(Get-ItemProperty $startup).$product) { throw 'Missing start at login' }
}

# The player runs a newer setup over the running overlay.
$settings = "$roaming\settings.json"
$wanted = @{ x = 120; y = 90; width = 640; height = 480 }
@{ schemaVersion = 1; appearance = @{ themeId = 'amber' }; window = @{ bounds = $wanted } } |
    ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $settings
$running = Start-Process $app -PassThru
Start-Sleep 10
Start-Process $setup
$deadline = (Get-Date).AddSeconds(90)
do {
    Start-Sleep 1
    $reopened = Get-Process | Where-Object { $_.Path -eq $app -and $_.Id -ne $running.Id }
} until ($reopened -or (Get-Date) -gt $deadline)
Assert-Closed $running
if (!$reopened) { throw 'The setup did not reopen the overlay' }
Start-Sleep 10
$saved = Get-Content -Raw -LiteralPath $settings | ConvertFrom-Json
foreach ($side in $wanted.Keys) {
    if ($saved.window.bounds.$side -ne $wanted[$side]) { throw "The update changed ${side}: $($saved.window.bounds)" }
}
if ($saved.appearance.themeId -ne 'amber') { throw 'The update changed the theme' }
if (!(Get-ItemProperty $startup).$product) { throw 'The update removed start at login' }
$reopened | Stop-Process -Force
$reopened | Wait-Process

$lock = [IO.File]::Open($app, 'Open', 'Read', 'Read')
try {
    if ((Start-Process $setup -ArgumentList '/S' -Wait -PassThru).ExitCode -eq 0) { throw 'Installed over a locked file' }
} finally { $lock.Dispose() }

$running = Start-Process $app -PassThru
Start-Sleep 10
Invoke-Installer $uninstaller
Assert-Closed $running
if ((Test-Path $app) -or (Test-Path $uninstaller) -or (Get-ItemProperty $startup).$product) { throw 'Incomplete removal' }
if (!(Test-Path $marker) -or (Get-Content $sentinel) -cne 'legacy') { throw 'Removal damaged a profile or the legacy installation' }

$folder = (New-Item -Type Directory "$env:RUNNER_TEMP\portable").FullName
Copy-Item $portable "$folder\overlay.exe"
Test-Launch "$folder\overlay.exe" "$folder\TCOData\$Channel"
if (!(Test-Path "$folder\TCOData\$Channel\Session")) { throw 'Missing portable session' }
