<#
.SYNOPSIS
    Start a packaged Heion and check that it opens its window and keeps running.

.DESCRIPTION
    The Windows counterpart of scripts/smoke-linux-package.sh. It loads a
    local page, waits up to three minutes for a visible window titled "Heion", then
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

.PARAMETER Media
    With -Exe: also check that the engine streams H.264 and VP9, which it does
    only when every GStreamer plugin it asks for came with the package.

.PARAMETER Screenshot
    Where to save a PNG of the screen once the window is up.

.EXAMPLE
    pwsh scripts/smoke-windows-package.ps1 -Exe dist\Heion-0.2.6.1-windows-x64\Heion.exe
#>
[CmdletBinding()]
param(
    [string] $Exe = '',
    [string] $AppId = '',
    [switch] $Media,
    [string] $Screenshot = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if (-not $Exe -and -not $AppId) { throw 'pass -Exe or -AppId' }
if ($Media -and -not $Exe) { throw '-Media needs -Exe: an app started from Start is given no page' }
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
<script>
const video = document.createElement('video');
const streams = ['video/mp4; codecs="avc1.64001e, mp4a.40.2"', 'video/webm; codecs="vp9, opus"'].every(type =>
  video.canPlayType(type) && 'MediaSource' in window && MediaSource.isTypeSupported(type));
document.title += streams ? ' with streaming' : ' without streaming';
</script>
'@ | Set-Content -Encoding utf8 $page
$url = ([Uri] $page).AbsoluteUri

$log = Join-Path $work 'heion.log'
$err = Join-Path $work 'heion.err.log'
# Heion's log and the engine's, on stderr, which is captured below: a release
# build has no console, so this is the only place they go.
$env:RUST_LOG = 'info'
$env:RUST_BACKTRACE = '1'

# Every top-level window a process owns, visible or not: what a check that
# only asks .NET for the "main window" cannot see.
Add-Type -Namespace HeionSmoke -Name Windows -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc callback, IntPtr data);
public delegate bool EnumProc(IntPtr window, IntPtr data);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr window, System.Text.StringBuilder text, int length);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr window, System.Text.StringBuilder text, int length);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out RECT rect);
[StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
'@

function Get-ProcessWindows {
    param([int] $ProcessId)
    $found = [Collections.Generic.List[object]]::new()
    $callback = [HeionSmoke.Windows+EnumProc] {
        param($window, $data)
        [uint32] $owner = 0
        [void] [HeionSmoke.Windows]::GetWindowThreadProcessId($window, [ref] $owner)
        if ($owner -eq $ProcessId) {
            $title = [Text.StringBuilder]::new(256)
            $class = [Text.StringBuilder]::new(256)
            [void] [HeionSmoke.Windows]::GetWindowText($window, $title, 256)
            [void] [HeionSmoke.Windows]::GetClassName($window, $class, 256)
            $rect = [HeionSmoke.Windows+RECT]::new()
            [void] [HeionSmoke.Windows]::GetWindowRect($window, [ref] $rect)
            $found.Add([pscustomobject] @{
                Title   = $title.ToString()
                Class   = $class.ToString()
                Visible = [HeionSmoke.Windows]::IsWindowVisible($window)
                Rect    = "$($rect.Left),$($rect.Top) $($rect.Right - $rect.Left)x$($rect.Bottom - $rect.Top)"
            })
        }
        $true
    }
    [void] [HeionSmoke.Windows]::EnumWindows($callback, [IntPtr]::Zero)
    $found
}

function Save-Screenshot {
    param([string] $Path)
    if (-not $Path) { return }
    try {
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
        $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
        $graphics.Dispose()
        $bitmap.Dispose()
        Write-Host "    screenshot at $Path"
    } catch {
        Write-Host "    no screenshot: $_"
    }
}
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
            Get-Content $file -Tail 300 | Write-Host
        }
    }
}

try {
    $opened = $false
    # Three minutes: the first start of a build with media scans every
    # GStreamer plugin beside the exe, a few hundred DLLs, before the engine
    # is up, and a CI runner is not quick about it.
    for ($attempt = 0; $attempt -lt 180; $attempt++) {
        Start-Sleep -Seconds 1
        $app.Refresh()
        if ($app.HasExited) {
            throw "Heion exited with $($app.ExitCode) before it opened a window"
        }
        # The window is created hidden and shown once the first frame is
        # themed, so a visible window titled Heion means it got that far. Once
        # a page loads, the title becomes "page — Heion".
        if (Get-ProcessWindows $app.Id | Where-Object {
                $_.Visible -and ($_.Title -eq 'Heion' -or $_.Title.EndsWith(' — Heion'))
            }) {
            $opened = $true
            break
        }
    }
    if (-not $opened) {
        Write-Host "---- windows of process $($app.Id), $([int] $app.TotalProcessorTime.TotalSeconds) s of CPU so far"
        Get-ProcessWindows $app.Id | Format-Table -AutoSize | Out-String -Width 200 | Write-Host
        if ($Screenshot) { Save-Screenshot ([IO.Path]::ChangeExtension($Screenshot, '.failed.png')) }
        throw 'Heion did not open a window within three minutes'
    }

    # Long enough for the engine to load the page and draw the chrome, which
    # is where a missing ANGLE DLL or GL context has failed before.
    Start-Sleep -Seconds 10
    $app.Refresh()
    if ($app.HasExited) {
        throw "Heion opened its window and then exited with $($app.ExitCode)"
    }

    if ($Media) {
        $titles = @()
        for ($attempt = 0; $attempt -lt 60; $attempt++) {
            $titles = @(Get-ProcessWindows $app.Id | Where-Object Visible | ForEach-Object Title)
            if ($titles -match ' with(out)? streaming') { break }
            Start-Sleep -Seconds 1
        }
        if (-not ($titles -match ' with streaming')) {
            Save-Screenshot $Screenshot
            throw "the packaged Heion does not stream video; its windows: $($titles -join ', ')"
        }
        Write-Host '    streams H.264 and VP9'
    }

    Save-Screenshot $Screenshot
    Write-Host 'Packaged Heion opened its window and kept running'
} finally {
    if (-not $app.HasExited) {
        Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue
        $app.WaitForExit(10000) | Out-Null
    }
    Show-Logs
}
