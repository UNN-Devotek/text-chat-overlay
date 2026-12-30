$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$publisher = 'CN=Lance Strickland, O=Lance Strickland, L=Chattanooga, S=tn, C=US'
$base = 'https://github.com/UNN-Devotek/text-chat-overlay/releases'
$index = Invoke-RestMethod "$base/latest/download/index.json"
$file = @($index.files | Where-Object kind -eq 'windows-setup')
if ($index.version -notmatch '^\d+\.\d+\.\d+$' -or $file.Count -ne 1 -or
    $file[0].url -notlike "$base/download/*" -or $file[0].sha256 -notmatch '^[a-f0-9]{64}$') {
    throw 'Invalid release index.'
}
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Text Chat Overlay'
$arguments = '/S'
if (Test-Path -LiteralPath $key) {
    $installed = Get-ItemProperty -LiteralPath $key
    if ([version]$installed.DisplayVersion -ge [version]$index.version) {
        $question = "Installed: $($installed.DisplayVersion). Latest release: $($index.version). Install it again? [y/N]"
        if ([Console]::IsInputRedirected -or (Read-Host $question) -notmatch '^y(es)?$') { return }
    }
    # NSIS requires /D last and unquoted, including for paths with spaces.
    $arguments += ' /R /D=' + $installed.InstallLocation.Trim('"')
}
$setup = Join-Path ([IO.Path]::GetTempPath()) ("tco-" + [guid]::NewGuid() + ".exe")
try {
    Invoke-WebRequest -UseBasicParsing -Uri $file[0].url -OutFile $setup
    $signature = Get-AuthenticodeSignature -LiteralPath $setup
    if ((Get-Item -LiteralPath $setup).Length -ne $file[0].size -or
        (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash -ne $file[0].sha256 -or
        $signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -cne $publisher) {
        throw 'Setup verification failed.'
    }
    $result = Start-Process -FilePath $setup -ArgumentList $arguments -Wait -PassThru
    if ($result.ExitCode -ne 0) { throw "Setup failed ($($result.ExitCode))." }
} finally {
    if (Test-Path -LiteralPath $setup) { Remove-Item -LiteralPath $setup }
}
