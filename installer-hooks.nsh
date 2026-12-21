; Mise à jour en un double-clic : si l'app est déjà installée, l'installateur la
; remplace sur place (réglages et composants conservés) puis la relance.
Var AutoUpdate

; Développé après la déclaration des variables de Tauri et avant MUI_LANGUAGE.
!macro NSIS_HOOK_PREFINISHPAGE
  !define MUI_CUSTOMFUNCTION_GUIINIT DetectExistingInstall
  Function DetectExistingInstall
    ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
      StrCpy $AutoUpdate 1
      StrCpy $PassiveMode 1
      StrCpy $UpdateMode 1
    ${EndIf}
  FunctionEnd
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $AutoUpdate = 1
    nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
  ${EndIf}
!macroend
