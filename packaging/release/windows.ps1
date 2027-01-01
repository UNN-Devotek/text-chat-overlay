param(
    [ValidateSet('prod', 'dev')][string]$Channel = 'prod',
    [Parameter(Mandatory)][string]$Previous,
    [switch]$Unsigned
)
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
$portableProfile = "$profileRoot.portable"
$portableLog = "$portableProfile\logs\main.log"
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

$wanted = [ordered]@{ x = 120; y = 0; width = 640; height = 480 }

function Set-Profile($Root) {
    New-Item -Type Directory -Path $Root -Force | Out-Null
    @{ schemaVersion = 1; appearance = @{ themeId = 'amber' }; window = @{ bounds = $wanted } } |
        ConvertTo-Json -Depth 4 | Set-Content -LiteralPath "$Root\settings.json"
}

function Assert-Profile($Root, $Label) {
    $saved = Get-Content -Raw -LiteralPath "$Root\settings.json" | ConvertFrom-Json
    foreach ($side in $wanted.Keys) {
        if ($saved.window.bounds.$side -ne $wanted[$side]) { throw "${Label}: the update changed $side to $($saved.window.bounds.$side)" }
    }
    if ($saved.appearance.themeId -ne 'amber') { throw "${Label}: the update changed the theme" }
}

function Get-Ready($Log) {
    if (Test-Path $Log) { ([regex]::Matches((Get-Content -Raw -LiteralPath $Log), ' page ready ')).Count } else { 0 }
}

function Wait-Until($Condition, $Seconds, $Problem) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    while (!(& $Condition)) {
        if ((Get-Date) -gt $deadline) { throw $Problem }
        Start-Sleep -Milliseconds 500
    }
}

# Starts the old program, opens what the player opens for an update, and expects the new program with the same settings.
function Test-Update($Label, $Old, $Update, $New, $Hash, $Settings, $Log, $OldSettings = $Settings, $OldLog = $Log) {
    Set-Profile $OldSettings
    foreach ($path in @($OldLog, $Log) | Select-Object -Unique) {
        if (Test-Path $path) { Remove-Item -LiteralPath $path }
    }
    $running = Start-Process $Old -PassThru
    Wait-Until { (Get-Ready $OldLog) -eq 1 } 60 "${Label}: the old build did not start"
    Start-Process $Update
    $find = { Get-Process | Where-Object { $_.Path -eq $New -and $_.Id -ne $running.Id } }
    try {
        Wait-Until { $running.HasExited } 90 "${Label}: the old build kept running"
        $readyCount = if ($OldLog -eq $Log) { 2 } else { 1 }
        Wait-Until { (& $find) -and (Get-Ready $Log) -eq $readyCount } 90 "${Label}: the new build did not open"
        Start-Sleep 3
        if (@(& $find).Count -ne 1) { throw "${Label}: expected one running overlay" }
        if ((Get-FileHash -LiteralPath $New).Hash -ne $Hash) { throw "${Label}: the program is not the new one" }
        Assert-Profile $Settings $Label
        if ((Get-Content -Raw -LiteralPath $Log) -match ' ERROR |panic|fatal') { throw "${Label}: errors in $Log" }
    } finally {
        & $find | Stop-Process -Force -PassThru | Wait-Process
    }
    Write-Output "Verified update: $Label"
}

Assert-Package $setup
Assert-Package $portable
foreach ($path in $installed, $profileRoot, $portableProfile, $roaming, $legacy) {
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

# Task Manager stores an entry that the player turned off like this.
$approved = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
if (!(Test-Path $approved)) { New-Item $approved -Force | Out-Null }
Set-ItemProperty $approved $product ([byte[]](3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8)) -Type Binary
Test-Launch $app $profileRoot
if ((Get-ItemProperty $approved).$product[0] -ne 3) { throw 'The overlay turned its login entry on again' }
Remove-ItemProperty $approved $product

$hash = (Get-FileHash -LiteralPath $app).Hash
Test-Update 'this build, setup' $app $setup $app $hash $roaming "$profileRoot\logs\main.log"
if (!(Get-ItemProperty $startup).$product) { throw 'The update removed start at login' }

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
Test-Launch "$folder\overlay.exe" $portableProfile
if (!(Test-Path "$portableProfile\Session")) { throw 'Missing portable session' }
$text = [Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes($portable))
foreach ($part in 'NSIS, the program of the Windows setup', "$product for Windows, portable") {
    if (!$text.Contains($part)) { throw "The portable EXE lacks the document with: $part" }
}

$portableHash = (Get-FileHash -LiteralPath $portable).Hash
$downloads = (New-Item -Type Directory "$env:RUNNER_TEMP\portable-downloads").FullName
$newPortable = "$downloads\new.exe"
Copy-Item $portable $newPortable
# Make the disposable old copy distinct so the app treats this launch as an update.
$oldCopy = [IO.File]::Open("$folder\overlay.exe", [IO.FileMode]::Append)
try { $oldCopy.WriteByte(0) } finally { $oldCopy.Dispose() }
Test-Update 'this build, portable from another folder' "$folder\overlay.exe" $newPortable $newPortable $portableHash $portableProfile $portableLog
foreach ($release in Get-ChildItem -Directory -LiteralPath $Previous) {
    $folder = "$env:RUNNER_TEMP\$($release.Name)"
    Copy-Item -Recurse -LiteralPath $release.FullName $folder
    $oldSetup = (Get-ChildItem $folder -Filter '*Setup*.exe').FullName
    $oldPortable = (Get-ChildItem $folder -Filter '*Portable*.exe').FullName

    Invoke-Installer $oldSetup
    Test-Update "$($release.Name), setup" $app $setup $app $hash $roaming "$profileRoot\logs\main.log"
    if (!(Get-ItemProperty $startup).$product) { throw 'The update removed start at login' }
    Invoke-Installer $uninstaller

    Remove-Item -LiteralPath $portableProfile -Recurse
    $oldVersion = [version]$release.Name.Substring(1).Split('-')[0]
    $oldData = if ($oldVersion -lt [version]'1.0.1') { "$(Split-Path $oldPortable)\TCOData\$Channel" } else { $portableProfile }
    Test-Update "$($release.Name), portable from another folder" $oldPortable $newPortable $newPortable $portableHash $portableProfile $portableLog $oldData "$oldData\logs\main.log"
}
