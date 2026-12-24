; NSIS installer for Heion.
;
; Built by scripts/package-windows.ps1, which passes VERSION, ARCH, STAGE and
; OUTFILE in. NSIS 3.10 is preinstalled on both GitHub Windows runner images,
; so there is nothing to fetch.
;
; This is a PER-USER install: into %LOCALAPPDATA%\Programs\Heion, registered
; under HKCU, with RequestExecutionLevel user. That is deliberate. The build is
; unsigned, and asking an unsigned installer for administrator rights is the
; combination Windows objects to most loudly — and there is nothing in Heion
; that needs to be outside the user's own profile.

Unicode true
ManifestDPIAware true

!ifndef VERSION
  !error "pass /DVERSION=x.y.z"
!endif
!ifndef STAGE
  !error "pass /DSTAGE=<staging directory>"
!endif
!ifndef FILE_LIST
  !error "pass /DFILE_LIST=<package file manifest>"
!endif
!ifndef ARCH
  !define ARCH "x64"
!endif
!ifndef OUTFILE
  !define OUTFILE "Heion-${VERSION}-windows-${ARCH}-setup.exe"
!endif

!define APPNAME    "Heion"
!define PUBLISHER  "Goddv"
!define HOMEPAGE   "https://github.com/Goddv/Heion"
!define REGKEY     "Software\Microsoft\Windows\CurrentVersion\Uninstall\Heion"

Name "${APPNAME} ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\Heion"
InstallDirRegKey HKCU "Software\Heion" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

; Exactly four numeric parts, which VERSION may not be: 0.2.6.1 already
; has four, 0.2.6 needs a fourth. The packaging script works it out.
!ifndef FILEVERSION
  !define FILEVERSION "${VERSION}.0"
!endif
VIProductVersion "${FILEVERSION}"
VIAddVersionKey "ProductName"     "${APPNAME}"
VIAddVersionKey "FileDescription" "Heion installer"
VIAddVersionKey "FileVersion"     "${VERSION}"
VIAddVersionKey "ProductVersion"  "${VERSION}"
VIAddVersionKey "CompanyName"     "${PUBLISHER}"
VIAddVersionKey "LegalCopyright"  "Mozilla Public License 2.0"

; With a real certificate, package-windows.ps1 passes signtool, the
; certificate's thumbprint and a timestamp server: makensis then signs the
; uninstaller as it writes it into the installer, and the installer last.
!ifdef SIGN_THUMBPRINT
  !define SIGNCMD '"${SIGNTOOL}" sign /fd SHA256 /s My /sha1 ${SIGN_THUMBPRINT} /tr ${SIGN_TIMESTAMP} /td SHA256'
  !uninstfinalize '${SIGNCMD} "%1"' = 0
  !finalize '${SIGNCMD} "%1"' = 0
!endif

!include "MUI2.nsh"
!include "FileFunc.nsh"
!insertmacro GetSize
!insertmacro GetParameters
!insertmacro GetOptions

!define MUI_ICON   "${__FILEDIR__}\..\..\assets\icon\heion.ico"
!define MUI_UNICON "${__FILEDIR__}\..\..\assets\icon\heion.ico"
!define MUI_ABORTWARNING

!insertmacro MUI_PAGE_LICENSE "${__FILEDIR__}\..\..\LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Heion.exe"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

; Only names enumerated in this one directory become deletion targets.
; Never interpret a path or wildcard from a manifest as an instruction.
; During an update retain everything also shipped by the new installer.
!macro RemoveOwnedFiles updating
  IfFileExists "$INSTDIR\heion-files.ini" 0 cleanup_done
  FindFirst $0 $1 "$INSTDIR\*"
  cleanup_next:
    StrCmp $1 "" cleanup_close
    ReadINIStr $2 "$INSTDIR\heion-files.ini" "Files" "$1"
    StrCmp $2 "1" 0 cleanup_skip
    !if ${updating} == 1
      ReadINIStr $2 "$PLUGINSDIR\heion-files.ini" "Files" "$1"
      StrCmp $2 "1" cleanup_skip
    !endif
    Delete "$INSTDIR\$1"
  cleanup_skip:
    FindNext $0 $1
    Goto cleanup_next
  cleanup_close:
    FindClose $0
  cleanup_done:
!macroend

Section "Heion" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  ; Everything the packaging script staged: the exe, ANGLE, the CRT, the
  ; licence and the readme.
  File "${STAGE}\*.*"
  ; Older installers had no record of ownership. Leave their unknown
  ; files alone rather than guessing which libraries belonged to Heion.
  InitPluginsDir
  File "/oname=$PLUGINSDIR\heion-files.ini" "${FILE_LIST}"
  ReadRegStr $3 HKCU "Software\Heion" "InstallDir"
  StrCmp $3 "$INSTDIR" 0 write_manifest
  !insertmacro RemoveOwnedFiles 1
  write_manifest:
  File "/oname=heion-files.ini" "${FILE_LIST}"

  CreateShortCut "$SMPROGRAMS\Heion.lnk" "$INSTDIR\Heion.exe" "" "$INSTDIR\Heion.exe" 0

  WriteRegStr HKCU "Software\Heion" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Heion" "Version"    "${VERSION}"

  ; Add/Remove Programs. EstimatedSize is in KiB and is what the list shows.
  WriteRegStr   HKCU "${REGKEY}" "DisplayName"     "${APPNAME}"
  WriteRegStr   HKCU "${REGKEY}" "DisplayVersion"  "${VERSION}"
  WriteRegStr   HKCU "${REGKEY}" "DisplayIcon"     "$INSTDIR\Heion.exe"
  WriteRegStr   HKCU "${REGKEY}" "Publisher"       "${PUBLISHER}"
  WriteRegStr   HKCU "${REGKEY}" "URLInfoAbout"    "${HOMEPAGE}"
  WriteRegStr   HKCU "${REGKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr   HKCU "${REGKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${REGKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${REGKEY}" "NoRepair" 1

  ; What puts Heion in Settings > Default apps. Registering the capability is
  ; all an application may do; Windows will not let an installer make itself
  ; the default browser, and should not.
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Heion\Capabilities" "ApplicationName"        "${APPNAME}"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Heion\Capabilities" "ApplicationDescription" "A sidebar-first browser built on the Servo engine"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Heion\Capabilities" "ApplicationIcon"        "$INSTDIR\Heion.exe,0"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Heion\Capabilities\URLAssociations" "http"   "HeionURL"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Heion\Capabilities\URLAssociations" "https"  "HeionURL"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Heion\Capabilities\FileAssociations" ".html" "HeionHTML"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Heion\Capabilities\FileAssociations" ".htm"  "HeionHTML"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Heion\DefaultIcon" "" "$INSTDIR\Heion.exe,0"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Heion\shell\open\command" "" '"$INSTDIR\Heion.exe"'
  WriteRegStr HKCU "Software\RegisteredApplications" "Heion" "Software\Clients\StartMenuInternet\Heion\Capabilities"

  WriteRegStr HKCU "Software\Classes\HeionURL" "" "Heion URL"
  WriteRegStr HKCU "Software\Classes\HeionURL" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\HeionURL\DefaultIcon" "" "$INSTDIR\Heion.exe,0"
  WriteRegStr HKCU "Software\Classes\HeionURL\shell\open\command" "" '"$INSTDIR\Heion.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\HeionHTML" "" "HTML Document"
  WriteRegStr HKCU "Software\Classes\HeionHTML\DefaultIcon" "" "$INSTDIR\Heion.exe,0"
  WriteRegStr HKCU "Software\Classes\HeionHTML\shell\open\command" "" '"$INSTDIR\Heion.exe" "%1"'

  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; After the uninstaller, not before: this is what Add/Remove Programs shows,
  ; in KiB, and measuring the directory before writing a file into it reports a
  ; size that is short by the uninstaller.
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${REGKEY}" "EstimatedSize" "$0"
SectionEnd

; Heion's updater runs this installer silently once Heion has quit, with
; /RELAUNCH, so the update ends with Heion open again on the new version.
Function .onInstSuccess
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/RELAUNCH" $R1
  IfErrors +2
    Exec '"$INSTDIR\Heion.exe"'
FunctionEnd

Section "Desktop shortcut" SecDesktop
  CreateShortCut "$DESKTOP\Heion.lnk" "$INSTDIR\Heion.exe" "" "$INSTDIR\Heion.exe" 0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain}    "Heion, its ANGLE libraries and the Visual C++ runtime it needs."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "A shortcut on the desktop as well as in the Start menu."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  Delete "$DESKTOP\Heion.lnk"
  Delete "$SMPROGRAMS\Heion.lnk"

  !insertmacro RemoveOwnedFiles 0
  Delete "$INSTDIR\heion-files.ini"
  Delete "$INSTDIR\uninstall.exe"
  SetOutPath "$TEMP"
  RMDir "$INSTDIR"

  DeleteRegValue HKCU "Software\RegisteredApplications" "Heion"
  DeleteRegKey HKCU "Software\Clients\StartMenuInternet\Heion"
  DeleteRegKey HKCU "Software\Classes\HeionURL"
  DeleteRegKey HKCU "Software\Classes\HeionHTML"
  DeleteRegKey HKCU "Software\Heion"
  DeleteRegKey HKCU "${REGKEY}"
SectionEnd
