; The installer for Windows, for one person and without the rights of an administrator.
; `cargo xtask package installer` gives VERSION, PROGRAM, ICON and OUTPUT.

Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define PRODUCT "Federated Guild"
!define PROGRAM_FILE "federated-guild.exe"
!define REMOVER_FILE "uninstall.exe"
; The folder of the data in %LOCALAPPDATA%, and the name of the key in the Credential Manager.
!define IDENTIFIER "org.opengrimoire.guild"
!define KEY_NAME "local database.${IDENTIFIER}"
; The kind of a key that a program stores for itself (CRED_TYPE_GENERIC), and the error of Windows for a key that is not there (ERROR_NOT_FOUND).
!define KEY_KIND 1
!define NO_SUCH_KEY 1168
!define MAKER "opengrimoire"
!define ADDRESS "https://github.com/opengrimoire/federated-guild"
; The same places as the installer of the earlier versions, so that this one replaces them.
!define PLACE_KEY "Software\${MAKER}\${PRODUCT}"
!define REMOVE_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCT}"
; The option of the uninstaller that also deletes the data when nobody can answer.
!define DATA_OPTION "/DATA"

Name "${PRODUCT}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\${PRODUCT}"
InstallDirRegKey HKCU "${PLACE_KEY}" ""
BrandingText "${PRODUCT} ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "FileDescription" "${PRODUCT}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Apache-2.0"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${PROGRAM_FILE}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; The installer takes the language of the system. The first language is the one for a system in another language.
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Spanish"

LangString IsOpen ${LANG_ENGLISH} "${PRODUCT} is open. Close it, then try again."
LangString IsOpen ${LANG_SPANISH} "${PRODUCT} está abierto. Ciérralo y vuelve a intentarlo."
LangString DeleteData ${LANG_ENGLISH} "Do you also want to delete the data of ${PRODUCT} on this computer?$\n$\nThe data has your groups, your studies, your results and the key of your organization. Without a copy of the data, nobody can get them back."
LangString DeleteData ${LANG_SPANISH} "¿Quieres eliminar también los datos de ${PRODUCT} en este equipo?$\n$\nLos datos tienen tus grupos, tus estudios, tus resultados y la clave de tu organización. Sin una copia de los datos, nadie puede recuperarlos."
LangString DataStays ${LANG_ENGLISH} "Some of the data of ${PRODUCT} is still on this computer, because Windows did not delete a file. Close every program that uses the folder, then delete it yourself:$\n$\n$LOCALAPPDATA\${IDENTIFIER}"
LangString DataStays ${LANG_SPANISH} "Parte de los datos de ${PRODUCT} sigue en este equipo, porque Windows no eliminó un archivo. Cierra los programas que usan la carpeta y elimínala tú:$\n$\n$LOCALAPPDATA\${IDENTIFIER}"
LangString KeyStays ${LANG_ENGLISH} "The data of ${PRODUCT} is deleted, but Windows did not delete its key. The key opens nothing now. You can delete it in the Credential Manager of Windows. Its name is:$\n$\n${KEY_NAME}"
LangString KeyStays ${LANG_SPANISH} "Los datos de ${PRODUCT} se eliminaron, pero Windows no eliminó su clave. La clave ya no abre nada. Puedes eliminarla en el Administrador de credenciales de Windows. Su nombre es:$\n$\n${KEY_NAME}"

; Stops while the program is open, because Windows does not replace or delete a file in use.
!macro WaitUntilClosed
  ${Do}
    ${IfNot} ${FileExists} "$INSTDIR\${PROGRAM_FILE}"
      ${Break}
    ${EndIf}
    ClearErrors
    FileOpen $0 "$INSTDIR\${PROGRAM_FILE}" a
    ${IfNot} ${Errors}
      FileClose $0
      ${Break}
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(IsOpen)" /SD IDCANCEL IDRETRY again
    Abort
    again:
  ${Loop}
!macroend

Section "Install"
  !insertmacro WaitUntilClosed
  SetOutPath "$INSTDIR"
  File "/oname=${PROGRAM_FILE}" "${PROGRAM}"
  WriteUninstaller "$INSTDIR\${REMOVER_FILE}"

  CreateShortcut "$SMPROGRAMS\${PRODUCT}.lnk" "$INSTDIR\${PROGRAM_FILE}"
  CreateShortcut "$DESKTOP\${PRODUCT}.lnk" "$INSTDIR\${PROGRAM_FILE}"

  WriteRegStr HKCU "${PLACE_KEY}" "" "$INSTDIR"
  WriteRegStr HKCU "${REMOVE_KEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${REMOVE_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${REMOVE_KEY}" "DisplayIcon" "$\"$INSTDIR\${PROGRAM_FILE}$\""
  WriteRegStr HKCU "${REMOVE_KEY}" "Publisher" "${MAKER}"
  WriteRegStr HKCU "${REMOVE_KEY}" "URLInfoAbout" "${ADDRESS}"
  WriteRegStr HKCU "${REMOVE_KEY}" "InstallLocation" "$\"$INSTDIR$\""
  WriteRegStr HKCU "${REMOVE_KEY}" "UninstallString" "$\"$INSTDIR\${REMOVER_FILE}$\""
  WriteRegStr HKCU "${REMOVE_KEY}" "QuietUninstallString" "$\"$INSTDIR\${REMOVER_FILE}$\" /S"
  WriteRegDWORD HKCU "${REMOVE_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${REMOVE_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${REMOVE_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "Uninstall"
  !insertmacro WaitUntilClosed
  Delete "$INSTDIR\${PROGRAM_FILE}"
  Delete "$INSTDIR\${REMOVER_FILE}"
  ; Only an empty folder goes away, so a file that a person put there stays.
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${PRODUCT}.lnk"
  Delete "$DESKTOP\${PRODUCT}.lnk"
  DeleteRegKey HKCU "${REMOVE_KEY}"
  DeleteRegKey HKCU "${PLACE_KEY}"
  DeleteRegKey /ifempty HKCU "Software\${MAKER}"

  ; The data stays unless the person says yes, or the command has the option.
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} "$0" "${DATA_OPTION}" $1
  ; The option has no value. A longer word that starts like it is another option.
  ${IfNot} ${Errors}
  ${AndIf} $1 == ""
    Goto delete
  ${EndIf}
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(DeleteData)" /SD IDNO IDYES delete
  Goto kept
  delete:
    RMDir /r "$LOCALAPPDATA\${IDENTIFIER}"
    ${If} ${FileExists} "$LOCALAPPDATA\${IDENTIFIER}\*.*"
      ; The key stays with the data, because the rest of the data may still need it.
      MessageBox MB_OK|MB_ICONEXCLAMATION "$(DataStays)" /SD IDOK
      SetErrorLevel 2
      Goto kept
    ${EndIf}
    ; The function of Windows that deletes a key of its Credential Manager. Its last error says why it failed.
    System::Call 'advapi32::CredDeleteW(w "${KEY_NAME}", i ${KEY_KIND}, i 0) i .r0 ?e'
    Pop $1
    ${If} $0 == 0
    ${AndIf} $1 != ${NO_SUCH_KEY}
      MessageBox MB_OK|MB_ICONEXCLAMATION "$(KeyStays)" /SD IDOK
      SetErrorLevel 2
    ${EndIf}
  kept:
SectionEnd
