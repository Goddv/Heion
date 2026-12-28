<#
.SYNOPSIS
    Build GStreamer's Media Source and Play libraries for Windows with Heion's patch.

.DESCRIPTION
    The Windows counterpart of scripts/build-gstreamer-mse.sh. It builds both
    libraries from the gst-plugins-bad release tarball against an SDK from
    install-gstreamer.ps1. The engine links to the SDK's import libraries and
    package-windows.ps1 ships the patched DLLs together (-MseLibrary).

    Needs Visual Studio's C++ tools, Git and Python: python on PATH, or the
    one HEION_PYTHON names. A pair built before from the same inputs is kept.

.PARAMETER GStreamerRoot
    The SDK's directory.

.PARAMETER Output
    The directory that receives gstmse-1.0-0.dll and gstplay-1.0-0.dll.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $GStreamerRoot,
    [Parameter(Mandatory)] [string] $Output
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Version = '1.28.10'
$Sha256 = 'd1f977b31a955f2e4056bf76e4140aedb6514dd4ac6cf827677053b6778b37ae'
$Name = "gst-plugins-bad-$Version"
$MseLibrary = 'gstmse-1.0-0.dll'
$PlayLibrary = 'gstplay-1.0-0.dll'

function Invoke-Tool {
    param([string] $What, [scriptblock] $Command)
    & $Command
    if ($LASTEXITCODE -ne 0) { throw "$What failed with $LASTEXITCODE" }
}

$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$patch = Join-Path $repo "patches\gstreamer\$Version-media-source.patch"
$GStreamerRoot = (Resolve-Path $GStreamerRoot).Path
New-Item -ItemType Directory -Force -Path $Output | Out-Null
$Output = (Resolve-Path $Output).Path

$inputs = Join-Path $Output 'build-inputs.txt'
$fingerprint = @(
    (Get-FileHash -Algorithm SHA256 $PSCommandPath).Hash
    (Get-FileHash -Algorithm SHA256 $patch).Hash
    (Get-FileHash -Algorithm SHA256 (Join-Path $GStreamerRoot 'bin\gstreamer-1.0-0.dll')).Hash
) -join ' '
if ((Test-Path -LiteralPath "$Output\$MseLibrary" -PathType Leaf) -and
    (Test-Path -LiteralPath "$Output\$PlayLibrary" -PathType Leaf) -and (Test-Path $inputs) -and
    (Get-Content $inputs -Raw).Trim() -eq $fingerprint) {
    Write-Host "==> $MseLibrary and $PlayLibrary are already built in $Output"
    exit 0
}

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path $vswhere)) { throw 'Visual Studio is not installed' }
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 `
    -property installationPath | Select-Object -First 1
if (-not $vs) { throw "Visual Studio's C++ tools are not installed" }
$python = if ($env:HEION_PYTHON) { $env:HEION_PYTHON } else { 'python' }

$work = Join-Path ([IO.Path]::GetTempPath()) "heion-mse-$PID"
New-Item -ItemType Directory -Path $work | Out-Null

Write-Host "==> building $MseLibrary and $PlayLibrary $Version with Heion's patch"
$archive = Join-Path $work "$Name.tar.xz"
Invoke-Tool 'downloading gst-plugins-bad' {
    & curl.exe -fLsS --retry 5 --retry-delay 2 --retry-all-errors -o $archive `
        "https://gstreamer.freedesktop.org/src/gst-plugins-bad/$Name.tar.xz"
}
$found = (Get-FileHash -Algorithm SHA256 $archive).Hash
if ($found -ne $Sha256) { throw "$Name.tar.xz has the checksum $found, not $Sha256" }
# Python unpacks it: whether Windows' tar reads xz depends on the release, and
# Git's may come first on PATH.
Invoke-Tool 'unpacking gst-plugins-bad' {
    & $python -c "import sys, tarfile; tarfile.open(sys.argv[1]).extractall(sys.argv[2], filter='data')" $archive $work
}

# The patch is written against the monorepo; -p3 strips its subproject prefix.
# Its lines end in LF, whatever Git made of them in the checkout.
$source = Join-Path $work $Name
$playSource = Join-Path $source 'gst-libs\gst\play\gstplay.c'
$originalPlay = (Get-FileHash -LiteralPath $playSource).Hash
$lf = Join-Path $work 'media-source.patch'
[IO.File]::WriteAllText($lf, [IO.File]::ReadAllText($patch).Replace("`r`n", "`n"))
Push-Location $source
try {
    Invoke-Tool 'applying the patch' { & git -c core.autocrlf=false apply -p3 $lf }
} finally {
    Pop-Location
}
# git apply skips a file it takes to be outside its repository and says
# nothing, so see that the patch is really in.
if ((Get-FileHash -LiteralPath $playSource).Hash -eq $originalPlay -or
    -not (Select-String -Quiet -SimpleMatch 'append_with_seqnum' "$source\gst-libs\gst\mse\gstappendpipeline.c")) {
    throw "the patch did not apply in $source"
}

Invoke-Tool 'making a Python environment' { & $python -m venv "$work\venv" }
Invoke-Tool 'installing Meson' {
    & "$work\venv\Scripts\python.exe" -m pip install --quiet --disable-pip-version-check 'meson==1.9.1' 'ninja==1.13.0'
}

# The SDK's glib-mkenums names the Python of the machine it was built on.
$forward = { param($path) $path.Replace('\', '/') }
$native = Join-Path $work 'native.ini'
[IO.File]::WriteAllText($native, @"
[binaries]
glib-mkenums = ['$(& $forward "$work\venv\Scripts\python.exe")', '$(& $forward "$GStreamerRoot\bin\glib-mkenums")']

"@)

# In a batch file, so Visual Studio's environment ends with it. x64 tools by
# name: on an ARM64 machine Meson would pick ARM64's. PKG_CONFIG is the SDK's
# own, whatever else on PATH has that name.
$batch = Join-Path $work 'build.cmd'
[IO.File]::WriteAllText($batch, @"
@echo off
call "$vs\VC\Auxiliary\Build\vcvars64.bat" || exit /b 1
set "PATH=$work\venv\Scripts;%PATH%;$GStreamerRoot\bin"
set "PKG_CONFIG=$GStreamerRoot\bin\pkg-config.exe"
set "PKG_CONFIG_PATH=$GStreamerRoot\lib\pkgconfig"
set "CC=cl"
set "CXX=cl"
meson setup "$work\build" "$source" --native-file "$native" --buildtype=release -Db_ndebug=if-release -Dauto_features=disabled -Dmse=enabled -Dtests=disabled -Dexamples=disabled -Ddoc=disabled -Dnls=disabled -Dintrospection=disabled || exit /b 1
meson compile -C "$work\build" gstmse-1.0:shared_library gstplay-1.0:shared_library || exit /b 1
"@.Replace("`r`n", "`n").Replace("`n", "`r`n"))
Invoke-Tool "building $MseLibrary and $PlayLibrary" { & cmd.exe /d /c $batch }

Copy-Item "$work\build\gst-libs\gst\mse\$MseLibrary" $Output -Force
Copy-Item "$work\build\gst-libs\gst\play\$PlayLibrary" $Output -Force
[IO.File]::WriteAllText($inputs, "$fingerprint`n")
Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
Write-Host "    $Output\$MseLibrary"
Write-Host "    $Output\$PlayLibrary"
