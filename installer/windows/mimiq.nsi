; Mimiq's installer, for the current user only: no administrator rights. Built by build.ps1, which
; defines VERSION, EXE (the app built), OUT (the installer to write) and, for the installer to suit ARM
; PCs too, EXE_ARM64 (the app built for them).
;
; Silent (/S), it is the app updating itself: Mimiq goes on running, and launches the new version
; when it is ready. The names of the files are also in crates/platform/src/windows/install.rs.

Unicode true
ManifestDPIAware true
ManifestSupportedOS Win10
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include LogicLib.nsh
!include FileFunc.nsh
!include x64.nsh

; Another name keeps everything apart, to try the installer next to a real Mimiq.
!ifndef NAME
  !define NAME "Mimiq"
!endif
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define ICON "..\..\assets\app\mimiq.ico"

Name "${NAME}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
; Where it already is, if it is.
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
Icon "${ICON}"
UninstallIcon "${ICON}"
BrandingText " "
ShowInstDetails nevershow
ShowUninstDetails nevershow
AutoCloseWindow true

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${NAME} Setup"
VIAddVersionKey "LegalCopyright" "AGPL-3.0-only"

; Writes the app made for this PC. An ARM one would run the other too, but slower.
!macro WriteApp FILE
  !ifdef EXE_ARM64
    ${If} ${IsNativeARM64}
      ClearErrors
      File "/oname=${FILE}" "${EXE_ARM64}"
    ${Else}
      ClearErrors
      File "/oname=${FILE}" "${EXE}"
    ${EndIf}
  !else
    ClearErrors
    File "/oname=${FILE}" "${EXE}"
  !endif
!macroend

; Only seen if Mimiq's own window could not open.
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

; The window is Mimiq's (crates/views/src/setup.rs). It installs with this same file, silent.
Function .onInit
  ${If} ${Silent}
    Return
  ${EndIf}
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  !insertmacro WriteApp "mimiq.exe"
  ; A folder something runs from can't be deleted.
  SetOutPath "$TEMP"
  ClearErrors
  ExecWait '"$PLUGINSDIR\mimiq.exe" --setup "$EXEPATH"' $0
  ${IfNot} ${Errors}
  ${AndIf} $0 == 0
    Quit
  ${EndIf}
FunctionEnd

Function Fail
  SetErrorLevel 2
  MessageBox MB_OK|MB_ICONSTOP "${NAME} could not be installed in $INSTDIR." /SD IDOK
  Quit
FunctionEnd

Section
  SetOutPath "$INSTDIR"

  ; Whole and next to the old one first: whatever fails, a version that works is left.
  SetOverwrite try
  !insertmacro WriteApp "mimiq.new.exe"
  ${If} ${Errors}
    Delete "mimiq.new.exe"
    Call Fail
  ${EndIf}

  ; An app that runs can't be deleted, but it can be renamed.
  Delete "mimiq.old.exe"
  ${If} ${FileExists} "mimiq.exe"
    ClearErrors
    Rename "mimiq.exe" "mimiq.old.exe"
    ${If} ${Errors}
      Delete "mimiq.new.exe"
      Call Fail
    ${EndIf}
  ${EndIf}
  ClearErrors
  Rename "mimiq.new.exe" "mimiq.exe"
  ${If} ${Errors}
    Rename "mimiq.old.exe" "mimiq.exe"
    Delete "mimiq.new.exe"
    Call Fail
  ${EndIf}
  ; Still there when it runs: the new version deletes it.
  Delete "mimiq.old.exe"

  WriteUninstaller "uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\mimiq.exe"

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\mimiq.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "https://github.com/meetmimiq/mimiq"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/M=mimiq.exe /S=0K /G=0" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0
SectionEnd

Function .onInstSuccess
  ${IfNot} ${Silent}
    ; It takes the place of the one that runs, if any.
    Exec '"$INSTDIR\mimiq.exe" --replace'
  ${EndIf}
FunctionEnd

; The same window, asking whether to leave. It uninstalls with this same file, silent.
Function un.onInit
  ${If} ${Silent}
    Return
  ${EndIf}
  InitPluginsDir
  SetOutPath "$TEMP"
  ; From a copy: an app that runs can't be deleted.
  ClearErrors
  CopyFiles /SILENT "$INSTDIR\mimiq.exe" "$PLUGINSDIR\mimiq.exe"
  ${If} ${Errors}
    Return
  ${EndIf}
  ExecWait '"$PLUGINSDIR\mimiq.exe" --uninstall "$INSTDIR" "$EXEPATH"' $0
  ${IfNot} ${Errors}
  ${AndIf} $0 == 0
    Quit
  ${EndIf}
FunctionEnd

Function un.Fail
  SetErrorLevel 2
  MessageBox MB_OK|MB_ICONSTOP "${NAME} could not be uninstalled. Try again in a moment." /SD IDOK
  Quit
FunctionEnd

Section "Uninstall"
  ; Whether to delete what was copied: only if asked, never by default.
  StrCpy $1 "keep"
  ${If} ${Silent}
    ${GetParameters} $0
    ClearErrors
    ${GetOptions} $0 "/CLIPS" $2
    ${IfNot} ${Errors}
      StrCpy $1 "delete"
    ${EndIf}
  ${Else}
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 \
      "Also delete everything you copied, your collections and your settings? This can't be undone." \
      IDNO +2
      StrCpy $1 "delete"
  ${EndIf}

  ExecWait '"$INSTDIR\mimiq.exe" --quit'
  ; Windows may hold the file a moment longer than the app.
  ${For} $0 1 20
    ClearErrors
    Delete "$INSTDIR\mimiq.exe"
    ${IfNot} ${Errors}
      ${Break}
    ${EndIf}
    Sleep 100
  ${Next}
  ; Still in Windows' list of apps, to try again from there.
  ${If} ${FileExists} "$INSTDIR\mimiq.exe"
    Call un.Fail
  ${EndIf}
  ${If} $1 == "delete"
    RMDir /r "$APPDATA\${NAME}"
    ${If} ${FileExists} "$APPDATA\${NAME}\*.*"
      Call un.Fail
    ${EndIf}
  ${EndIf}

  Delete "$INSTDIR\mimiq.old.exe"
  Delete "$INSTDIR\mimiq.new.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"

  ; Its launch at startup, unless another copy of the app set it.
  ReadRegStr $0 HKCU "${RUN_KEY}" "${NAME}"
  ${If} $0 == '"$INSTDIR\mimiq.exe"'
    DeleteRegValue HKCU "${RUN_KEY}" "${NAME}"
  ${EndIf}
SectionEnd
