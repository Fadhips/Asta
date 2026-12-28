Unicode true
!include "x64.nsh"
!include "LogicLib.nsh"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\AstaBrowser"
!define WEBVIEW "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
Name "Asta"
OutFile "../dist/Asta-${VERSION}-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Asta"
RequestExecutionLevel user
Icon "../assets/asta.ico"
UninstallIcon "../assets/asta.ico"
SetCompressor /SOLID lzma
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Asta memerlukan Windows 64-bit."
    Abort
  ${EndIf}
  SetRegView 32
  ReadRegStr $0 HKLM "${WEBVIEW}" "pv"
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    ReadRegStr $0 HKCU "${WEBVIEW}" "pv"
  ${EndIf}
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    MessageBox MB_YESNO "Asta membutuhkan WebView2 Runtime. Buka halaman Microsoft untuk memasangnya, lalu jalankan kembali installer Asta?" /SD IDNO IDNO cancel
    ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/"
    cancel:
    Abort
  ${EndIf}
FunctionEnd

Section "Asta"
  SetOutPath "$INSTDIR"
!ifdef MSVC
  File "../target/release/asta.exe"
!else
  File "../target/x86_64-pc-windows-gnu/release/asta.exe"
  File "../target/x86_64-pc-windows-gnu/release/WebView2Loader.dll"
!endif
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Asta.lnk" "$INSTDIR\asta.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "Asta"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\asta.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\asta.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\Uninstall.exe"
  Delete "$SMPROGRAMS\Asta.lnk"
  DeleteRegKey HKCU "${UNINSTALL}"
  RMDir "$INSTDIR"
SectionEnd
