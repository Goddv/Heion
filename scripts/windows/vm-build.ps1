<#
.SYNOPSIS
    Set up a Windows machine, build Heion, package it and launch it: the
    Windows CI job, on a VM you can look at.

.DESCRIPTION
    Run it from an elevated PowerShell. It is safe to run again: every tool it
    installs is skipped when already there, and a second run updates the
    checkout and rebuilds incrementally.

    It does what .github/workflows/windows.yml does, in the same order and
    with the same pins:

      1. long paths on, Git's autocrlf off;
      2. Git, PowerShell 7, Python, rustup, CMake, Ninja and the Visual Studio
         2022 C++ build tools with the Windows SDK, through winget;
      3. LLVM 22.1.8 for ANGLE's bindgen, checked against CI's checksum;
      4. moztools, and GStreamer with -Media;
      5. the Heion checkout, then Servo prepared beside it by
         scripts/prepare-servo.sh (newest upstream and fork main, patched);
      6. scripts/package-windows.ps1, then scripts/smoke-windows-package.ps1,
         which starts the packaged Heion and saves a screenshot.

    Use a throwaway VM: the smoke test runs Heion with this account's profile.

.PARAMETER Source
    What to clone. The GitHub repository by default. A shared folder works
    too, such as \\Mac\Home\Development\Heion from Parallels, which builds the
    commits on your Mac's main before they are pushed.

.PARAMETER Ref
    Branch, tag or commit to build. Default main.

.PARAMETER Root
    Where everything goes: the checkout, Servo beside it and the packages.
    Keep it short; Windows paths stop at 260 characters. Default C:\h.

.PARAMETER CargoProfile
    release (default, what ships) or dev (much faster to build, slow to run).

.PARAMETER Features
    Cargo features, comma separated. Default engine-downloads, as CI builds.

.PARAMETER Media
    Also install GStreamer and build with audio, video and streaming, as CI
    does.

.PARAMETER Installer
    Also build the NSIS installer (installs NSIS).

.PARAMETER NoSmoke
    Build and package only.

.PARAMETER Run
    Leave Heion open afterwards, under its own "vm-test" profile.

.PARAMETER Mica
    Launch with HEION_MICA=1, the Mica spike in docs/WINDOWS-MATERIALS.md.

.EXAMPLE
    # From GitHub:
    & ([scriptblock]::Create((irm https://raw.githubusercontent.com/Goddv/Heion/main/scripts/windows/vm-build.ps1))) -Run

.EXAMPLE
    # From a Parallels shared folder, unpushed commits included:
    & \\Mac\Home\Development\Heion\scripts\windows\vm-build.ps1 -Source \\Mac\Home\Development\Heion -Run
#>

param(
    [string] $Source = 'https://github.com/Goddv/Heion.git',
    [string] $Ref = 'main',
    [string] $Root = 'C:\h',
    [string] $CargoProfile = 'release',
    [string] $Features = 'engine-downloads',
    [switch] $Media,
    [switch] $Installer,
    [switch] $NoSmoke,
    [switch] $Run,
    [switch] $Mica,
    # Set when the script has handed over to the copy it checked out.
    [switch] $FromCheckout
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

# The pins CI uses. Keep them in step with .github/workflows/windows.yml.
$LlvmVersion = '22.1.8'
$LlvmSha256 = '16e5709785fef73c854646241c4a92c5cd574318d1b33c63330dd7721903e55c'
$MoztoolsVersion = '4.0'
$BuildDeps = 'https://github.com/servo/servo-build-deps/releases/download/msvc-deps'

function Say { param($m) Write-Host "==> $m" -ForegroundColor Cyan }

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).
    IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) { throw 'Run this from an elevated PowerShell (Run as administrator).' }

function Refresh-Path {
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' +
        [Environment]::GetEnvironmentVariable('Path', 'User')
}

function Install-Winget {
    param([string] $Id, [string] $Override = '')
    $listed = winget list --id $Id --exact --accept-source-agreements 2>$null | Out-String
    if ($listed -match [regex]::Escape($Id)) { Write-Host "    $Id is installed"; return }
    Say "Installing $Id"
    $arguments = @('install', '--id', $Id, '--exact', '--silent',
        '--accept-package-agreements', '--accept-source-agreements')
    if ($Override) { $arguments += @('--override', $Override) }
    & winget @arguments
    if ($LASTEXITCODE -ne 0) { throw "winget could not install $Id ($LASTEXITCODE)" }
}

Say 'Allowing long paths'
Set-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem' `
    -Name 'LongPathsEnabled' -Value 1 -Type DWord -Force

if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
    throw 'winget is missing. Install "App Installer" from the Microsoft Store, then run this again.'
}
Install-Winget 'Git.Git'
Install-Winget 'Microsoft.PowerShell'
Install-Winget 'Python.Python.3.12'
Install-Winget 'Rustlang.Rustup'
Install-Winget 'Kitware.CMake'
Install-Winget 'Ninja-build.Ninja'
Install-Winget 'Microsoft.VisualStudio.2022.BuildTools' `
    '--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'
if ($Installer) { Install-Winget 'NSIS.NSIS' }
Refresh-Path

# winget reports Build Tools as installed whether or not the C++ tools are in
# it, so ask the Visual Studio Installer for them by name. Both hosts' tools:
# x64 for the build itself, ARM64 so the toolchain works on either machine.
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vcTools = 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64'
$withTools = & $vswhere -products * -requires $vcTools -property installationPath
if (-not $withTools) {
    $buildTools = & $vswhere -products * -property installationPath | Select-Object -First 1
    if (-not $buildTools) { throw 'Visual Studio Build Tools did not install.' }
    Say 'Adding the C++ build tools to Visual Studio Build Tools'
    $setup = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\setup.exe'
    $modify = Start-Process -FilePath $setup -Wait -PassThru -ArgumentList @(
        'modify', '--installPath', "`"$buildTools`"",
        '--add', 'Microsoft.VisualStudio.Workload.VCTools',
        '--add', $vcTools,
        '--add', 'Microsoft.VisualStudio.Component.VC.Tools.ARM64',
        '--includeRecommended', '--quiet', '--norestart')
    if ($modify.ExitCode -notin 0, 3010) { throw "The Visual Studio Installer failed: $($modify.ExitCode)" }
}

# Heion ships x64 only: Servo and GStreamer have no Windows on ARM build yet,
# and Windows 11 on ARM runs the x64 package under emulation. On an ARM64
# machine, use the x64 toolchain, so rustc and every build script run as x64
# and load the x64 libclang, exactly as on CI.
$Triple = 'x86_64-pc-windows-msvc'
if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') {
    Say 'Windows on ARM: building the x64 Heion under emulation'
    $env:Path += ";$env:USERPROFILE\.cargo\bin"
    rustup set default-host $Triple
    if ($LASTEXITCODE -ne 0) { throw 'rustup could not switch to the x64 toolchain' }
}
$env:Path += ";$env:USERPROFILE\.cargo\bin;${env:ProgramFiles(x86)}\NSIS"

git config --system core.longpaths true
git config --system core.autocrlf false
# A shared folder belongs to another owner as far as Git can tell.
git config --global --replace-all safe.directory '*'

New-Item -ItemType Directory -Force -Path $Root | Out-Null
$env:CARGO_TARGET_DIR = Join-Path $Root 't'
$env:CARGO_NET_GIT_FETCH_WITH_CLI = 'true'
$env:CMAKE_POLICY_VERSION_MINIMUM = '3.5'
$env:RUST_BACKTRACE = '1'

$llvm = Join-Path $Root 'llvm'
if (-not (Test-Path "$llvm\bin\libclang.dll")) {
    Say "Installing LLVM $LlvmVersion"
    $exe = Join-Path $env:TEMP 'llvm-installer.exe'
    Invoke-WebRequest "https://github.com/llvm/llvm-project/releases/download/llvmorg-$LlvmVersion/LLVM-$LlvmVersion-win64.exe" -OutFile $exe
    if ((Get-FileHash -Algorithm SHA256 $exe).Hash -ne $LlvmSha256) { throw 'LLVM installer checksum mismatch' }
    $install = Start-Process -FilePath $exe -ArgumentList @('/S', "/D=$llvm") -Wait -PassThru
    if ($install.ExitCode -ne 0) { throw "LLVM installation failed: $($install.ExitCode)" }
}
$env:LIBCLANG_PATH = "$llvm\bin"
$env:Path = "$llvm\bin;$env:Path"

$moztools = Join-Path $env:CARGO_TARGET_DIR "dependencies\moztools"
if (-not (Test-Path "$moztools\$MoztoolsVersion")) {
    Say 'Fetching moztools'
    New-Item -ItemType Directory -Force -Path $moztools | Out-Null
    Invoke-WebRequest "$BuildDeps/moztools-$MoztoolsVersion.zip" -OutFile "$moztools\moztools.zip"
    Expand-Archive "$moztools\moztools.zip" -DestinationPath $moztools -Force
    if (Test-Path "$moztools\moztools-$MoztoolsVersion") {
        Move-Item "$moztools\moztools-$MoztoolsVersion" "$moztools\$MoztoolsVersion"
    }
}

$checkout = Join-Path $Root 'heion'
if (-not (Test-Path "$checkout\.git")) {
    Say "Cloning $Source"
    git clone $Source $checkout
}
Push-Location $checkout
try {
    Say "Checking out $Ref"
    git fetch --tags --force $Source "+refs/heads/*:refs/remotes/source/*"
    $commit = git rev-parse --verify --quiet "source/$Ref^{commit}"
    if (-not $commit) { $commit = git rev-parse --verify "$Ref^{commit}" }
    git checkout --force --detach $commit
    Write-Host "    $(git log -1 --oneline)"

    # The copy that started this run may be older than the one just checked
    # out: GitHub's raw files are cached for minutes after a push. Hand over
    # to the checked-out script, so every step runs as committed.
    if (-not $FromCheckout) {
        $script = Join-Path $checkout 'scripts\windows\vm-build.ps1'
        Say 'Continuing with the checked-out build script'
        $forward = foreach ($parameter in $PSBoundParameters.GetEnumerator()) {
            if ($parameter.Value -is [switch]) {
                if ($parameter.Value) { "-$($parameter.Key)" }
            } else {
                "-$($parameter.Key)"
                "$($parameter.Value)"
            }
        }
        & powershell -NoProfile -ExecutionPolicy Bypass -File $script @forward -FromCheckout
        exit $LASTEXITCODE
    }

    Say 'Installing the pinned Rust toolchain'
    # On ARM64 the toolchain is x64's, which rustup installs only when told:
    # Windows 11 runs it under emulation.
    $toolchainArgs = @('toolchain', 'install', '--profile', 'minimal')
    if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { $toolchainArgs += '--force-non-host' }
    rustup @toolchainArgs
    if ($LASTEXITCODE -ne 0) { throw 'rustup failed' }

    # The same preparation CI runs through Git Bash: Servo upstream main and
    # the fork's main, merged and patched into ..\servo and ..\servo-stylo.
    Say 'Preparing Servo from the newest upstream and fork main'
    $bash = Join-Path $env:ProgramFiles 'Git\bin\bash.exe'
    # The real Python, not the Microsoft Store placeholders in WindowsApps:
    # those answer to python and python3 too, and do nothing useful.
    $python = Get-Command python.exe, py.exe -All -ErrorAction SilentlyContinue |
        Where-Object { $_.Source -notlike '*\WindowsApps\*' } |
        Select-Object -First 1
    if (-not $python) { throw 'Python is not on PATH. Open a new elevated PowerShell and run this again.' }
    $env:HEION_PYTHON = $python.Source
    $env:HEION_PYTHON_ARGS = if ($python.Name -eq 'py.exe') { '-3' } else { '' }
    Write-Host "    Python: $($python.Source)"
    $env:HEION_PREPARE_LOG = Join-Path $Root 'prepare-servo.log'

    $gstreamer = $null
    if ($Media) {
        Say 'Installing GStreamer, and building its streaming library'
        $gstreamer = Join-Path $env:CARGO_TARGET_DIR 'dependencies\gstreamer-sdk'
        $mse = Join-Path $env:CARGO_TARGET_DIR 'dependencies\gstreamer-mse'
        & scripts\windows\install-gstreamer.ps1 -Destination $gstreamer
        & scripts\windows\build-gstreamer-mse.ps1 -GStreamerRoot $gstreamer -Output $mse
        $env:GSTREAMER_1_0_ROOT_MSVC_X86_64 = $gstreamer
        $env:Path = "$gstreamer\bin;$env:Path"
        if ($Features) { $Features += ',media-source' } else { $Features = 'media-source' }
    }

    $prepare = @'
set -euo pipefail
# Every line of this step, and which command failed, in prepare-servo.log.
exec > >(tee "$(cygpath -u "$HEION_PREPARE_LOG")") 2>&1
trap 'echo "failed (exit $?) at line $LINENO: $BASH_COMMAND" >&2' ERR
# A function wins over PATH, so the Store placeholder named python3 never runs.
HEION_PYTHON="$(cygpath -u "$HEION_PYTHON")"
export HEION_PYTHON
python3() { "$HEION_PYTHON" ${HEION_PYTHON_ARGS:+"$HEION_PYTHON_ARGS"} "$@"; }
export -f python3
echo "python3 is $(python3 --version 2>&1) at $HEION_PYTHON"
eval "$(scripts/prepare-servo.sh --resolve | sed 's/^upstream=/export HEION_SERVO_UPSTREAM=/; s/^fork=/export HEION_SERVO_FORK=/')"
echo "Servo upstream $HEION_SERVO_UPSTREAM, fork $HEION_SERVO_FORK"
scripts/prepare-servo.sh ../servo
source scripts/lib/common.sh
heion_resolve_servo ../servo x86_64-pc-windows-msvc
'@
    # Through a file with LF endings: Windows PowerShell mangles quotes in a
    # native command's arguments, and bash chokes on a carriage return.
    $prepareFile = Join-Path $Root 'prepare-servo.sh'
    [IO.File]::WriteAllText($prepareFile, ($prepare -replace "`r`n", "`n"))
    & $bash $prepareFile
    if ($LASTEXITCODE -ne 0) { throw "Preparing Servo failed; see $Root\prepare-servo.log" }

    Say "Building and packaging ($CargoProfile)"
    $dist = Join-Path $Root 'dist'
    if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
    $packageArgs = @('-CargoProfile', $CargoProfile, '-Output', $dist, '-Target', $Triple)
    if ($Features) { $packageArgs += @('-Features', $Features) }
    if ($Installer) { $packageArgs += '-Installer' }
    if ($gstreamer) {
        $packageArgs += @('-GStreamerRoot', $gstreamer, '-MseLibrary', "$mse\gstmse-1.0-0.dll")
    }
    & pwsh -NoProfile -File scripts\package-windows.ps1 @packageArgs
    if ($LASTEXITCODE -ne 0) { throw 'Packaging failed' }

    if ($Mica) { $env:HEION_MICA = '1' }
    $stage = Get-ChildItem $dist -Directory | Select-Object -First 1
    $exe = Join-Path $stage.FullName 'Heion.exe'
    if (-not $NoSmoke) {
        Say 'Launching the package'
        $smokeArgs = @('-Exe', $exe, '-Screenshot', (Join-Path $dist 'smoke.png'))
        if ($Media) { $smokeArgs += '-Media' }
        & pwsh -NoProfile -File scripts\smoke-windows-package.ps1 @smokeArgs
        if ($LASTEXITCODE -ne 0) { throw "The smoke test failed; see $dist\smoke.png" }
    }
    if ($Run) {
        Say 'Opening Heion'
        $env:HEION_PROFILE = 'vm-test'
        Start-Process -FilePath $exe
    }
    Say "Done: $dist"
    Get-ChildItem $dist | Format-Table Name, Length
} finally {
    Pop-Location
}
