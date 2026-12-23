; The Windows installer (PLT-05). Built by scripts/package.sh, which passes
; VERSION, SOURCE (the folder to install) and OUTPUT.
Unicode true
!include MUI2.nsh
!include x64.nsh
!include WinVer.nsh

!define NAME "TwinFrame Studio"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\TwinFrameStudio"

Name "${NAME}"
OutFile "${OUTPUT}"
InstallDir "$PROGRAMFILES64\${NAME}"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${NAME} installer"
VIAddVersionKey "LegalCopyright" "GPL-2.0-or-later"

!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION StartApp
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "${NAME} needs 64-bit Windows 10 or later."
    Abort
  ${EndIf}
  SetRegView 64
FunctionEnd

Function un.onInit
  SetRegView 64
FunctionEnd

; Through Explorer, so that the app does not run as administrator.
Function StartApp
  Exec '"$WINDIR\explorer.exe" "$SMPROGRAMS\${NAME}.lnk"'
FunctionEnd

; Only the folders of the app, never the whole folder.
!macro RemoveFiles
  RMDir /r "$INSTDIR\bin"
  RMDir /r "$INSTDIR\data"
  RMDir /r "$INSTDIR\obs-plugins"
  RMDir /r "$INSTDIR\licences"
!macroend

Section
  SetShellVarContext all
  ; A file in use means that the app is open.
  ${If} ${FileExists} "$INSTDIR\bin\64bit\twinframe-studio.exe"
    retry:
    ClearErrors
    Delete "$INSTDIR\bin\64bit\twinframe-studio.exe"
    ${If} ${Errors}
      MessageBox MB_RETRYCANCEL "Close ${NAME} first." /SD IDCANCEL IDRETRY retry
      Abort "${NAME} is open."
    ${EndIf}
  ${EndIf}
  !insertmacro RemoveFiles
  SetOutPath "$INSTDIR"
  File /r "${SOURCE}\*"

  ${If} ${FileExists} "$INSTDIR\bin\64bit\vc_redist.x64.exe"
    DetailPrint "Installing the Microsoft Visual C++ runtime"
    ExecWait '"$INSTDIR\bin\64bit\vc_redist.x64.exe" /install /quiet /norestart'
    Delete "$INSTDIR\bin\64bit\vc_redist.x64.exe"
  ${EndIf}

  WriteUninstaller "$INSTDIR\uninstall.exe"
  SetOutPath "$INSTDIR\bin\64bit"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\bin\64bit\twinframe-studio.exe"
  WriteRegStr HKLM "${UNINSTALL}" "DisplayName" "${NAME}"
  WriteRegStr HKLM "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINSTALL}" "DisplayIcon" "$INSTDIR\bin\64bit\twinframe-studio.exe"
  WriteRegStr HKLM "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKLM "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTALL}" "NoRepair" 1
SectionEnd

; Scenes, settings and stream keys of the user stay.
Section "Uninstall"
  SetShellVarContext all
  !insertmacro RemoveFiles
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  DeleteRegKey HKLM "${UNINSTALL}"
SectionEnd
