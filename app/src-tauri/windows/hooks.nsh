; SPDX-License-Identifier: GPL-3.0-or-later
; Mirra by T7SEN (https://github.com/T7SEN). Attribution term: see NOTICE.

; The uninstaller's "delete app data" box clears only the bundle id folders, which Mirra does
; not use, so the data root goes here. An update runs the uninstaller too, and must keep it.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    RMDir /r "$LOCALAPPDATA\Mirra\data"
    ; Not recursive: the program folder goes only once nothing else is left in it.
    RMDir "$LOCALAPPDATA\Mirra"
  ${EndIf}
!macroend
