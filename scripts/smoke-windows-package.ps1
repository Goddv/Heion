<#
.SYNOPSIS
    Start a packaged Heion and check that it opens its window and keeps running.

.DESCRIPTION
    The Windows counterpart of scripts/smoke-linux-package.sh. It loads a
    local page, waits up to a minute for a visible window titled "Heion", then
    checks the process is still alive ten seconds later. With -Screenshot it
    saves a picture of the screen, which is the only way to see from a CI log
    what the window actually drew.

    It uses whatever profile the user account has. Run it on a CI runner or a
    throwaway VM, not on a machine whose Heion profile matters.

.PARAMETER Exe
    The Heion.exe to start, normally the one inside the staged package.

.PARAMETER AppId
    Instead of -Exe, an installed package's application, as
    PackageFamilyName!App: started through shell:AppsFolder, as the Start
    menu starts it.

.PARAMETER Screenshot
    Where to save a PNG of the screen once the window is up.

.EXAMPLE
    pwsh scripts/smoke-windows-package.ps1 -Exe dist\Heion-0.2.6.1-windows-x64\Heion.exe
#>
[CmdletBinding()]
param(
    [string] $Exe = '',
    [string] $AppId = '',
    [string] $Screenshot = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not $Exe -and -not $AppId) { throw 'pass -Exe or -AppId' }
if ($Exe) {
    if (-not (Test-Path $Exe)) { throw "no Heion at $Exe" }
    $Exe = (Resolve-Path $Exe).Path
}

$work = Join-Path ([IO.Path]::GetTempPath()) "heion-smoke-$PID"
New-Item -ItemType Directory -Force -Path $work | Out-Null
$page = Join-Path $work 'test.html'
@'
<!doctype html><meta charset="utf-8"><title>Heion package smoke test</title>
<p>Servo loaded the packaged browser.</p>
'@ | Set-Content -Encoding utf8 $page
$url = ([Uri] $page).AbsoluteUri

$log = Join-Path $work 'heion.log'
$err = Join-Path $work 'heion.err.log'
if ($Exe) {
    Write-Host "==> starting $Exe $url"
    $app = Start-Process -FilePath $Exe -ArgumentList $url -PassThru `
        -RedirectStandardOutput $log -RedirectStandardError $err
} else {
    # Explorer starts a packaged app and hands back nothing, so the process
    # is found by name. Nothing else called Heion runs on a test machine.
    Write-Host "==> starting shell:AppsFolder\$AppId"
    Start-Process -FilePath 'explorer.exe' -ArgumentList "shell:AppsFolder\$AppId"
    $app = $null
    for ($attempt = 0; $attempt -lt 30 -and -not $app; $attempt++) {
        Start-Sleep -Seconds 1
        $app = Get-Process -Name Heion -ErrorAction SilentlyContinue | Select-Object -First 1
    }
    if (-not $app) { throw "the installed package did not start a Heion process" }
    Write-Host "    running from $($app.Path)"
}

function Show-Logs {
    foreach ($file in @($log, $err)) {
        if ((Test-Path $file) -and (Get-Item $file).Length -gt 0) {
            Write-Host "---- $(Split-Path -Leaf $file)"
            Get-Content $file -Tail 80 | Write-Host
        }
    }
}

try {
    $opened = $false
    for ($attempt = 0; $attempt -lt 60; $attempt++) {
        Start-Sleep -Seconds 1
        $app.Refresh()
        if ($app.HasExited) {
            throw "Heion exited with $($app.ExitCode) before it opened a window"
        }
        # The window is created hidden and shown once the first frame is
        # themed, so a main window handle means it got that far.
        if ($app.MainWindowHandle -ne [IntPtr]::Zero -and $app.MainWindowTitle -eq 'Heion') {
            $opened = $true
            break
        }
    }
    if (-not $opened) { throw 'Heion did not open a window within 60 seconds' }

    # Long enough for the engine to load the page and draw the chrome, which
    # is where a missing ANGLE DLL or GL context has failed before.
    Start-Sleep -Seconds 10
    $app.Refresh()
    if ($app.HasExited) {
        throw "Heion opened its window and then exited with $($app.ExitCode)"
    }

    if ($Screenshot) {
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
        $bitmap.Save($Screenshot, [System.Drawing.Imaging.ImageFormat]::Png)
        $graphics.Dispose()
        $bitmap.Dispose()
        Write-Host "    screenshot at $Screenshot"
    }
    Write-Host 'Packaged Heion opened its window and kept running'
} finally {
    if (-not $app.HasExited) {
        Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue
        $app.WaitForExit(10000) | Out-Null
    }
    Show-Logs
}
