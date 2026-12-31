<#
.SYNOPSIS
    Build and package Heion for Windows.

.DESCRIPTION
    Stages Heion.exe and heion-extension-host.exe with their libraries in
    target/windows/Heion-<version>-windows-<arch>/. All package formats use
    this directory. See docs/PACKAGING.md for signing and installation.

.PARAMETER CargoProfile
    Cargo profile. Default release. Named CargoProfile because $Profile is a
    PowerShell automatic variable.

.PARAMETER Features
    Comma-separated cargo features.

.PARAMETER Target
    Rust target triple, for a cross or non-host build.

.PARAMETER Output
    Directory the artefacts land in. Default target/windows.

.PARAMETER NoBuild
    Use the browser and extension host already built for this profile and target.

.PARAMETER Installer
    Also build an NSIS installer. Needs makensis on PATH (NSIS 3.10 is
    preinstalled on both the x64 and arm64 GitHub runner images).

.PARAMETER Msix
    Also build an MSIX package, signed. Needs makeappx and signtool from the
    Windows SDK.

.PARAMETER CertificatePfx
    A code-signing certificate, as a .pfx. When given, both executables are
    signed before anything is packed, and so is the MSIX, whose publisher is
    taken from the certificate's subject. Its password comes from the
    WINDOWS_CERTIFICATE_PASSWORD environment variable, not the command line.

    Without one, the MSIX is signed with a self-signed certificate made for
    the purpose, the counterpart of the Mac build's ad-hoc signature, and
    the .cer beside it is what a machine must trust before installing it.
    Both executables stay unsigned.

.PARAMETER Publisher
    The self-signed certificate's subject, and so the MSIX publisher, when no
    -CertificatePfx is given. Default CN=Heion Development.

.PARAMETER GStreamerRoot
    Root of an MSVC GStreamer installation, e.g.
    C:\gstreamer\1.0\msvc_x86_64. When given, its libraries and plugins are
    copied beside the exe so audio and video work on a machine that has never
    heard of GStreamer. Pair it with -Features media or media-source.
    scripts/windows/install-gstreamer.ps1 unpacks one.

.PARAMETER MseLibrary
    The patched gstmse-1.0-0.dll from scripts/windows/build-gstreamer-mse.ps1.
    With -Features media-source, this and gstplay-1.0-0.dll beside it are
    both required and shipped in place of the SDK's DLLs.

.EXAMPLE
    pwsh scripts/package-windows.ps1 -Features engine-downloads -Installer
#>
[CmdletBinding()]
param(
    [string] $CargoProfile = 'release',
    [string] $Features = '',
    [string] $Target   = '',
    [string] $Output   = '',
    [switch] $NoBuild,
    [switch] $Installer,
    [switch] $Msix,
    [string] $CertificatePfx = '',
    [string] $Publisher = 'CN=Heion Development',
    [string] $GStreamerRoot = '',
    [string] $MseLibrary = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$SignThumbprint = $null

function Say  { param($m) Write-Host "==> $m" -ForegroundColor Cyan }
function Note { param($m) Write-Host "    $m" }
function Die  {
    param($m)
    if (Get-Command Remove-SigningCertificate -ErrorAction SilentlyContinue) { Remove-SigningCertificate }
    Write-Error $m
    exit 1
}

# A tool from the newest Windows SDK installed. They are not on PATH, and
# their directory is named after the SDK's version.
function Find-SdkTool {
    param([string] $Name)
    $onPath = Get-Command $Name -ErrorAction SilentlyContinue
    if ($onPath) { return $onPath.Source }
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    if (-not (Test-Path $kits)) { Die "no Windows SDK at $kits for $Name" }
    $hostArch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
    $found = Get-ChildItem $kits -Directory |
        Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } |
        Sort-Object { [version] $_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName "$hostArch\$Name" } |
        Where-Object { Test-Path $_ } |
        Select-Object -First 1
    if (-not $found) { Die "$Name not found in any Windows SDK under $kits" }
    return $found
}

# Where a real certificate's signatures are timestamped, so they outlive the
# certificate. A self-signed one is not: nothing checks it against a clock.
$TimestampUrl = 'http://timestamp.digicert.com'

# makensis, from PATH or where the NSIS installer puts it, which is not on
# PATH on the GitHub runner images.
function Find-MakeNsis {
    $onPath = Get-Command makensis -ErrorAction SilentlyContinue
    if ($onPath) { return $onPath.Source }
    foreach ($root in @(${env:ProgramFiles(x86)}, $env:ProgramFiles)) {
        if (-not $root) { continue }
        $guess = Join-Path $root 'NSIS\makensis.exe'
        if (Test-Path $guess) { return $guess }
    }
    return $null
}

# Sign files with the certificate $SignThumbprint names in the user's store.
# By thumbprint rather than with /f and /p, so no password is ever on a
# command line, and makensis can be handed the same command to sign the
# uninstaller it builds.
function Invoke-Sign {
    param([string[]] $Paths)
    if (-not $Paths) { return }
    $signArgs = @('sign', '/fd', 'SHA256', '/s', 'My', '/sha1', $SignThumbprint)
    if (-not $SelfSigned) { $signArgs += @('/tr', $TimestampUrl, '/td', 'SHA256') }
    & $SignTool @signArgs @Paths
    if ($LASTEXITCODE -ne 0) { Die "signtool failed with $LASTEXITCODE" }
    foreach ($path in $Paths) { Note "signed $(Split-Path -Leaf $path)" }
}

# Take the signing certificate back out of the user's store: a build should
# not leave a code-signing key behind on the machine it ran on.
function Remove-SigningCertificate {
    if (-not $script:SignThumbprint) { return }
    $store = [Security.Cryptography.X509Certificates.X509Store]::new('My', 'CurrentUser')
    $store.Open('ReadWrite')
    foreach ($cert in @($store.Certificates.Find('FindByThumbprint', $script:SignThumbprint, $false))) {
        $store.Remove($cert)
    }
    $store.Close()
    $script:SignThumbprint = $null
}

$RepoRoot = Split-Path -Parent (Split-Path -Parent $PSCommandPath)
Set-Location $RepoRoot

# ── Version, out of the [package] section specifically ────────────────────
# Not the first `version =` in the file: a [workspace.package] block would sit
# above [package] and win, and stamp the wrong number onto the installer.
$inPackage = $false
$Version = $null
foreach ($line in Get-Content Cargo.toml) {
    if ($line -match '^\[package\]') { $inPackage = $true; continue }
    if ($line -match '^\[')          { $inPackage = $false; continue }
    if ($inPackage -and $line -match '^version\s*=\s*"([^"]+)"') { $Version = $Matches[1]; break }
}
if (-not $Version) { Die 'no version in the [package] section of Cargo.toml' }

# The version a package carries: Cargo build metadata, as in 0.2.6+1, is a
# fourth release component, written 0.2.6.1. This is heion_package_version in
# scripts/lib/common.sh, and the release tag uses the same number.
$Version = $Version -replace '\+', '.'

# NSIS's VIProductVersion takes exactly four numeric components. Three are
# padded with a zero; anything else — a 0.5.0-rc.1 — would make makensis fail
# at the end of the build rather than the start of it.
if ($Version -notmatch '^\d+\.\d+\.\d+(\.\d+)?$') {
    Die "a Windows package needs a three- or four-component numeric version; Cargo.toml says $Version"
}
$FileVersion = if ($Version -match '^\d+\.\d+\.\d+$') { "$Version.0" } else { $Version }

# ── Where cargo put things ────────────────────────────────────────────────
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$ProfileDir = switch ($CargoProfile) {
    'dev'     { 'debug' }
    'test'    { 'debug' }
    'release' { 'release' }
    'bench'   { 'release' }
    default   { $CargoProfile }
}
$BuildDir = if ($Target) { Join-Path $TargetDir $Target } else { $TargetDir }
$BuildDir = Join-Path $BuildDir $ProfileDir

$Arch = if ($Target) { ($Target -split '-')[0] } else { $env:PROCESSOR_ARCHITECTURE }
if (-not $Arch) { $Arch = 'x64' }
$Arch = switch ($Arch) {
    'AMD64'   { 'x64' }
    'x86_64'  { 'x64' }
    'ARM64'   { 'arm64' }
    'aarch64' { 'arm64' }
    default   { $Arch.ToLower() }
}
if (-not $Output) { $Output = Join-Path $TargetDir 'windows' }

$streaming = ($Features -split '[,\s]+') -contains 'media-source'
$patched = @{}
if ($streaming) {
    if (-not $GStreamerRoot -or -not $MseLibrary) {
        Die 'media-source needs -GStreamerRoot and -MseLibrary from scripts\windows\build-gstreamer-mse.ps1'
    }
    $mse = (Resolve-Path -LiteralPath $MseLibrary).Path
    $patched['gstmse-1.0-0.dll'] = $mse
    $patched['gstplay-1.0-0.dll'] = Join-Path (Split-Path -Parent $mse) 'gstplay-1.0-0.dll'
    foreach ($file in $patched.Values) {
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) {
            Die "missing patched library $file. Run scripts\windows\build-gstreamer-mse.ps1"
        }
    }
}

$what = "profile: $CargoProfile"
if ($Features) { $what += ", features: $Features" }
Say "Heion $Version for windows-$Arch ($what)"

# ── Build ─────────────────────────────────────────────────────────────────
# Explicit --target keeps the host's static CRT flags off build scripts
# and proc macros, even when building for the current machine.
$workerTarget = if ($Target) { $Target } else { & rustc --print host-tuple }
if ($workerTarget -notmatch '-pc-windows-msvc$') { Die "expected a Windows MSVC target, got $workerTarget" }
if (-not $NoBuild) {
    $build = @('build', '--profile', $CargoProfile, '--locked')
    $cargoArgs = $build + @('--package', 'heion', '--bin', 'heion')
    if ($Features) { $cargoArgs += @('--features', $Features) }
    if ($Target)   { $cargoArgs += @('--target', $Target) }
    Say "cargo $($cargoArgs -join ' ')"
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { Die "cargo build failed with $LASTEXITCODE" }

    # AppContainer must not depend on DLLs in the browser's media bundle.
    # Build the worker separately and restore the caller's flags afterwards.
    $workerArgs = $build + @('--package', 'heion-extension-host', '--bin', 'heion-extension-host', '--target', $workerTarget)
    $oldFlags = $env:RUSTFLAGS
    $oldEncoded = $env:CARGO_ENCODED_RUSTFLAGS
    try {
        if ($oldEncoded) {
            $env:CARGO_ENCODED_RUSTFLAGS = "$oldEncoded$([char]31)-Ctarget-feature=+crt-static"
        } else {
            $env:CARGO_ENCODED_RUSTFLAGS = $null
            $env:RUSTFLAGS = "$oldFlags -Ctarget-feature=+crt-static".Trim()
        }
        Say "cargo $($workerArgs -join ' ')"
        & cargo @workerArgs
        if ($LASTEXITCODE -ne 0) { Die "extension host build failed with $LASTEXITCODE" }
    } finally {
        $env:RUSTFLAGS = $oldFlags
        $env:CARGO_ENCODED_RUSTFLAGS = $oldEncoded
    }
}

$Exe = Join-Path $BuildDir 'heion.exe'
$ExtensionHost = Join-Path $TargetDir "$workerTarget\$ProfileDir\heion-extension-host.exe"
foreach ($file in $Exe, $ExtensionHost) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { Die "no binary at $file" }
}

# ── Stage ─────────────────────────────────────────────────────────────────
$Name  = "Heion-$Version-windows-$Arch"
$Stage = Join-Path $Output $Name
if (Test-Path $Stage) { Remove-Item -Recurse -Force $Stage }
New-Item -ItemType Directory -Force -Path $Stage | Out-Null

Say 'staging'
Copy-Item $Exe (Join-Path $Stage 'Heion.exe')
Copy-Item -LiteralPath $ExtensionHost -Destination $Stage
Copy-Item LICENSE   (Join-Path $Stage 'LICENSE.txt')
Copy-Item assets/licenses/NotoSansJP-OFL.txt $Stage
Copy-Item assets/licenses/web-animations-APACHE-2.0.txt $Stage
Copy-Item assets/licenses/Phosphor-MIT.txt $Stage
# GStreamer and FFmpeg, bundled below, are LGPL-2.1-or-later.
Copy-Item assets/licenses/LGPL-2.1.txt $Stage
# dav1d, the AV1 decoder that comes with them.
Copy-Item assets/licenses/dav1d-BSD-2-Clause.txt $Stage
Copy-Item THIRD_PARTY_NOTICES.md $Stage
Copy-Item README.md (Join-Path $Stage 'README.md')

# Anything the build already dropped beside the binary. Most of the engine
# links statically; whatever does not has to travel with the exe.
Get-ChildItem $BuildDir -Filter *.dll -ErrorAction SilentlyContinue |
    ForEach-Object { Copy-Item $_.FullName $Stage }

# ANGLE. Windows composites through EGL on Direct3D 11 rather than WGL (the
# `no-wgl` engine feature), and mozangle builds libEGL and libGLESv2 into its
# own OUT_DIR, not into the profile directory. The exe is linked against
# libEGL, so without these two it does not start at all.
#
# Sorted newest-first rather than taking whatever the filesystem hands back
# first: a target directory that has built more than one mozangle version
# contains more than one libEGL.dll, and the stale one is a crash at launch.
$angle = Get-ChildItem (Join-Path $BuildDir 'build') -Recurse -Filter libEGL.dll -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending
if (-not $angle) { Die "ANGLE DLLs not found under $BuildDir\build — did mozangle build?" }
Note "ANGLE from $($angle[0].DirectoryName)"
Get-ChildItem $angle[0].DirectoryName -Filter *.dll | ForEach-Object { Copy-Item $_.FullName $Stage -Force }

# The Visual C++ runtime. Rust's MSVC targets link the CRT dynamically, so a
# machine without the redistributable installed gets "vcruntime140.dll was not
# found" and nothing else. Shipping the two DLLs beside the exe is what Servo
# does, and it is the only option that does not make the user run an installer
# before the installer.
$redistRoot = $env:VCToolsRedistDir
if (-not $redistRoot) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path $vswhere) {
        $vs = & $vswhere -latest -products '*' -property installationPath
        if ($vs) {
            # The whole redist tree, not a version directory picked out of it.
            # Sorting those names descending chose `v145` over `14.44.35112` on
            # the VS2026 image — 'v' sorts after a digit — and there is no
            # x64 directory under it, so the search below found nothing and the
            # package went out without a C runtime.
            $candidate = Join-Path $vs 'VC\Redist\MSVC'
            if (Test-Path $candidate) { $redistRoot = $candidate }
        }
    }
}
if ($redistRoot) {
    # Recursed from the root and filtered by architecture, because the layout
    # below it has changed with every Visual Studio and will change again. The
    # 140 in these names is the ABI version, which has been stable since VS2015
    # and is not the toolset version.
    $crt = Get-ChildItem $redistRoot -Recurse -File -Include 'msvcp140.dll','vcruntime140.dll','vcruntime140_1.dll' -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -like "*\$Arch\*" } |
        Sort-Object LastWriteTime -Descending |
        Group-Object Name | ForEach-Object { $_.Group[0] }
    $copied = 0
    foreach ($dll in $crt) { Copy-Item $dll.FullName $Stage -Force; Note "CRT $($dll.Name)"; $copied++ }
    if ($copied -eq 0) {
        Write-Warning "no $Arch Visual C++ runtime DLLs under $redistRoot; the package will need the redistributable installed"
    }
} else {
    Write-Warning 'Visual C++ redistributable DLLs not found; the zip will need the redist installed on the target machine'
}

# ── GStreamer ─────────────────────────────────────────────────────────────
# Unlike Linux, where GStreamer is an ordinary system package the .deb can
# simply depend on, a Windows machine has no GStreamer unless something puts it
# there. Servo's answer is to copy the libraries beside the exe, and the
# plugins FLAT beside them rather than into lib/gstreamer-1.0 — the engine
# looks for them next to the binary, and a tidier layout means media silently
# stops working with no error to point at.
#
# The plugins are the ones the engine loads by name, read from the lists of the
# very Servo this build links: it loads those and no others, and gives up on
# all of them when one is missing. The libraries are what those plugins and
# Heion.exe import, followed all the way down. The SDK holds several times as
# much, which nothing would ever load.
if ($GStreamerRoot) {
    if (-not (Test-Path $GStreamerRoot)) { Die "no GStreamer at $GStreamerRoot" }
    Say "bundling GStreamer from $GStreamerRoot"

    $gstBin = Join-Path $GStreamerRoot 'bin'
    $gstPlugins = Join-Path $GStreamerRoot 'lib\gstreamer-1.0'
    if (-not (Test-Path $gstBin)) { Die "no bin directory under $GStreamerRoot" }
    if (-not (Test-Path $gstPlugins)) { Die "no lib\gstreamer-1.0 under $GStreamerRoot" }

    $metadata = & cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc |
        ConvertFrom-Json -Depth 100
    $servo = @($metadata.packages | Where-Object name -eq 'servo')
    if ($servo.Count -ne 1) { Die "expected one servo package in the dependency graph, found $($servo.Count)" }
    $lists = Join-Path (Split-Path -Parent $servo[0].manifest_path) 'gstreamer_plugin_lists'
    $plugins = @(foreach ($list in 'common', 'windows') {
            Get-Content (Join-Path $lists "$list.rs.in") |
                ForEach-Object { if ($_ -match '^\s*"(\w+)"') { $Matches[1] } }
        })
    # Synthetic calls can pass without either native source. Verify the engine
    # asks for capture and processing plugins before copying and checking each DLL.
    $callPlugins = @(
        'gstmediafoundation', 'gstwasapi', 'gstvideoconvertscale', 'gstvideorate',
        'gstaudioconvert', 'gstaudioresample', 'gstaudiobuffersplit', 'gstvolume',
        'gstvideotestsrc', 'gstaudiotestsrc', 'gstapp', 'gstvpx', 'gstopus',
        'gstrtp', 'gstrtpmanager', 'gstwebrtc', 'gstnice', 'gstdtls', 'gstsrtp', 'gstsctp'
    )
    $missing = @($callPlugins | Where-Object { $_ -notin $plugins })
    if ($missing.Count) { Die "missing WebRTC plugins in ${lists}: $($missing -join ', ')" }
    if ($streaming) { $plugins += 'gstmse' }

    $dumpbin = $null
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path $vswhere) {
        $dumpbin = & $vswhere -latest -products '*' -find 'VC\Tools\MSVC\**\Hostx64\x64\dumpbin.exe' |
            Select-Object -Last 1
    }
    if (-not $dumpbin) { Die 'dumpbin.exe not found; it comes with the Visual C++ tools' }

    $queue = [Collections.Generic.Queue[string]]::new()
    $queue.Enqueue((Join-Path $Stage 'Heion.exe'))
    $libraries = 0
    foreach ($plugin in $plugins) {
        $file = Join-Path $gstPlugins "$plugin.dll"
        if (-not (Test-Path $file)) { Die "$plugin.dll, which the engine loads, is not in $gstPlugins" }
        Copy-Item $file $Stage -Force
        $queue.Enqueue((Join-Path $Stage "$plugin.dll"))
    }
    while ($queue.Count) {
        $imports = & $dumpbin /nologo /dependents $queue.Dequeue() |
            ForEach-Object { if ($_ -match '^\s+(\S+\.dll)\s*$') { $Matches[1] } }
        foreach ($import in $imports) {
            $destination = Join-Path $Stage $import
            if ($patched.ContainsKey($import)) {
                # Follow the imports of the actual DLLs going in the package.
                $file = $patched[$import]
                $patched.Remove($import)
            } else {
                # Keep ANGLE, the C runtime and any DLLs already visited.
                if (Test-Path $destination) { continue }
                $file = Join-Path $gstBin $import
                if (-not (Test-Path $file)) { continue }
            }
            Copy-Item -LiteralPath $file -Destination $destination -Force
            $queue.Enqueue($destination)
            $libraries++
        }
    }
    if ($patched.Count) { Die "nothing staged links to $($patched.Keys -join ', ')" }
    $size = (Get-ChildItem $Stage -Filter *.dll | Measure-Object Length -Sum).Sum / 1MB
    Note ("GStreamer: {0} plugins, {1} libraries; {2:N0} MB of DLLs in all" -f $plugins.Count, $libraries, $size)
}

# ── Signing ───────────────────────────────────────────────────────────────
# As on the Mac: a real certificate when one is given, which signs everything
# Heion ships; otherwise, for the MSIX alone, a self-signed one made for this
# build, the counterpart of an ad-hoc signature.
$SelfSigned = $false
if ($CertificatePfx) {
    if (-not (Test-Path $CertificatePfx)) { Die "no certificate at $CertificatePfx" }
    $SignTool = Find-SdkTool 'signtool.exe'
    $flags = [Security.Cryptography.X509Certificates.X509KeyStorageFlags]'UserKeySet, PersistKeySet'
    $pfxCert = [Security.Cryptography.X509Certificates.X509Certificate2]::new(
        (Resolve-Path $CertificatePfx).Path, $env:WINDOWS_CERTIFICATE_PASSWORD, $flags)
    if (-not $pfxCert.HasPrivateKey) { Die "$CertificatePfx has no private key to sign with" }
    $store = [Security.Cryptography.X509Certificates.X509Store]::new('My', 'CurrentUser')
    $store.Open('ReadWrite')
    $store.Add($pfxCert)
    $store.Close()
    $SignThumbprint = $pfxCert.Thumbprint
    $Publisher = $pfxCert.Subject
    Say "signing as $Publisher"
    # A certificate that issued itself is Heion's own, long-lived, so a
    # machine trusts it once rather than once per build. Nothing vouches for
    # it, so its .cer is published beside the packages, as for one made per
    # build. It is still timestamped: the signatures outlive it.
    if ($pfxCert.Subject -eq $pfxCert.Issuer) {
        Note 'the certificate is self-signed; publishing its .cer'
        # Resolved: .NET writes relative to the process's directory, which
        # Set-Location does not change.
        [IO.File]::WriteAllBytes((Join-Path (Resolve-Path $Output).Path "Heion-$Version-windows-$Arch.cer"),
            $pfxCert.Export([Security.Cryptography.X509Certificates.X509ContentType]::Cert))
    }

    # Every program and library in the package that is not already signed:
    # both executables, ANGLE and GStreamer. Smart App Control judges each DLL a
    # process loads, not only the exe. The C runtime comes signed by
    # Microsoft and keeps that signature.
    $unsigned = Get-ChildItem $Stage -File -Include *.exe, *.dll -Recurse |
        Where-Object { (Get-AuthenticodeSignature $_.FullName).Status -ne 'Valid' } |
        ForEach-Object { $_.FullName }
    # In batches: signtool takes many files, but a command line has a limit.
    for ($i = 0; $i -lt $unsigned.Count; $i += 50) {
        Invoke-Sign $unsigned[$i..([Math]::Min($i + 49, $unsigned.Count - 1))]
    }
} elseif ($Msix) {
    # Never trusted on this machine. Only its .cer leaves the build.
    $SignTool = Find-SdkTool 'signtool.exe'
    $SelfSigned = $true
    Say "no certificate given: signing the MSIX self-signed as $Publisher"
    $cert = New-SelfSignedCertificate -Type Custom -Subject $Publisher `
        -KeyUsage DigitalSignature -FriendlyName 'Heion development' `
        -CertStoreLocation 'Cert:\CurrentUser\My' `
        -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
    $SignThumbprint = $cert.Thumbprint
    Export-Certificate -Cert $cert -FilePath (Join-Path $Output "Heion-$Version-windows-$Arch.cer") | Out-Null
}

Get-ChildItem $Stage | Format-Table Name, Length

# ── Zip ───────────────────────────────────────────────────────────────────
# bsdtar rather than Compress-Archive. Compress-Archive is backed by
# System.IO.Compression, reads the whole payload through memory, is slow on a
# few hundred megabytes of GStreamer, and fails past 2 GB with an exception
# rather than a message. bsdtar ships with every supported Windows and infers
# zip from the extension. Compress-Archive stays as the fallback for a machine
# that somehow has no tar.
Say 'zip'
$Zip = Join-Path $Output "$Name.zip"
if (Test-Path $Zip) { Remove-Item -Force $Zip }
# Only bsdtar. A GNU tar from Git-for-Windows or MSYS is also called `tar`,
# also accepts -a, and cannot write a zip at all — so the check is for what it
# is, not for whether something by that name exists.
$tar = Get-Command tar -ErrorAction SilentlyContinue
$isBsdTar = $false
if ($tar) {
    try { $isBsdTar = (& $tar.Source --version 2>&1 | Out-String) -match 'bsdtar' } catch { $isBsdTar = $false }
}
if ($isBsdTar) {
    & $tar.Source -a -c -f $Zip -C $Output $Name
    if ($LASTEXITCODE -ne 0) { Die "tar failed with $LASTEXITCODE" }
} else {
    Compress-Archive -Path $Stage -DestinationPath $Zip
}
(Get-FileHash $Zip -Algorithm SHA256).Hash.ToLower() + '  ' + (Split-Path -Leaf $Zip) | Write-Host
Note $Zip

# ── Installer ─────────────────────────────────────────────────────────────
if ($Installer) {
    Say 'installer'
    # NSIS ships on both Windows runner images and is not on PATH there, so
    # "not found" meant the release quietly went out without the installer it
    # had been asked for.
    # Written out rather than chained: under Set-StrictMode a property read on
    # a null Get-Command result, or a Join-Path with a null root, is a
    # terminating error rather than an empty answer.
    $makensisCmd = Get-Command makensis -ErrorAction SilentlyContinue
    $makensisPath = if ($makensisCmd) { $makensisCmd.Source } else { $null }
    if (-not $makensisPath) {
        foreach ($root in @(${env:ProgramFiles(x86)}, $env:ProgramFiles)) {
            if (-not $root) { continue }
            $guess = Join-Path $root 'NSIS\makensis.exe'
            if (Test-Path $guess) { $makensisPath = $guess; break }
        }
    }
    if (-not $makensisPath) {
        # Asked for explicitly, so its absence is an error rather than a note.
        Die 'makensis not found: install NSIS, or drop -Installer'
    } else {
        Note "makensis at $makensisPath"
        $SetupName = "Heion-$Version-windows-$Arch-setup.exe"
        # NSIS removes only files shipped in this flat payload. Keep the
        # manifest outside the stage so the zip and MSIX are unchanged.
        $fileList = Join-Path $Output "$Name-files.ini"
        $entries = @('[Files]')
        foreach ($item in Get-ChildItem -LiteralPath $Stage -Force) {
            if ($item.PSIsContainer -or $item.Name -notmatch '^[A-Za-z0-9_.+-]+$') {
                Die "unexpected NSIS payload entry: $($item.Name)"
            }
            $entries += "$($item.Name)=1"
        }
        Set-Content -LiteralPath $fileList -Value $entries -Encoding ascii
        # /NOCD first, and it must come before the script name: makensis
        # otherwise changes directory to the .nsi file's own, and both the
        # staging directory and the output path handed to it are relative to
        # the repository root. Without this the documented local invocation —
        # which does not pass -Output — fails inside NSIS with "no files
        # found", pointing at scripts\windows\target\windows.
        $nsisArgs = @(
            '/NOCD'
            "/DVERSION=$Version"
            "/DFILEVERSION=$FileVersion"
            "/DARCH=$Arch"
            "/DSTAGE=$Stage"
            "/DFILE_LIST=$((Resolve-Path -LiteralPath $fileList).Path)"
            "/DOUTFILE=$(Join-Path $Output $SetupName)"
        )
        # With a real certificate, makensis signs the uninstaller it writes
        # into the installer, and then the installer itself.
        if ($SignThumbprint -and -not $SelfSigned) {
            $nsisArgs += @("/DSIGNTOOL=$SignTool", "/DSIGN_THUMBPRINT=$SignThumbprint", "/DSIGN_TIMESTAMP=$TimestampUrl")
        }
        & $makensisPath @nsisArgs "$RepoRoot\scripts\windows\heion.nsi"
        if ($LASTEXITCODE -ne 0) { Die "makensis failed with $LASTEXITCODE" }
        $Setup = Join-Path $Output $SetupName
        (Get-FileHash $Setup -Algorithm SHA256).Hash.ToLower() + '  ' + $SetupName | Write-Host
        Note $Setup
    }
}

# ── MSIX ──────────────────────────────────────────────────────────────────
if ($Msix) {
    Say 'msix'
    $MakeAppx = Find-SdkTool 'makeappx.exe'
    $Layout = Join-Path $Output "$Name-msix"
    if (Test-Path $Layout) { Remove-Item -Recurse -Force $Layout }
    Copy-Item -Recurse $Stage $Layout
    $assets = Join-Path $Layout 'Assets'
    New-Item -ItemType Directory -Force -Path $assets | Out-Null
    Copy-Item assets/windows/msix/*.png $assets
    # MSIX knows x64 and arm64 by those names, as the package script does.
    $manifest = Get-Content -Raw scripts/windows/AppxManifest.xml
    $manifest = $manifest.Replace('@VERSION@', $FileVersion)
    $manifest = $manifest.Replace('@ARCH@', $Arch)
    $manifest = $manifest.Replace('@PUBLISHER@', [Security.SecurityElement]::Escape($Publisher))
    Set-Content -Encoding utf8 -NoNewline -Path (Join-Path $Layout 'AppxManifest.xml') -Value $manifest

    $Package = Join-Path $Output "$Name.msix"
    if (Test-Path $Package) { Remove-Item -Force $Package }
    & $MakeAppx pack /o /h SHA256 /d $Layout /p $Package
    if ($LASTEXITCODE -ne 0) { Die "makeappx failed with $LASTEXITCODE" }
    Remove-Item -Recurse -Force $Layout
    Invoke-Sign $Package
    (Get-FileHash $Package -Algorithm SHA256).Hash.ToLower() + '  ' + (Split-Path -Leaf $Package) | Write-Host
    Note $Package

    # The MSIX in one step, for a certificate nothing vouches for: an
    # installer that trusts the certificate, installs the package and opens
    # Heion. A publicly trusted certificate needs none of that.
    $Cer = Join-Path $Output "Heion-$Version-windows-$Arch.cer"
    if (Test-Path $Cer) {
        Say 'msix installer'
        $makensisPath = Find-MakeNsis
        if (-not $makensisPath) { Die 'makensis not found: the MSIX installer needs NSIS' }
        $InstallName = "Heion-$Version-windows-$Arch-install.exe"
        $installArgs = @(
            '/NOCD'
            "/DVERSION=$Version"
            "/DFILEVERSION=$FileVersion"
            "/DMSIX=$((Resolve-Path $Package).Path)"
            "/DCER=$((Resolve-Path $Cer).Path)"
            "/DOUTFILE=$(Join-Path $Output $InstallName)"
        )
        if ($SignThumbprint -and -not $SelfSigned) {
            $installArgs += @("/DSIGNTOOL=$SignTool", "/DSIGN_THUMBPRINT=$SignThumbprint", "/DSIGN_TIMESTAMP=$TimestampUrl")
        }
        & $makensisPath @installArgs "$RepoRoot\scripts\windows\heion-msix-install.nsi"
        if ($LASTEXITCODE -ne 0) { Die "makensis failed on the MSIX installer with $LASTEXITCODE" }
        $Install = Join-Path $Output $InstallName
        (Get-FileHash $Install -Algorithm SHA256).Hash.ToLower() + '  ' + $InstallName | Write-Host
        Note $Install
    }
}
Remove-SigningCertificate

Say "in $Output"
Get-ChildItem $Output | Format-Table Name, Length
