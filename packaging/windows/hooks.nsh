!define MUI_CUSTOMFUNCTION_GUIINIT TcoUpdate
VIAddVersionKey "CompanyName" "Devotek"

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

; Quits the installed overlay and waits until its file is free. The tray intercepts WM_CLOSE, so this sends
; the end of the session, as Restart Manager does. That saves the settings. Restart Manager itself would
; also end other programs that read the file.
!macro TcoRelease
  tco_retry:
  ; User files that outlive an earlier uninstall do not make the folder another product's.
  IfFileExists "$INSTDIR\*.exe" 0 tco_ready
  ReadRegStr $1 HKCU "${UNINSTKEY}" "InstallLocation"
  ReadRegStr $2 HKCU "${UNINSTKEY}" "MainBinaryName"
  ${If} $1 != '"$INSTDIR"'
  ${OrIf} $2 != "${MAINBINARYNAME}.exe"
    Goto tco_refused
  ${EndIf}
  IfFileExists "$INSTDIR\${MAINBINARYNAME}.exe" 0 tco_ready

  ${For} $1 0 80
    ClearErrors
    FileOpen $2 "$INSTDIR\${MAINBINARYNAME}.exe" a
    ${IfNot} ${Errors}
      FileClose $2
      Goto tco_ready
    ${EndIf}
    ${If} $1 = 0
      ; The window of the single-instance plugin carries the identifier of this product.
      FindWindow $2 "${BUNDLEID}-sic"
      ${If} $2 <> 0
        System::Call 'user32::GetWindowThreadProcessId(p r2, *i .r3)'
        StrCpy $2 0
        ${Do}
          FindWindow $2 "Tao Thread Event Target" "" 0 $2
          ${If} $2 = 0
            ${Break}
          ${EndIf}
          System::Call 'user32::GetWindowThreadProcessId(p r2, *i .r4)'
          ${If} $4 = $3
            System::Call 'user32::PostMessage(p r2, i 0x16, p 1, p 1)'
          ${EndIf}
        ${Loop}
      ${EndIf}
    ${EndIf}
    Sleep 250
  ${Next}
  tco_refused:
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
