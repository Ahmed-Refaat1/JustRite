Unicode true
Target amd64-unicode
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 16
Name "JustRite"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\JustRite"
BrandingText "JustRite 0.1.0"
VIProductVersion "0.1.0.0"
VIAddVersionKey /LANG=1033 "ProductName" "JustRite"
VIAddVersionKey /LANG=1033 "FileDescription" "JustRite desktop setup"
VIAddVersionKey /LANG=1033 "FileVersion" "0.1.0"
VIAddVersionKey /LANG=1033 "LegalCopyright" "JustRite contributors"

!include "MUI2.nsh"
!define MUI_ICON "justrite.ico"
!define MUI_UNICON "justrite.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Install JustRite"
!define MUI_WELCOMEPAGE_TEXT "Edit PDFs, convert documents and draw on whiteboards in your own Windows workspace.$\r$\n$\r$\nSetup adds JustRite to your desktop and Start menu. Files stay in your Windows profile when you update or uninstall the app.$\r$\n$\r$\nClose any running copy of JustRite before continuing."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\JustRite.exe"
!define MUI_FINISHPAGE_LINK "Get Microsoft WebView2 if it is missing on this PC"
!define MUI_FINISHPAGE_LINK_LOCATION "https://developer.microsoft.com/microsoft-edge/webview2/"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\JustRite"
!define APP "Software\Classes\Applications\JustRite.exe"

Section "JustRite"
    SetShellVarContext current
    SetRegView 64
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\JustRite"
    SetOutPath "$INSTDIR"
    File /r "${STAGE}/*"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\JustRite.lnk" "$INSTDIR\JustRite.exe"
    CreateShortcut "$DESKTOP\JustRite.lnk" "$INSTDIR\JustRite.exe"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "JustRite"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "0.1.0"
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
    WriteRegStr HKCU "${APP}\SupportedTypes" ".justrite" ""
    WriteRegStr HKCU "${APP}\SupportedTypes" ".excalidraw" ""
SectionEnd

Section "Uninstall"
    SetShellVarContext current
    SetRegView 64
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\JustRite"
    DeleteRegKey HKCU "${UNINSTALL}"
    DeleteRegKey HKCU "${APP}"
    Delete "$SMPROGRAMS\JustRite.lnk"
    Delete "$DESKTOP\JustRite.lnk"
    ; Remove only files in the build manifest. User documents live elsewhere.
    !include "${REMOVE_LIST}"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
SectionEnd
