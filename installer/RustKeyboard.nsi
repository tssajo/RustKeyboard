; Build: cargo build --release && makensis installer/RustKeyboard.nsi
; Output: target/RustKeyboard-<version>-setup.exe

Unicode true
SetCompressor /SOLID lzma
ManifestDPIAware true
; Runs as the current user, so settings and the Run entry are the right ones.
; Only the machine-wide part is elevated, maybe as another account: it calls itself with /ELEVATED.
RequestExecutionLevel user

!include "MUI2.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"
!include "WinMessages.nsh"

!define NAME "RustKeyboard"
!define EXE "${NAME}.exe"
!define BUILT_EXE "..\target\release\${EXE}"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"

; The version comes from Cargo.toml through the exe.
!getdllversion "${BUILT_EXE}" V
!define VERSION "${V1}.${V2}.${V3}"

Name "${NAME}"
OutFile "..\target\${NAME}-${VERSION}-setup.exe"
InstallDir "$PROGRAMFILES64\${NAME}"
BrandingText "${NAME} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${NAME} installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 Zoltan Frombach, MIT License"

Var Elevated

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro Init
  SetRegView 64
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/ELEVATED" $1
  ${IfNot} ${Errors}
    StrCpy $Elevated 1
    SetShellVarContext all
  ${EndIf}
!macroend

; Closes the running program and waits until its file is free.
!macro CloseProgram
  FindWindow $0 "${NAME}"
  ${If} $0 <> 0
    DetailPrint "Closing ${NAME}..."
    SendMessage $0 ${WM_CLOSE} 0 0 /TIMEOUT=5000
  ${EndIf}
  ${If} ${FileExists} "$INSTDIR\${EXE}"
    StrCpy $1 0
    ${Do}
      ClearErrors
      FileOpen $0 "$INSTDIR\${EXE}" a
      ${IfNot} ${Errors}
        FileClose $0
        ${ExitDo}
      ${EndIf}
      IntOp $1 $1 + 1
      ${If} $1 > 20
        MessageBox MB_OK|MB_ICONSTOP "${NAME} is still running. Close it and try again."
        Abort
      ${EndIf}
      Sleep 250
    ${Loop}
  ${EndIf}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "${NAME} needs 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  !insertmacro Init
FunctionEnd

; Machine-wide part, elevated.
Function InstallFiles
  ; Written again at the end. Missing means failed.
  DeleteRegValue HKLM "${UNINSTALL_KEY}" "DisplayVersion"
  !insertmacro CloseProgram
  SetOutPath "$INSTDIR"
  ClearErrors
  File "${BUILT_EXE}"
  ${If} ${Errors}
    Abort
  ${EndIf}
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}"

  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "Publisher" "Zoltan Frombach"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD HKLM "${UNINSTALL_KEY}" "EstimatedSize" $0
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
FunctionEnd

Section
  ${If} $Elevated == 1
    Call InstallFiles
    Return
  ${EndIf}
  DetailPrint "Installing to $INSTDIR..."
  ClearErrors
  ExecShellWait "runas" "$EXEPATH" "/S /ELEVATED"
  ${IfNot} ${Errors}
    ReadRegStr $0 HKLM "${UNINSTALL_KEY}" "DisplayVersion"
  ${EndIf}
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONSTOP "${NAME} was not installed." /SD IDOK
    Abort
  ${EndIf}
SectionEnd

Function un.onInit
  !insertmacro Init
  ; Leave the install folder, or it cannot be deleted.
  SetOutPath "$WINDIR"
FunctionEnd

; Deletes a registry value of all signed-in users.
!macro DeleteUserValue KEY VALUE
  StrCpy $0 0
  ${Do}
    EnumRegKey $1 HKU "" $0
    ${If} $1 == ""
      ${ExitDo}
    ${EndIf}
    DeleteRegValue HKU "$1\${KEY}" "${VALUE}"
    IntOp $0 $0 + 1
  ${Loop}
!macroend

; Elevated. Windows may start the whole uninstaller as another account, so HKCU is not enough.
Function un.RemoveFiles
  !insertmacro CloseProgram
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  DeleteRegKey HKLM "${UNINSTALL_KEY}"
  !insertmacro DeleteUserValue "${RUN_KEY}" "${NAME}"
FunctionEnd

Section "Uninstall"
  ${If} $Elevated == 1
    Call un.RemoveFiles
    Return
  ${EndIf}
  ClearErrors
  ExecShellWait "runas" "$INSTDIR\uninstall.exe" "/S /ELEVATED"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONSTOP "${NAME} was not uninstalled." /SD IDOK
    Abort
  ${EndIf}
  ; The elevated uninstaller continues in a copy, so wait for the result.
  StrCpy $1 0
  ${While} ${FileExists} "$INSTDIR\${EXE}"
    IntOp $1 $1 + 1
    ${If} $1 > 60
      MessageBox MB_OK|MB_ICONSTOP "${NAME} was not uninstalled." /SD IDOK
      Abort
    ${EndIf}
    Sleep 250
  ${EndWhile}

  ; Not found if Windows started this as another account. The file is then kept.
  ${If} ${FileExists} "$LOCALAPPDATA\${NAME}\config.txt"
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Also delete the saved keyboard settings?" /SD IDNO IDNO keep
    Delete "$LOCALAPPDATA\${NAME}\config.txt"
    RMDir "$LOCALAPPDATA\${NAME}"
    keep:
  ${EndIf}
SectionEnd
