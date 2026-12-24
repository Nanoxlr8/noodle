; Noodle is asked to close, and the task that keeps it alive stays quiet, while its files are replaced.
Var NoodleWasRunning
Var NoodleIsNew

!macro CLOSE_NOODLE
  StrCpy $R9 0
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --close' $R9
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  StrCpy $NoodleIsNew 1
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    StrCpy $NoodleIsNew 0
  ${EndIf}
  !insertmacro CLOSE_NOODLE
  StrCpy $NoodleWasRunning $R9
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Uninstalling took Noodle out of the programs that start with Windows, so a new installation puts it back even if there
  ; are settings from before. An update leaves the user's choice alone.
  ${If} $NoodleIsNew = 1
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --installed'
  ${EndIf}
  ${If} $NoodleWasRunning = 1
    Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --quiet installer'
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro CLOSE_NOODLE
  ${If} $UpdateMode <> 1
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --remove-task'
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    SetShellVarContext current
    ; The files of WebView2, which lets go of them a moment after Noodle has ended.
    ${For} $R9 1 20
      RMDir /r "$LOCALAPPDATA\${BUNDLEID}"
      ${IfNot} ${FileExists} "$LOCALAPPDATA\${BUNDLEID}\*.*"
        ${ExitFor}
      ${EndIf}
      Sleep 250
    ${Next}
    ; The user's settings and history go only if they ticked "Delete the application data".
    ${If} $DeleteAppDataCheckboxState = 1
      RMDir /r "$APPDATA\noodle"
    ${EndIf}
  ${EndIf}
!macroend
