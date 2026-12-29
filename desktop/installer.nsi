Unicode true
Target amd64-unicode
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 16
Name "JustRite"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\JustRite"
InstallDirRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\JustRite" "InstallLocation"
BrandingText "JustRite 0.5.0"
VIProductVersion "0.5.0.0"
VIAddVersionKey /LANG=1033 "ProductName" "JustRite"
VIAddVersionKey /LANG=1033 "FileDescription" "JustRite desktop setup"
VIAddVersionKey /LANG=1033 "FileVersion" "0.5.0"
VIAddVersionKey /LANG=1033 "LegalCopyright" "JustRite contributors"

!include "MUI2.nsh"
!define MUI_ICON "justrite.ico"
!define MUI_UNICON "justrite.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Install JustRite"
!define MUI_WELCOMEPAGE_TEXT "Draw diagrams, edit PDFs and present PowerPoint slides.$\r$\n$\r$\nChoose the install folder on the next screen. Setup creates desktop and Start menu shortcuts. Files stay in your Windows profile when you update or uninstall the app.$\r$\n$\r$\nClose any running copy of JustRite before continuing."
!insertmacro MUI_PAGE_WELCOME
!define MUI_DIRECTORYPAGE_TEXT_TOP "Choose a folder for JustRite. You can browse to another drive. Choose a location your Windows account can write to. Your projects stay in your Windows profile."
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\JustRite.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\JustRite"
!define APP "Software\Classes\Applications\JustRite.exe"

Section "JustRite"
    SetShellVarContext current
    SetRegView 64
    SetOutPath "$INSTDIR"
    File /r "${STAGE}/*"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\JustRite.lnk" "$INSTDIR\JustRite.exe"
    CreateShortcut "$DESKTOP\JustRite.lnk" "$INSTDIR\JustRite.exe"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "JustRite"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "0.5.0"
    WriteRegStr HKCU "${UNINSTALL}" "Publisher" "JustRite"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\JustRite.exe"
    WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
    WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" ${SIZEKB}
    WriteRegStr HKCU "${APP}" "FriendlyAppName" "JustRite"
    WriteRegStr HKCU "${APP}\shell\open\command" "" '"$INSTDIR\JustRite.exe" "%1"'
    WriteRegStr HKCU "${APP}\SupportedTypes" ".pdf" ""
    WriteRegStr HKCU "${APP}\SupportedTypes" ".pptx" ""
    WriteRegStr HKCU "${APP}\SupportedTypes" ".justrite" ""
    WriteRegStr HKCU "${APP}\SupportedTypes" ".excalidraw" ""
SectionEnd

Section "Uninstall"
    SetShellVarContext current
    SetRegView 64
    ReadRegStr $0 HKCU "${UNINSTALL}" "InstallLocation"
    StrCmp $0 "$INSTDIR" 0 files
    DeleteRegKey HKCU "${UNINSTALL}"
    DeleteRegKey HKCU "${APP}"
    Delete "$SMPROGRAMS\JustRite.lnk"
    Delete "$DESKTOP\JustRite.lnk"
    files:
    ; Remove only files in the build manifest. User documents live elsewhere.
    !include "${REMOVE_LIST}"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
SectionEnd
