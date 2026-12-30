; Up to version 0.1.1 the app was called Kobo Excel Builder. For Windows that is another app: it would stay,
; and after an update nothing would open the new one, because an update makes no shortcuts.
!define OLD_NAME "Kobo Excel Builder"
!define OLD_APP "Software\Microsoft\Windows\CurrentVersion\Uninstall\${OLD_NAME}"
!define AT_LOGIN "Software\Microsoft\Windows\CurrentVersion\Run"

!macro NSIS_HOOK_POSTINSTALL
  ReadRegStr $R0 SHCTX "${OLD_APP}" "UninstallString"
  ; It is in quotes.
  StrCpy $R0 $R0 -1 1
  ${GetParent} $R0 $R1
  ${If} $R0 != ""
  ${AndIf} $R1 != $INSTDIR
    ; The new shortcuts go where the old ones are.
    ${If} ${FileExists} "$SMPROGRAMS\${OLD_NAME}.lnk"
      CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    ${EndIf}
    ${If} ${FileExists} "$DESKTOP\${OLD_NAME}.lnk"
      CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      !insertmacro SetLnkAppUserModelId "$DESKTOP\${PRODUCTNAME}.lnk"
    ${EndIf}
    ; Removing the old app also takes it out of what starts at login. The new one looks for that when it
    ; starts for the first time (background.rs), so it is put back.
    ReadRegStr $R2 HKCU "${AT_LOGIN}" "${OLD_NAME}"
    ; /S asks nothing and keeps reports, settings and files. With _? it runs from its own folder, so that
    ; ExecWait can wait for it, but then it cannot delete itself.
    ExecWait '"$R0" /S _?=$R1'
    Delete "$R0"
    RMDir "$R1"
    ${If} $R2 != ""
      WriteRegStr HKCU "${AT_LOGIN}" "${OLD_NAME}" $R2
    ${EndIf}
  ${EndIf}
!macroend
