; Noodle is asked to close, and the task that keeps it alive stays quiet, while its files are replaced.
Var NoodleWasRunning

!macro CLOSE_NOODLE
  StrCpy $R9 0
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --close' $R9
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro CLOSE_NOODLE
  StrCpy $NoodleWasRunning $R9
!macroend

!macro NSIS_HOOK_POSTINSTALL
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

; The settings and history are in %APPDATA%\noodle. "Delete the application data" must remove that folder as well.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    RMDir /r "$APPDATA\noodle"
  ${EndIf}
!macroend
