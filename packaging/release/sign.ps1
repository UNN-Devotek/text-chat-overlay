param([Parameter(Mandatory)][string]$Path)
$ErrorActionPreference = 'Stop'
$tool = "$env:RUNNER_TEMP\microsoft.windows.sdk.buildtools\bin\10.0.26100.0\x64\signtool.exe"
$dlib = "$env:RUNNER_TEMP\microsoft.artifactsigning.client\bin\x64\Azure.CodeSigning.Dlib.dll"
& $tool sign /fd SHA256 /tr $env:SIGNING_TIMESTAMP_URL /td SHA256 /dlib $dlib /dmdf "$env:RUNNER_TEMP\signing.json" $Path
if ($LASTEXITCODE -ne 0) { throw "Signing failed for $Path" }
