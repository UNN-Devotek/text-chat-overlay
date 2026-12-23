param([string]$Executable, [string]$Product)
$ErrorActionPreference = 'Stop'
$folder = Split-Path -LiteralPath $Executable
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$Product"
# User files that outlive an earlier uninstall do not make the folder another product's.
if (!(Test-Path -LiteralPath $folder) -or !(Get-ChildItem -LiteralPath $folder -Filter *.exe -Force)) { exit 0 }
$installed = Get-ItemProperty -LiteralPath $key
$name = [IO.Path]::GetFileName($Executable)
if ($installed.InstallLocation.Trim('"') -ne $folder -or $installed.MainBinaryName -ne $name) {
    exit 1
}
if (!(Test-Path -LiteralPath $Executable)) { exit 0 }

# The tray intercepts WM_CLOSE. Request the same exit as Restart Manager.
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class OverlayExit {
    delegate bool Callback(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback callback, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint id);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
    public static void Request(uint target) {
        EnumWindows(delegate(IntPtr window, IntPtr data) {
            uint id;
            GetWindowThreadProcessId(window, out id);
            if (id == target) PostMessage(window, 0x16, (IntPtr)1, (IntPtr)1);
            return true;
        }, IntPtr.Zero);
    }
}
'@
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
foreach ($item in Get-CimInstance Win32_Process -Filter "Name='$name'") {
    if ($item.ExecutablePath -ne $Executable) { continue }
    $process = Get-Process -Id $item.ProcessId -ErrorAction SilentlyContinue
    if (!$process) { continue }
    if ($process.Path -ne $Executable -or (Invoke-CimMethod -InputObject $item -MethodName GetOwnerSid).Sid -ne $sid) { exit 1 }
    [OverlayExit]::Request($process.Id)
    if (!$process.WaitForExit(10000)) { exit 1 }
}
for ($attempt = 0; $attempt -lt 20; $attempt++) {
    try {
        [IO.File]::Open($Executable, 'Open', 'ReadWrite', 'None').Dispose()
        exit 0
    } catch [IO.IOException] { Start-Sleep -Milliseconds 250 }
}
exit 1
