; Swach 2 (Electron) was installed by Squirrel into the same folder, with the
; same Apps entry and Start menu shortcut, so it is removed first. Its data in
; %APPDATA%\Swach is kept, so reinstalling Swach 2 still lets someone export.
!macro NSIS_HOOK_PREINSTALL
  ${If} ${FileExists} "$LOCALAPPDATA\Swach\Update.exe"
    ${IfNot} ${Silent}
    ${AndIf} $PassiveMode <> 1
      MessageBox MB_OKCANCEL|MB_ICONINFORMATION "Swach 3 replaces Swach 2, which is installed on this computer.$\r$\n$\r$\nSwach 3 does not bring your colors over by itself. To keep them, choose Cancel, export them from Swach 2 in Settings > Data, then run this installer again and import the file in Swach 3." IDOK +2
      Quit
    ${EndIf}
    ExecWait '"$LOCALAPPDATA\Swach\Update.exe" --uninstall -s'
    ; Squirrel can't delete its own Update.exe, and leaves it and the app
    ; folder for a later run that never comes.
    Sleep 2000
    RMDir /r "$LOCALAPPDATA\Swach"
    SetOutPath $INSTDIR
  ${EndIf}
!macroend
