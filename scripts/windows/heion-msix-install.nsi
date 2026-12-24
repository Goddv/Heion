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

Var PowerShell

Function .onInit
  ; This installer is a 32-bit program, so a plain powershell.exe would be
  ; the 32-bit one, where the Appx cmdlets do not work. Sysnative is the
  ; native System32 as a 32-bit program sees it, on x64 and arm64 alike.
  StrCpy $PowerShell "$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe"
  IfFileExists $PowerShell +2
    StrCpy $PowerShell "$SYSDIR\WindowsPowerShell\v1.0\powershell.exe"
  ; Started from PowerShell 7, this inherits that shell's module path, and
  ; Windows PowerShell then loads the wrong security module and has no Cert:
  ; drive. Without the variable it works out its own path.
  System::Call 'kernel32::SetEnvironmentVariable(t "PSModulePath", p 0)'
FunctionEnd

; Run the PowerShell command in $R0. On failure, say $R1 and why, in the
; details, in a message box unless silent, and in %TEMP%\Heion-install.log,
; which is all a silent install leaves; then leave $0 non-zero.
Function RunPowerShell
  nsExec::ExecToStack `"$PowerShell" -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$R0"`
  Pop $0
  Pop $1
  StrCmp $1 "" +2
    DetailPrint $1
  StrCmp $0 "0" done
    FileOpen $2 "$TEMP\Heion-install.log" a
    FileSeek $2 0 END
    FileWrite $2 "$R1 (error $0)$\r$\n$1$\r$\n"
    FileClose $2
    MessageBox MB_ICONSTOP|MB_OK "$R1 (error $0).$\r$\n$\r$\n$1" /SD IDOK
  done:
FunctionEnd

Section "Heion"
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "/oname=Heion.msix" "${MSIX}"
  File "/oname=Heion.cer" "${CER}"

  DetailPrint "Trusting Heion's certificate on this computer"
  StrCpy $R0 "Import-Certificate -FilePath '$PLUGINSDIR\Heion.cer' -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null"
  StrCpy $R1 "Heion's certificate could not be trusted"
  Call RunPowerShell
  StrCmp $0 "0" +2
    Abort

  DetailPrint "Installing Heion"
  ; -ForceUpdateFromAnyVersion, so running this over a newer or broken
  ; install puts this version back.
  StrCpy $R0 "Add-AppxPackage -Path '$PLUGINSDIR\Heion.msix' -ForceUpdateFromAnyVersion"
  StrCpy $R1 "Heion could not be installed"
  Call RunPowerShell
  StrCmp $0 "0" +2
    Abort
  DetailPrint "Heion is installed. It is in the Start menu."
SectionEnd

; Through the Start menu's entry, which is how a packaged app is started.
Function OpenHeion
  nsExec::Exec `"$PowerShell" -NoProfile -NonInteractive -WindowStyle Hidden -Command "$$p = Get-AppxPackage -Name app.heion.browser; if ($$p) { Start-Process explorer.exe ('shell:AppsFolder\' + $$p.PackageFamilyName + '!Heion') }"`
  Pop $0
FunctionEnd
