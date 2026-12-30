!define TCO_HOOK_DIR "${__FILEDIR__}"
!define MUI_CUSTOMFUNCTION_GUIINIT TcoUpdate

; The template would ask whether to uninstall first, which can delete the settings.
; It has no hook before its pages, so the setup starts itself again in the update mode.
Function TcoUpdate
  ${GetOptions} $CMDLINE "/UPDATE" $0
  ${If} ${Errors}
  ${AndIf} ${FileExists} "$INSTDIR\uninstall.exe"
    Exec '"$EXEPATH" /P /UPDATE /R'
    Quit
  ${EndIf}
FunctionEnd

!macro TcoRelease
  InitPluginsDir
  File "/oname=$PLUGINSDIR\release.ps1" "${TCO_HOOK_DIR}\release.ps1"
  tco_retry:
  ; A 32-bit PowerShell cannot read the path of a 64-bit process.
  StrCpy $0 "$SYSDIR"
  IfFileExists "$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe" 0 +2
  StrCpy $0 "$WINDIR\Sysnative"
  nsExec::Exec '"$0\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\release.ps1" "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"'
  Pop $0
  StrCmp $0 0 tco_ready
  IfSilent tco_abort
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Choose an empty folder or the registered ${PRODUCTNAME} folder. Close the installed overlay from the tray and retry." IDRETRY tco_retry
  tco_abort:
  SetErrorLevel 1
  Abort
  tco_ready:
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro TcoRelease
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro TcoRelease
!macroend
