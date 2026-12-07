; Heion's MSIX, made installable in one step.
;
; An MSIX signed with Heion's own self-signed certificate installs only once
; Windows trusts that certificate, and nothing inside the package can arrange
; that: Windows checks the signature before anything in it runs. So this
; carries the package and the certificate, asks for administrator rights once,
; puts the certificate in the machine's Trusted People store, installs the
; package for the user and starts Heion. Later updates are MSIX packages signed
; with the same certificate and need none of this.
;
; Built by scripts/package-windows.ps1 -Msix, which passes VERSION, FILEVERSION,
; MSIX (the signed package), CER (its certificate) and OUTFILE.

Unicode true
ManifestDPIAware true
RequestExecutionLevel admin
SetCompressor /SOLID lzma

!ifndef VERSION
  !error "pass /DVERSION=x.y.z"
!endif
!ifndef MSIX
  !error "pass /DMSIX=path\to\Heion.msix"
!endif
!ifndef CER
  !error "pass /DCER=path\to\certificate.cer"
!endif
!ifndef FILEVERSION
  !define FILEVERSION "${VERSION}.0"
!endif

Name "Heion ${VERSION}"
OutFile "${OUTFILE}"
Icon "${__FILEDIR__}\..\..\assets\icon\heion.ico"
BrandingText "Heion ${VERSION}"
ShowInstDetails show

VIProductVersion "${FILEVERSION}"
VIAddVersionKey "ProductName"     "Heion"
VIAddVersionKey "FileDescription" "Heion installer"
VIAddVersionKey "FileVersion"     "${VERSION}"
VIAddVersionKey "ProductVersion"  "${VERSION}"
VIAddVersionKey "LegalCopyright"  "Mozilla Public License 2.0"

; Signed as the installer is, when package-windows.ps1 signs.
!ifdef SIGN_THUMBPRINT
  !finalize '"${SIGNTOOL}" sign /fd SHA256 /s My /sha1 ${SIGN_THUMBPRINT} /tr ${SIGN_TIMESTAMP} /td SHA256 "%1"' = 0
!endif

!include "MUI2.nsh"
!define MUI_ICON "${__FILEDIR__}\..\..\assets\icon\heion.ico"
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Open Heion"
!define MUI_FINISHPAGE_RUN_FUNCTION OpenHeion
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "English"

Section "Heion"
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "/oname=Heion.msix" "${MSIX}"
  File "/oname=Heion.cer" "${CER}"

  DetailPrint "Trusting Heion's certificate on this computer"
  nsExec::ExecToLog `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "Import-Certificate -FilePath '$PLUGINSDIR\Heion.cer' -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null"`
  Pop $0
  StrCmp $0 "0" +3
    MessageBox MB_ICONSTOP|MB_OK "Heion's certificate could not be trusted (error $0)." /SD IDOK
    Abort

  DetailPrint "Installing Heion"
  ; -ForceUpdateFromAnyVersion, so running this over a newer or broken
  ; install puts this version back.
  nsExec::ExecToLog `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "Add-AppxPackage -Path '$PLUGINSDIR\Heion.msix' -ForceUpdateFromAnyVersion"`
  Pop $0
  StrCmp $0 "0" +3
    MessageBox MB_ICONSTOP|MB_OK "Heion could not be installed (error $0). The details above say why." /SD IDOK
    Abort
  DetailPrint "Heion is installed. It is in the Start menu."
SectionEnd

; Through the Start menu's entry, which is how a packaged app is started.
Function OpenHeion
  nsExec::Exec `powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -Command "$$p = Get-AppxPackage -Name app.heion.browser; if ($$p) { Start-Process explorer.exe ('shell:AppsFolder\' + $$p.PackageFamilyName + '!Heion') }"`
  Pop $0
FunctionEnd
