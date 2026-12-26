; The Windows installer (PLT-05). Built by scripts/package.sh, which passes
; VERSION, PUBLISHER, ARCH (x64 or arm64), SOURCE (the folder to install) and
; OUTPUT. SIGN is the command that signs a file, if there is a certificate. Files
; are named from the folder of the repository.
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
BrandingText "${NAME} ${VERSION}, ${PUBLISHER}"
!ifdef SIGN
  !uninstfinalize '${SIGN} "%1"' = 0
!endif
!define MUI_ICON "packaging/icon.ico"
!define MUI_UNICON "packaging/icon.ico"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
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
!if "${ARCH}" == "arm64"
  ${IfNot} ${IsNativeARM64}
    MessageBox MB_ICONSTOP "This installer is for computers with an ARM processor. Download the one for x64."
    Abort
  ${EndIf}
!else
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "${NAME} needs 64-bit Windows 10 or later."
    Abort
  ${EndIf}
!endif
  SetRegView 64
FunctionEnd

Function un.onInit
  SetRegView 64
FunctionEnd

; Through Explorer, so that the app does not run as administrator.
Function StartApp
  Exec '"$WINDIR\explorer.exe" "$SMPROGRAMS\${NAME}.lnk"'
FunctionEnd

; The virtual camera of OBS (VID-06), for programs with 32 and with 64 bits. An
; installed OBS keeps its own, which works for both apps.
!define CAMERA "CLSID\{A3FCE0F5-3493-419F-958A-ABA1250EC20B}\InprocServer32"
!define CAMERA_FILE "$INSTDIR\core\win-dshow\data\obs-virtualcam-module"
!if "${ARCH}" == "arm64"
  !define NATIVE "-arm64"
!else
  !define NATIVE "64"
!endif

!macro RegisterCamera BITS FILE TOOL
  SetRegView ${BITS}
  ReadRegStr $0 HKCR "${CAMERA}" ""
  ${If} $0 == ""
  ${OrIfNot} ${FileExists} "$0"
    ExecWait '"$WINDIR\${TOOL}\regsvr32.exe" /s "${CAMERA_FILE}${FILE}.dll"'
  ${EndIf}
  SetRegView 64
!macroend

!macro UnregisterCamera BITS FILE TOOL
  SetRegView ${BITS}
  ReadRegStr $0 HKCR "${CAMERA}" ""
  ${If} $0 == "${CAMERA_FILE}${FILE}.dll"
    ExecWait '"$WINDIR\${TOOL}\regsvr32.exe" /s /u "$0"'
  ${EndIf}
  SetRegView 64
!macroend

; A program that shows the camera keeps its file open.
!macro RemoveCamera FILE
  ${Do}
    ClearErrors
    ${If} ${FileExists} "${CAMERA_FILE}${FILE}.dll"
      Delete "${CAMERA_FILE}${FILE}.dll"
    ${EndIf}
    ${IfNot} ${Errors}
      ${ExitDo}
    ${EndIf}
    MessageBox MB_RETRYCANCEL "Another program uses the virtual camera. Close programs for video calls, and your browser." /SD IDCANCEL IDRETRY +2
      Abort "The virtual camera is in use."
  ${Loop}
!macroend

; Only the folders of the app, never the whole folder.
!macro RemoveFiles
  RMDir /r "$INSTDIR\bin"
  RMDir /r "$INSTDIR\data"
  RMDir /r "$INSTDIR\core"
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
  !insertmacro RemoveCamera 32
  !insertmacro RemoveCamera ${NATIVE}
  !insertmacro RemoveFiles
  SetOutPath "$INSTDIR"
  File /r "${SOURCE}\*"

  ${If} ${FileExists} "$INSTDIR\bin\64bit\vc_redist.${ARCH}.exe"
    DetailPrint "Installing the Microsoft Visual C++ runtime"
    ExecWait '"$INSTDIR\bin\64bit\vc_redist.${ARCH}.exe" /install /quiet /norestart'
    Delete "$INSTDIR\bin\64bit\vc_redist.${ARCH}.exe"
  ${EndIf}

  !insertmacro RegisterCamera 32 32 SysWOW64
  !insertmacro RegisterCamera 64 ${NATIVE} sysnative

  WriteUninstaller "$INSTDIR\uninstall.exe"
  SetOutPath "$INSTDIR\bin\64bit"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\bin\64bit\twinframe-studio.exe"
  WriteRegStr HKLM "${UNINSTALL}" "DisplayName" "${NAME}"
  WriteRegStr HKLM "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINSTALL}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "${UNINSTALL}" "URLInfoAbout" "https://github.com/dupadhyay3/twinframe-studio"
  WriteRegStr HKLM "${UNINSTALL}" "DisplayIcon" "$INSTDIR\bin\64bit\twinframe-studio.exe"
  WriteRegStr HKLM "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKLM "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTALL}" "NoRepair" 1
SectionEnd

; Scenes, settings and stream keys of the user stay.
Section "Uninstall"
  SetShellVarContext all
  !insertmacro UnregisterCamera 32 32 SysWOW64
  !insertmacro UnregisterCamera 64 ${NATIVE} sysnative
  !insertmacro RemoveCamera 32
  !insertmacro RemoveCamera ${NATIVE}
  !insertmacro RemoveFiles
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  DeleteRegKey HKLM "${UNINSTALL}"
SectionEnd
