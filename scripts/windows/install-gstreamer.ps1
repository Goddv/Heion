<#
.SYNOPSIS
    Unpack the GStreamer SDK that Windows builds of Heion use.

.DESCRIPTION
    The official MSVC build, runtime and development files together, checked
    against its published checksum. The installer runs in its portable mode:
    it writes the files to -Destination and nothing else, no registry entry,
    no environment variable and no uninstaller. An SDK that is already there
    is kept.

.PARAMETER Destination
    Where the SDK goes: its bin, lib and include directories end up here.
#>
[CmdletBinding()]
param([Parameter(Mandatory)] [string] $Destination)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$Version = '1.28.10'
$Sha256 = '7c43ad886d746267f818e84aeaddafca1f7d41099a35ef0762b7bef181d3df11'
$Name = "gstreamer-1.0-msvc-x86_64-$Version.exe"
$Url = "https://gstreamer.freedesktop.org/data/pkg/windows/$Version/msvc/$Name"

$marker = Join-Path $Destination ".heion-gstreamer-$Version"
if (Test-Path $marker) {
    Write-Host "==> GStreamer $Version is already in $Destination"
    exit 0
}
if (Test-Path $Destination) {
    throw "$Destination holds something other than GStreamer $Version; remove it first"
}

$installer = Join-Path ([IO.Path]::GetTempPath()) $Name
Write-Host "==> downloading $Name"
# curl rather than Invoke-WebRequest, for its retries: half a gigabyte.
& curl.exe -fLsS --retry 5 --retry-delay 2 --retry-all-errors -o $installer $Url
if ($LASTEXITCODE -ne 0) { throw "could not download $Url" }
$found = (Get-FileHash -Algorithm SHA256 $installer).Hash
if ($found -ne $Sha256) { throw "$Name has the checksum $found, not $Sha256" }

Write-Host "==> unpacking to $Destination"
$log = Join-Path ([IO.Path]::GetTempPath()) 'heion-gstreamer.log'
$run = Start-Process -FilePath $installer -Wait -PassThru -ArgumentList @(
    '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-', '/ALLUSERS',
    '/PORTABLE=1', '/TYPE=devel', "/DIR=`"$Destination`"", "/LOG=`"$log`"")
$needed = @('bin\gstreamer-1.0-0.dll', 'bin\pkg-config.exe', 'bin\glib-mkenums',
    'lib\gstmse-1.0.lib', 'lib\pkgconfig\gstreamer-mse-1.0.pc', 'lib\gstreamer-1.0\gstmse.dll')
$missing = @($needed | Where-Object { -not (Test-Path (Join-Path $Destination $_)) })
if ($run.ExitCode -ne 0 -or $missing) {
    if (Test-Path $log) { Get-Content $log -Tail 40 | Write-Host }
    throw "GStreamer's installer ended with $($run.ExitCode); missing: $($missing -join ', ')"
}
Remove-Item $installer -Force
New-Item -ItemType File -Path $marker | Out-Null
Write-Host "    GStreamer $Version is in $Destination"
