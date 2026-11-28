; Per-user NSIS installer for DP Days Counter 2.1.1.
; Swiss C dark: charcoal #322e28, cream #f6f3ec, dp mark, progress, live log.
; No taskkill / explorer.exe. Uninstall must not delete userData.

!ifndef APP_VERSION
  !define APP_VERSION "2.1.1"
!endif
!ifndef DIST_DIR
  !define DIST_DIR "../target/x86_64-pc-windows-gnu/release"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "../release/DP-Days-Counter-Setup-${APP_VERSION}.exe"
!endif

!define APP_NAME "DP Days Counter"
!define APP_PUBLISHER "DeLion Software"
!define APP_EXE "dp-days-counter.exe"
!define APP_REG "Software\DeLion\DP Days Counter"
!define CREAM F6F3EC
!define CHARCOAL 322e28
!define COLOR_CREAM 0x00ECF3F6
!define COLOR_CHARCOAL 0x00282E32

Name "${APP_NAME}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\DP Days Counter"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Unicode true
ShowInstDetails show
ShowUnInstDetails show
BrandingText "dp days counter  ${APP_VERSION}"

!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "WinMessages.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"

!define MUI_ICON "dp-mark-dark.ico"
!define MUI_UNICON "dp-mark-dark.ico"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "header.bmp"
!define MUI_HEADERIMAGE_UNBITMAP "header.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP "welcome.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "welcome.bmp"
!define MUI_BGCOLOR ${CHARCOAL}
!define MUI_TEXTCOLOR ${CREAM}
!define MUI_INSTFILESPAGE_COLORS "${CREAM} ${CHARCOAL}"
!define MUI_ABORTWARNING
!define MUI_CUSTOMFUNCTION_GUIINIT RecolorChrome
!define MUI_PAGE_CUSTOMFUNCTION_SHOW RecolorInner
!define MUI_DIRECTORYPAGE_TEXT_DESTINATION "Install folder (this user only)"
!define MUI_INSTFILESPAGE_FINISHHEADER_TEXT "Installed"
!define MUI_INSTFILESPAGE_FINISHHEADER_SUBTEXT "Journal files were not moved or deleted."
!define MUI_FINISHPAGE_NOAUTOCLOSE
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Open dp days counter"
!define MUI_FINISHPAGE_NOREBOOTSUPPORT

!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_CUSTOMFUNCTION_SHOW RecolorInner
!insertmacro MUI_PAGE_DIRECTORY
!define MUI_PAGE_CUSTOMFUNCTION_SHOW RecolorInstFiles
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_SHOW RecolorInner
!insertmacro MUI_PAGE_FINISH
!ifdef MUI_PAGE_CUSTOMFUNCTION_SHOW
  !undef MUI_PAGE_CUSTOMFUNCTION_SHOW
!endif
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function RecolorChrome
  SetCtlColors $HWNDPARENT ${CREAM} ${CHARCOAL}
FunctionEnd

Function RecolorInner
  SetCtlColors $HWNDPARENT ${CREAM} ${CHARCOAL}
  Push $0
  Push $1
  FindWindow $0 "#32770" "" $HWNDPARENT
  SetCtlColors $0 ${CREAM} ${CHARCOAL}
  ; Static labels, edit field, group boxes on directory / welcome / finish.
  ${For} $1 1000 1040
    GetDlgItem $0 $HWNDPARENT $1
    ${If} $0 != 0
      SetCtlColors $0 ${CREAM} ${CHARCOAL}
    ${EndIf}
  ${Next}
  FindWindow $0 "#32770" "" $HWNDPARENT
  ${For} $1 1000 1040
    GetDlgItem $R9 $0 $1
    ${If} $R9 != 0
      SetCtlColors $R9 ${CREAM} ${CHARCOAL}
    ${EndIf}
  ${Next}
  Pop $1
  Pop $0
FunctionEnd

Function RecolorInstFiles
  Call RecolorInner
  Push $0
  Push $1
  FindWindow $0 "#32770" "" $HWNDPARENT
  ; 1016 = details log, 1004 = progress bar, 1027 = status line
  GetDlgItem $1 $0 1016
  ${If} $1 != 0
    ShowWindow $1 ${SW_SHOW}
    SetCtlColors $1 ${CREAM} ${CHARCOAL}
  ${EndIf}
  GetDlgItem $1 $0 1027
  ${If} $1 != 0
    SetCtlColors $1 ${CREAM} ${CHARCOAL}
  ${EndIf}
  GetDlgItem $1 $0 1004
  ${If} $1 != 0
    SendMessage $1 ${PBM_SETBARCOLOR} 0 ${COLOR_CREAM}
    SendMessage $1 ${PBM_SETBKCOLOR} 0 ${COLOR_CHARCOAL}
  ${EndIf}
  Pop $1
  Pop $0
  SetDetailsView show
FunctionEnd

Section "Install"
  SetDetailsPrint both
  DetailPrint "dp days counter ${APP_VERSION}"
  DetailPrint "Per-user install. No administrator account."
  DetailPrint "Install folder: $INSTDIR"
  DetailPrint "Keeping existing journal files (dp_days.json, settings.json)."

  DetailPrint "Creating install folder..."
  CreateDirectory "$INSTDIR"
  SetOutPath "$INSTDIR"

  DetailPrint "Copying ${APP_EXE}..."
  File "${DIST_DIR}/${APP_EXE}"
  DetailPrint "Copying dp mark..."
  File /oname=dp-mark-dark.ico "dp-mark-dark.ico"

  DetailPrint "Creating Start Menu shortcut..."
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\dp-mark-dark.ico"
  DetailPrint "Creating Desktop shortcut..."
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\dp-mark-dark.ico"

  DetailPrint "Writing uninstaller (userData is not removed)..."
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "${APP_REG}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DPDaysCounter" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DPDaysCounter" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DPDaysCounter" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DPDaysCounter" "DisplayIcon" "$INSTDIR\dp-mark-dark.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DPDaysCounter" "UninstallString" "$INSTDIR\Uninstall.exe"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DPDaysCounter" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DPDaysCounter" "NoRepair" 1

  DetailPrint "Done. You can open the app from the last page."
SectionEnd

Section "Uninstall"
  SetDetailsPrint both
  DetailPrint "Removing program files from $INSTDIR"
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\dp-mark-dark.ico"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DetailPrint "Removing shortcuts"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DPDaysCounter"
  DeleteRegKey HKCU "${APP_REG}"
  DetailPrint "Left %APPDATA%\dp-days-counter in place (dp_days.json, settings.json)."
SectionEnd
