# UiHarness: drive a running Windows app the way a person does, and read back
# what Windows and a screen reader make of it.
#
#   - real keystrokes (SendInput), only ever into the app under test;
#   - the real Japanese IME of the user (layout 0411, opened in hiragana mode) and other IMEs;
#   - UI Automation to read text fields, carets and labels;
#   - NVDA (portable), with what it speaks read from its log.
#
# It works on any app with a UI Automation tree; nothing here is specific to
# Slint. See README.md next to this file.

Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

if (-not ('UiHarness.Native5' -as [type])) {
    Add-Type -Namespace UiHarness -Name Native5 -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)]
public struct KEYBDINPUT { public ushort wVk; public ushort wScan; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
[StructLayout(LayoutKind.Sequential)]
public struct MOUSEINPUT { public int dx; public int dy; public uint mouseData; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
[StructLayout(LayoutKind.Explicit)]
public struct INPUTUNION { [FieldOffset(0)] public MOUSEINPUT mi; [FieldOffset(0)] public KEYBDINPUT ki; }
[StructLayout(LayoutKind.Sequential)]
public struct INPUT { public uint type; public INPUTUNION u; }

[DllImport("user32.dll", SetLastError = true)] public static extern uint SendInput(uint count, INPUT[] inputs, int size);
[DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint mapType);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hwnd, int command);
[DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hwnd);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint processId);
[DllImport("user32.dll")] public static extern IntPtr GetKeyboardLayout(uint threadId);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr LoadKeyboardLayout(string id, uint flags);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr wParam, IntPtr lParam);
[DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr hwnd, uint message, IntPtr wParam, IntPtr lParam);
[DllImport("imm32.dll")] public static extern IntPtr ImmGetDefaultIMEWnd(IntPtr hwnd);
[DllImport("user32.dll")] public static extern bool AttachThreadInput(uint from, uint to, bool attach);
[DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr hwnd);
[DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();

// The process that owns the foreground window.
public static uint ForegroundProcess() {
    uint owner;
    GetWindowThreadProcessId(GetForegroundWindow(), out owner);
    return owner;
}

// Every key press goes through here: a key goes DOWN only while the foreground window
// belongs to the app under test. (A key that is already down is always released, so a
// modifier can never be left stuck in another window.)
static void Guard(uint targetProcess, bool down) {
    if (down && ForegroundProcess() != targetProcess) {
        throw new InvalidOperationException("the app under test is not in the foreground; no key was sent");
    }
}

// Brings a window to the front without sending any input: the calling thread attaches to
// the foreground thread's input queue, which is what lets SetForegroundWindow succeed.
public static bool Activate(IntPtr hwnd) {
    uint ignored;
    uint foregroundThread = GetWindowThreadProcessId(GetForegroundWindow(), out ignored);
    uint thisThread = GetCurrentThreadId();
    bool attached = foregroundThread != 0 && foregroundThread != thisThread && AttachThreadInput(thisThread, foregroundThread, true);
    if (IsIconic(hwnd)) { ShowWindow(hwnd, 9); }
    BringWindowToTop(hwnd);
    bool done = SetForegroundWindow(hwnd);
    if (attached) { AttachThreadInput(thisThread, foregroundThread, false); }
    return done;
}

public static void Key(uint targetProcess, ushort vk, bool down, bool extended) {
    Guard(targetProcess, down);
    INPUT[] inputs = new INPUT[1];
    inputs[0].type = 1;
    inputs[0].u.ki.wVk = vk;
    inputs[0].u.ki.wScan = (ushort)MapVirtualKey(vk, 0);
    inputs[0].u.ki.dwFlags = (down ? 0u : 2u) | (extended ? 1u : 0u);
    SendInput(1, inputs, Marshal.SizeOf(typeof(INPUT)));
}
[StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
[StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
public delegate bool EnumWindowsProc(IntPtr hwnd, IntPtr lparam);
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr lparam);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hwnd, System.Text.StringBuilder name, int count);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
[DllImport("user32.dll")] public static extern bool UnloadKeyboardLayout(IntPtr layout);
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int cx, int cy, uint flags);

[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);

// The screen rectangle (left, top, right, bottom) of the first shown top-level window of
// one of the classes, whatever process owns it; null when none is shown.
public static int[] ShownWindowRect(string[] classNames) {
    int[] found = null;
    EnumWindows((hwnd, lparam) => {
        if (!IsWindowVisible(hwnd)) return true;
        var name = new System.Text.StringBuilder(256);
        GetClassName(hwnd, name, 256);
        if (Array.IndexOf(classNames, name.ToString()) < 0) return true;
        RECT rect;
        GetWindowRect(hwnd, out rect);
        if (rect.Right - rect.Left < 2) return true;
        found = new int[] { rect.Left, rect.Top, rect.Right, rect.Bottom };
        return false;
    }, IntPtr.Zero);
    return found;
}

[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT point);
[DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);

// A mouse button press and release at a screen point. Like the keys, it is refused unless
// the app under test is in the foreground, and also unless the window under that point is
// the app's: a click never lands on something else.
public static void Click(uint targetProcess, int x, int y, bool right) {
    POINT point; point.X = x; point.Y = y;
    uint owner;
    GetWindowThreadProcessId(GetAncestor(WindowFromPoint(point), 2), out owner);
    if (ForegroundProcess() != targetProcess || owner != targetProcess) {
        throw new InvalidOperationException("the point to click is not on the app under test; no click was sent");
    }
    // As a hand does it: the pointer arrives, then the button goes down. A press in the same
    // instant as the jump is lost by a Slint popup that has not yet seen the pointer.
    MoveTo(targetProcess, x, y);
    System.Threading.Thread.Sleep(80);
    INPUT[] inputs = new INPUT[2];
    inputs[0].type = 0; inputs[0].u.mi.dwFlags = right ? 0x0008u : 0x0002u;
    inputs[1].type = 0; inputs[1].u.mi.dwFlags = right ? 0x0010u : 0x0004u;
    SendInput(2, inputs, Marshal.SizeOf(typeof(INPUT)));
}

// Moves the mouse pointer to a screen point, under the same guard as a click.
public static void MoveTo(uint targetProcess, int x, int y) {
    POINT point; point.X = x; point.Y = y;
    uint owner;
    GetWindowThreadProcessId(GetAncestor(WindowFromPoint(point), 2), out owner);
    if (ForegroundProcess() != targetProcess || owner != targetProcess) {
        throw new InvalidOperationException("the point to move to is not on the app under test; the pointer was not moved");
    }
    SetCursorPos(x, y);
    // A one-pixel nudge and back, so the app sees pointer movement and not only a new position.
    INPUT[] inputs = new INPUT[2];
    inputs[0].type = 0; inputs[0].u.mi.dx = 1; inputs[0].u.mi.dwFlags = 0x0001u;
    inputs[1].type = 0; inputs[1].u.mi.dx = -1; inputs[1].u.mi.dwFlags = 0x0001u;
    SendInput(2, inputs, Marshal.SizeOf(typeof(INPUT)));
}

// Presses the left button at one screen point, moves to another in steps and lets go: a
// drag. Both points have to be on the app under test, and the button always comes up
// again, also when the guard stops the drag half way.
public static void Drag(uint targetProcess, int x1, int y1, int x2, int y2) {
    MoveTo(targetProcess, x1, y1);
    System.Threading.Thread.Sleep(80);
    INPUT[] button = new INPUT[1];
    button[0].type = 0; button[0].u.mi.dwFlags = 0x0002u;
    SendInput(1, button, Marshal.SizeOf(typeof(INPUT)));
    try {
        const int steps = 24;
        for (int step = 1; step <= steps; step++) {
            System.Threading.Thread.Sleep(20);
            MoveTo(targetProcess, x1 + (x2 - x1) * step / steps, y1 + (y2 - y1) * step / steps);
        }
        System.Threading.Thread.Sleep(150);
    } finally {
        button[0].u.mi.dwFlags = 0x0004u;
        SendInput(1, button, Marshal.SizeOf(typeof(INPUT)));
    }
}

public static void Unicode(uint targetProcess, char ch, bool down) {
    Guard(targetProcess, down);
    INPUT[] inputs = new INPUT[1];
    inputs[0].type = 1;
    inputs[0].u.ki.wVk = 0;
    inputs[0].u.ki.wScan = ch;
    inputs[0].u.ki.dwFlags = 4u | (down ? 0u : 2u);
    SendInput(1, inputs, Marshal.SizeOf(typeof(INPUT)));
}
'@
}

$script:Results = New-Object System.Collections.ArrayList
$script:KeyDelayMs = 40
# A screen reader started by the harness is running: see Clear-HarnessModifiers.
$script:ScreenReaderActive = $false
$script:ModifierKeys = @(0x10, 0x11, 0x12, 0x5B)
$script:HeldBefore = @()
# After a chord with a modifier, how long the screen reader gets to pass the key on.
$script:ScreenReaderChordMs = 200

# --- results -----------------------------------------------------------------

function Reset-HarnessResults { $script:Results.Clear() | Out-Null }

# Records one check. Returns whether it passed.
function Assert-Harness {
    param([Parameter(Mandatory)][bool]$Condition, [Parameter(Mandatory)][string]$Name, [string]$Detail = '')
    $entry = [pscustomobject]@{ Passed = $Condition; Name = $Name; Detail = $Detail }
    $script:Results.Add($entry) | Out-Null
    $line = if ($Condition) { "PASS  $Name" } else { "FAIL  $Name" }
    if ($Detail -and -not $Condition) { $line += "`n        $Detail" }
    Write-Host $line
    return $Condition
}

# Long texts are shown by their last characters, where an edit at the end shows.
function Format-HarnessTail {
    param([string]$Text, [int]$Length = 60)
    $flat = $Text -replace "`r?`n", '
'
    if ($flat.Length -le $Length) { return $flat }
    return "...($($Text.Length) chars)..." + $flat.Substring($flat.Length - $Length)
}

function Assert-HarnessEqual {
    param($Actual, $Expected, [Parameter(Mandatory)][string]$Name)
    $detail = "expected <$(Format-HarnessTail $Expected)> but got <$(Format-HarnessTail $Actual)>"
    if ($Actual -is [string] -and $Expected -is [string] -and $Actual -cne $Expected) {
        # Where two long texts part ways says more than their ends.
        $at = 0
        while ($at -lt $Actual.Length -and $at -lt $Expected.Length -and $Actual[$at] -ceq $Expected[$at]) { $at++ }
        $from = [Math]::Max(0, $at - 12)
        $detail += "; they differ from character $at`: expected <$(Format-HarnessTail $Expected.Substring($from, [Math]::Min(40, $Expected.Length - $from)) 60)>, got <$(Format-HarnessTail $Actual.Substring($from, [Math]::Min(40, $Actual.Length - $from)) 60)>"
    }
    Assert-Harness -Condition ($Actual -ceq $Expected) -Name $Name -Detail $detail | Out-Null
}

# Records something that was observed but is not a pass or fail.
function Write-HarnessNote { param([string]$Text) Write-Host "NOTE  $Text"; $script:Results.Add([pscustomobject]@{ Passed = $null; Name = $Text; Detail = '' }) | Out-Null }

function Get-HarnessResults { , @($script:Results) }

# Prints the totals, writes the lines to $Path if given, and returns the number of failures.
function Complete-Harness {
    param([string]$Path)
    Exit-HarnessLock
    $failed = @($script:Results | Where-Object { $_.Passed -eq $false }).Count
    $passed = @($script:Results | Where-Object { $_.Passed -eq $true }).Count
    Write-Host "`n$passed passed, $failed failed"
    if ($Path) {
        $lines = $script:Results | ForEach-Object {
            if ($_.Passed -eq $true) { "PASS  $($_.Name)" }
            elseif ($_.Passed -eq $false) { "FAIL  $($_.Name)`n        $($_.Detail)" }
            else { "NOTE  $($_.Name)" }
        }
        $lines + "", "$passed passed, $failed failed" | Set-Content -Path $Path -Encoding UTF8
    }
    return $failed
}

# --- one run at a time ------------------------------------------------------------
#
# Real key presses go to whichever window is in front, so two harness runs on one desktop
# would type into each other. Every run therefore holds a machine-wide lock: a directory
# created with mkdir, which is atomic. Start-HarnessApp and Start-HarnessNvda take it;
# Stop-HarnessApp, Complete-Harness and the end of the PowerShell session release it.

$script:StaleLockMinutes = 10
$script:LockHeld = $false

function Get-HarnessLockPath {
    if ($env:UI_HARNESS_LOCK) { return $env:UI_HARNESS_LOCK }
    if (Test-Path 'D:\build') { return 'D:\build\ui-harness.lock' }
    return (Join-Path $env:TEMP 'ui-harness.lock')
}

# Takes the lock, waiting while another run holds it. The holder is named in holder.txt
# inside the lock directory. A lock is taken over only when its holder process can't be found
# AND the lock is more than ten minutes old: a run takes a few minutes, and one lane's
# process is not always visible to another's, so a missing process alone proves nothing.
function Enter-HarnessLock {
    param([string]$Lane = $env:UI_HARNESS_LANE, [int]$TimeoutSeconds = 1800)
    if ($script:LockHeld) { return }
    if (-not $Lane) { $Lane = "$env:USERNAME (set UI_HARNESS_LANE to name the lane)" }
    $path = Get-HarnessLockPath
    $holder = Join-Path $path 'holder.txt'
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    $announced = $false
    while ($true) {
        try {
            # Fails if the directory exists: that is the lock.
            [IO.Directory]::CreateDirectory((Split-Path $path)) | Out-Null
            $made = New-Item -ItemType Directory -Path $path -ErrorAction Stop
            "lane: $Lane`r`npid: $PID`r`nstarted: $((Get-Date).ToString('o'))`r`ncommand: $($MyInvocation.PSCommandPath)" | Set-Content -Path $holder -Encoding UTF8
            $script:LockHeld = $true
            return
        } catch {
            if (-not (Test-Path $path)) { throw }
        }
        $who = if (Test-Path $holder) { (Get-Content $holder -ErrorAction SilentlyContinue) -join '; ' } else { 'unknown (no holder.txt yet)' }
        $holderPid = if ($who -match 'pid: (\d+)') { [int]$Matches[1] } else { 0 }
        $age = try { ((Get-Date) - (Get-Item $path -ErrorAction Stop).CreationTime).TotalMinutes } catch { 0 }
        if ($holderPid -and $age -gt $script:StaleLockMinutes -and -not (Get-Process -Id $holderPid -ErrorAction SilentlyContinue)) {
            Write-Host "NOTE  taking over a stale harness lock ($([int]$age) minutes old, and its holder, process $holderPid, is not running): $who"
            Remove-Item -Recurse -Force $path -ErrorAction SilentlyContinue
            continue
        }
        if (-not $announced) { Write-Host "NOTE  waiting for the harness lock $path, held by: $who"; $announced = $true }
        if ((Get-Date) -gt $deadline) { throw "the harness lock $path is still held after $TimeoutSeconds s by: $who" }
        Start-Sleep -Seconds 3
    }
}

function Exit-HarnessLock {
    if (-not $script:LockHeld) { return }
    Remove-Item -Recurse -Force (Get-HarnessLockPath) -ErrorAction SilentlyContinue
    $script:LockHeld = $false
}

# Released even when a script dies without reaching its cleanup.
Register-EngineEvent -SourceIdentifier PowerShell.Exiting -SupportEvent -Action {
    $lock = if ($env:UI_HARNESS_LOCK) { $env:UI_HARNESS_LOCK } elseif (Test-Path 'D:\build') { 'D:\build\ui-harness.lock' } else { Join-Path $env:TEMP 'ui-harness.lock' }
    $holder = Join-Path $lock 'holder.txt'
    if ((Test-Path $holder) -and ((Get-Content $holder -ErrorAction SilentlyContinue) -join ' ') -match "pid: $PID\b") { Remove-Item -Recurse -Force $lock -ErrorAction SilentlyContinue }
} | Out-Null

# --- the app under test ---------------------------------------------------------

# Starts the app and waits for its main window. Returns the app handle the
# other functions take: Process, Hwnd and Root (the window's automation element).
function Start-HarnessApp {
    param([Parameter(Mandatory)][string]$Path, [string[]]$Arguments = @(), [int]$TimeoutSeconds = 60)
    Enter-HarnessLock
    # The app's console output goes to files, so a console app opens no terminal window
    # (which the screen reader would read) and its output is kept.
    $output = Join-Path $env:TEMP "ui-harness-app-$PID"
    $start = @{ FilePath = $Path; PassThru = $true; NoNewWindow = $true; RedirectStandardOutput = "$output.out.txt"; RedirectStandardError = "$output.err.txt" }
    if ($Arguments.Count) { $start.ArgumentList = $Arguments }
    $process = Start-Process @start
    try { $process.PriorityClass = 'AboveNormal' } catch { }
    $app = Connect-HarnessApp -ProcessId $process.Id -TimeoutSeconds $TimeoutSeconds
    # Windows opens each new window a step down and right of the last, and after a few runs
    # part of it is off the screen, where a click cannot land and an IME has no place. Put it
    # at the top left; its size is left alone. (SWP_NOSIZE, SWP_NOZORDER, SWP_NOACTIVATE.)
    [UiHarness.Native5]::SetWindowPos($app.Hwnd, [IntPtr]::Zero, 24, 24, 0, 0, 0x0001 -bor 0x0004 -bor 0x0010) | Out-Null
    Start-Sleep -Milliseconds 200
    $app
}

# Attaches to an app that is already running.
function Connect-HarnessApp {
    param([Parameter(Mandatory)][int]$ProcessId, [int]$TimeoutSeconds = 60)
    Enter-HarnessLock
    $process = Get-Process -Id $ProcessId
    $AE = [System.Windows.Automation.AutomationElement]
    $ofProcess = New-Object System.Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $ProcessId)
    $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    $root = $null
    # The window to drive is the process's top-level window that has an accessibility
    # tree. (Process.MainWindowHandle can be a helper window of the UI toolkit.)
    while (-not $root -and (Get-Date) -lt $deadline) {
        $process.Refresh()
        if ($process.HasExited) { throw "the app exited with code $($process.ExitCode) before showing a window" }
        foreach ($window in $AE::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, $ofProcess)) {
            if ($window.Current.NativeWindowHandle -ne 0 -and $walker.GetFirstChild($window)) { $root = $window; break }
        }
        if (-not $root) { Start-Sleep -Milliseconds 250 }
    }
    if (-not $root) { throw "no window with an accessibility tree after $TimeoutSeconds s" }
    [pscustomobject]@{ Process = $process; Hwnd = [IntPtr]$root.Current.NativeWindowHandle; Root = $root; OriginalLayout = [IntPtr]::Zero }
}

# Closes the app. Releases the run lock unless -KeepLock is given (when NVDA or a second
# app still has to be stopped; Complete-Harness releases it in any case).
function Stop-HarnessApp {
    param([Parameter(Mandatory)]$App, [switch]$KeepLock)
    try {
        if (-not $App.Process.HasExited) {
            $App.Process.CloseMainWindow() | Out-Null
            # Kill fails with "Access is denied" on a process that is already on its way out.
            if (-not $App.Process.WaitForExit(3000)) { try { $App.Process.Kill() } catch { $App.Process.WaitForExit(3000) | Out-Null } }
        }
    } finally {
        if (-not $KeepLock) { Exit-HarnessLock }
    }
}

function Test-HarnessForeground {
    param([Parameter(Mandatory)]$App)
    return [UiHarness.Native5]::ForegroundProcess() -eq [uint32]$App.Process.Id
}

# Brings the app's window to the front, without sending any input to whatever is there now.
function Set-HarnessForeground {
    param([Parameter(Mandatory)]$App)
    for ($try = 0; $try -lt 10; $try++) {
        if (Test-HarnessForeground $App) { return }
        [UiHarness.Native5]::Activate($App.Hwnd) | Out-Null
        Start-Sleep -Milliseconds 200
    }
    if (-not (Test-HarnessForeground $App)) { throw 'could not bring the app to the foreground (is the session locked, or another window on top and refusing?)' }
}

# --- keys ----------------------------------------------------------------------

$script:KeyNames = @{
    'enter' = 0x0D; 'return' = 0x0D; 'esc' = 0x1B; 'escape' = 0x1B; 'space' = 0x20; 'tab' = 0x09; 'backspace' = 0x08
    'delete' = 0x2E; 'insert' = 0x2D; 'home' = 0x24; 'end' = 0x23; 'pageup' = 0x21; 'pagedown' = 0x22
    'left' = 0x25; 'up' = 0x26; 'right' = 0x27; 'down' = 0x28
    'convert' = 0x1C; 'nonconvert' = 0x1D; 'kanji' = 0x19; 'capslock' = 0x14
    'ctrl' = 0x11; 'control' = 0x11; 'alt' = 0x12; 'shift' = 0x10; 'win' = 0x5B; 'period' = 0xBE; 'comma' = 0xBC; 'plus' = 0xBB; 'equals' = 0xBB; 'minus' = 0xBD; 'imeon' = 0x16; 'imeoff' = 0x1A
    ',' = 0xBC; '.' = 0xBE; '-' = 0xBD; '/' = 0xBF; ';' = 0xBA
}
$script:Extended = @(0x2E, 0x2D, 0x24, 0x23, 0x21, 0x22, 0x25, 0x26, 0x27, 0x28, 0x5B)

function Get-HarnessVirtualKey {
    param([string]$Name)
    $lower = $Name.ToLowerInvariant()
    if ($script:KeyNames.ContainsKey($lower)) { return $script:KeyNames[$lower] }
    if ($lower -match '^f([1-9]|1[0-2])$') { return 0x6F + [int]$Matches[1] }
    if ($lower.Length -eq 1 -and $lower -match '[a-z0-9]') { return [int][char]$lower.ToUpperInvariant() }
    throw "unknown key '$Name'"
}

# The foreground guard. Keys are never sent to a window that is not the app under test:
# if something else has come to the front (a person clicked elsewhere, a dialog opened),
# the check stops here instead of typing into it. The native key functions check again
# for every single key that goes down.
function Assert-HarnessCanType {
    param($App)
    if (-not (Test-HarnessForeground $App)) {
        throw 'the app under test is not in the foreground; stopping without sending keys (another window took the focus)'
    }
}

# Presses a chord such as 'ctrl+end', 'f8', 'shift+left' or 'enter', as real key presses.
# Several chords can be given: Send-HarnessKeys $app 'ctrl+e', 'ctrl+end'.
# Chords under a screen reader.
#
# NVDA does not let a key it has a command for (the arrows, Home, End, Backspace, with or
# without Ctrl and Shift) through: it swallows the key and sends it on itself a moment
# later. A chord sent in one instant, as the harness sends keys, races with that in two ways:
#
# - NVDA sends on only the key, trusting the modifiers it saw go down to be held still. If
#   Ctrl has come up already, the app gets Home where Ctrl+Home was sent: the caret goes to
#   the start of the line, not of the text.
# - While NVDA sends, it ignores every injected key event, and the harness's keys are
#   injected. If the Ctrl-up arrives in that moment NVDA never sees it and takes Ctrl to be
#   held from then on: it hears the next q as Ctrl+Q and does not echo it, hears Shift+Left
#   as Ctrl+Shift+Left and sends that on to the app, until the next real Ctrl press.
#
# A person holds a modifier for a tenth of a second or more, and their keys are not
# injected, so neither happens to a person. With a screen reader running, Send-HarnessKeys
# therefore holds the modifiers of a chord down after the key (ScreenReaderChordMs), and
# this function lets go of them once more afterwards and before the next key. Releasing a
# modifier that is not down does nothing in an app, and tells NVDA it is up.
function Clear-HarnessModifiers {
    param([Parameter(Mandatory)]$App)
    if (-not $script:ScreenReaderActive -or -not $script:HeldBefore.Count) { return }
    foreach ($vk in $script:HeldBefore) { [UiHarness.Native5]::Key($App.Process.Id, $vk, $false, ($script:Extended -contains $vk)) }
    $script:HeldBefore = @()
    Start-Sleep -Milliseconds 20
}

function Send-HarnessKeys {
    param([Parameter(Mandatory)]$App, [Parameter(Mandatory)][string[]]$Chord, [int]$Times = 1)
    foreach ($one in $Chord) {
        $keys = @($one -split '\+' | ForEach-Object { Get-HarnessVirtualKey $_.Trim() })
        $modifiers = @($keys | Where-Object { $script:ModifierKeys -contains $_ })
        $holdModifiers = $script:ScreenReaderActive -and $modifiers.Count -and $modifiers.Count -lt $keys.Count
        for ($n = 0; $n -lt $Times; $n++) {
            Assert-HarnessCanType $App
            Clear-HarnessModifiers $App
            $down = New-Object System.Collections.Stack
            try {
                foreach ($vk in $keys) { [UiHarness.Native5]::Key($App.Process.Id, $vk, $true, ($script:Extended -contains $vk)); $down.Push($vk) }
                if ($holdModifiers) {
                    # The key comes up, the modifiers stay down while the screen reader passes
                    # the chord on: see Clear-HarnessModifiers.
                    while ($down.Count -and $script:ModifierKeys -notcontains $down.Peek()) { $vk = $down.Pop(); [UiHarness.Native5]::Key($App.Process.Id, $vk, $false, ($script:Extended -contains $vk)) }
                    Start-Sleep -Milliseconds $script:ScreenReaderChordMs
                }
            } finally {
                # Whatever went down comes up again, also when the guard stopped the chord half way.
                while ($down.Count) { $vk = $down.Pop(); [UiHarness.Native5]::Key($App.Process.Id, $vk, $false, ($script:Extended -contains $vk)) }
            }
            if ($holdModifiers) {
                # And once more a moment later, and again before the next key, in case the
                # screen reader missed the release.
                Start-Sleep -Milliseconds 80
                $script:HeldBefore = $modifiers
                Clear-HarnessModifiers $App
                $script:HeldBefore = $modifiers
            }
            Start-Sleep -Milliseconds $script:KeyDelayMs
        }
    }
}

# Types letters, digits and spaces as key presses on those keys, which is what
# an IME composes from. For other text use Send-HarnessText.
function Send-HarnessRomaji {
    param([Parameter(Mandatory)]$App, [Parameter(Mandatory)][string]$Text)
    Clear-HarnessModifiers $App
    foreach ($ch in $Text.ToCharArray()) {
        Assert-HarnessCanType $App
        $vk = if ($ch -eq ' ') { 0x20 } else { Get-HarnessVirtualKey ([string]$ch) }
        [UiHarness.Native5]::Key($App.Process.Id, $vk, $true, $false); [UiHarness.Native5]::Key($App.Process.Id, $vk, $false, $false)
        Start-Sleep -Milliseconds $script:KeyDelayMs
    }
}

# Types any text as Unicode characters, bypassing the keyboard layout and the IME.
function Send-HarnessText {
    param([Parameter(Mandatory)]$App, [Parameter(Mandatory)][string]$Text)
    Clear-HarnessModifiers $App
    foreach ($ch in $Text.ToCharArray()) {
        Assert-HarnessCanType $App
        [UiHarness.Native5]::Unicode($App.Process.Id, $ch, $true); [UiHarness.Native5]::Unicode($App.Process.Id, $ch, $false)
        Start-Sleep -Milliseconds $script:KeyDelayMs
    }
}

# Sets the whole text of a text field through UI Automation (the Value pattern). Not
# typing: for text that cannot be typed as key input, such as emoji, which an app built
# on winit drops when they come as Unicode key events (each half of the pair arrives as
# its own key). The clipboard is deliberately not used for this: on a machine someone is
# working at, a paste can take what they have just copied, and putting the old contents
# back loses it.
function Set-HarnessValue {
    param([Parameter(Mandatory)]$Element, [Parameter(Mandatory)][AllowEmptyString()][string]$Text)
    $pattern = $Element.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
    $pattern.SetValue($Text)
    Start-Sleep -Milliseconds 250
}

# Clicks an element with the real mouse: at its centre, or at -OffsetX/-OffsetY pixels from
# its top left corner. -Right for the right button. The mouse pointer is moved there.
function Send-HarnessClick {
    param([Parameter(Mandatory)]$App, [Parameter(Mandatory)]$Element, [switch]$Right, [int]$OffsetX = -1, [int]$OffsetY = -1)
    Assert-HarnessCanType $App
    $box = $Element.Current.BoundingRectangle
    if ($box.IsEmpty) { throw "'$($Element.Current.Name)' has no place on screen to click" }
    $x = if ($OffsetX -ge 0) { [int]($box.Left + $OffsetX) } else { [int]($box.Left + $box.Width / 2) }
    $y = if ($OffsetY -ge 0) { [int]($box.Top + $OffsetY) } else { [int]($box.Top + $box.Height / 2) }
    [UiHarness.Native5]::Click($App.Process.Id, $x, $y, [bool]$Right)
    Start-Sleep -Milliseconds 150
}

# Where a piece of a text field's text is on screen: the rectangle of the first line of
# its first occurrence (X, Y, Width, Height in screen pixels), or $null if it is not
# there or not visible. From the field's Text pattern.
function Get-HarnessTextRectangle {
    param([Parameter(Mandatory)]$Element, [Parameter(Mandatory)][string]$Text, [switch]$IgnoreCase)
    $pattern = $Element.GetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern)
    $document = $pattern.DocumentRange
    $comparison = if ($IgnoreCase) { [StringComparison]::OrdinalIgnoreCase } else { [StringComparison]::Ordinal }
    $at = $document.GetText(-1).IndexOf($Text, $comparison)
    if ($at -lt 0) { return $null }
    # Not FindText: AccessKit-based apps do not implement it. Moving a range's ends does work.
    $start = [System.Windows.Automation.Text.TextPatternRangeEndpoint]::Start
    $end = [System.Windows.Automation.Text.TextPatternRangeEndpoint]::End
    $character = [System.Windows.Automation.Text.TextUnit]::Character
    $range = $document.Clone()
    $range.MoveEndpointByUnit($start, $character, $at) | Out-Null
    $range.MoveEndpointByRange($end, $range, $start)
    $range.MoveEndpointByUnit($end, $character, $Text.Length) | Out-Null
    $boxes = $range.GetBoundingRectangles()
    if (-not $boxes -or $boxes.Count -eq 0) { return $null }
    $box = $boxes[0]
    [pscustomobject]@{ X = [int]$box.X; Y = [int]$box.Y; Width = [int]$box.Width; Height = [int]$box.Height; CenterX = [int]($box.X + $box.Width / 2); CenterY = [int]($box.Y + $box.Height / 2) }
}

# Drags with the real mouse from one screen point to another (left button down, the pointer
# moved across in steps, button up). Refused unless both points are on the app under test.
function Send-HarnessDrag {
    param([Parameter(Mandatory)]$App, [Parameter(Mandatory)][int]$FromX, [Parameter(Mandatory)][int]$FromY, [Parameter(Mandatory)][int]$ToX, [Parameter(Mandatory)][int]$ToY)
    Assert-HarnessCanType $App
    [UiHarness.Native5]::Drag($App.Process.Id, $FromX, $FromY, $ToX, $ToY)
    Start-Sleep -Milliseconds 250
}

# Moves the real mouse pointer to a screen point (for hover), or clicks there with -Click.
# Refused unless the point is on the app under test.
function Send-HarnessMouse {
    param([Parameter(Mandatory)]$App, [Parameter(Mandatory)][int]$X, [Parameter(Mandatory)][int]$Y, [switch]$Click, [switch]$Right)
    Assert-HarnessCanType $App
    if ($Click -or $Right) { [UiHarness.Native5]::Click($App.Process.Id, $X, $Y, [bool]$Right) } else { [UiHarness.Native5]::MoveTo($App.Process.Id, $X, $Y) }
    Start-Sleep -Milliseconds 200
}

# --- UI Automation -----------------------------------------------------------------

function Get-HarnessControlType {
    param([string]$Name)
    $field = [System.Windows.Automation.ControlType].GetField($Name)
    if (-not $field) { throw "unknown control type '$Name' (Edit, Button, List, ListItem, Text, Group, ...)" }
    $field.GetValue($null)
}

# Every element of the app's window, in tree order. The tree is walked node by
# node: AccessKit-based apps (Slint, egui) answer that reliably, where a single
# FindAll over all descendants can come back empty.
function Get-HarnessElements {
    param([Parameter(Mandatory)]$App, [int]$MaxElements = 20000)
    $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
    $found = New-Object System.Collections.ArrayList
    $stack = New-Object System.Collections.Stack
    $stack.Push($App.Root)
    while ($stack.Count -and $found.Count -lt $MaxElements) {
        $element = $stack.Pop()
        if ($element -ne $App.Root) { $found.Add($element) | Out-Null }
        $children = @()
        try {
            $child = $walker.GetFirstChild($element)
            while ($child) { $children += $child; $child = $walker.GetNextSibling($child) }
        } catch [System.Windows.Automation.ElementNotAvailableException] { }
        for ($i = $children.Count - 1; $i -ge 0; $i--) { $stack.Push($children[$i]) }
    }
    , @($found)
}

# Finds elements by exact name, name wildcard (-NameLike 'IME composing*') and control type.
function Find-HarnessElements {
    param([Parameter(Mandatory)]$App, [string]$Name, [string]$NameLike, [string]$ControlType)
    $type = if ($ControlType) { Get-HarnessControlType $ControlType } else { $null }
    $found = @()
    foreach ($element in (Get-HarnessElements $App)) {
        try {
            $current = $element.Current
            if ((-not $Name -or $current.Name -ceq $Name) -and (-not $NameLike -or $current.Name -like $NameLike) -and (-not $type -or $current.ControlType -eq $type)) { $found += $element }
        } catch [System.Windows.Automation.ElementNotAvailableException] { }
    }
    , $found
}

function Find-HarnessElement {
    param([Parameter(Mandatory)]$App, [string]$Name, [string]$NameLike, [string]$ControlType, [int]$TimeoutMs = 3000, [switch]$Optional)
    $deadline = (Get-Date).AddMilliseconds($TimeoutMs)
    do {
        $found = Find-HarnessElements -App $App -Name $Name -NameLike $NameLike -ControlType $ControlType
        if ($found.Count) { return $found[0] }
        Start-Sleep -Milliseconds 100
    } while ((Get-Date) -lt $deadline)
    if ($Optional) { return $null }
    throw "no element with name '$Name$NameLike' and control type '$ControlType'"
}

# The whole text of a text field.
function Get-HarnessText {
    param([Parameter(Mandatory)]$Element)
    $pattern = $null
    if ($Element.TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern, [ref]$pattern)) { return $pattern.DocumentRange.GetText(-1) }
    if ($Element.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) { return $pattern.Current.Value }
    throw "'$($Element.Current.Name)' has neither the Text nor the Value pattern"
}

# The caret and selection of a text field, in UTF-16 units from the start: Start, End, Text.
function Get-HarnessSelection {
    param([Parameter(Mandatory)]$Element)
    $pattern = $Element.GetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern)
    $ranges = $pattern.GetSelection()
    if (-not $ranges -or $ranges.Count -eq 0) { return $null }
    $range = $ranges[0]
    $before = $pattern.DocumentRange.Clone()
    $before.MoveEndpointByRange([System.Windows.Automation.Text.TextPatternRangeEndpoint]::End, $range, [System.Windows.Automation.Text.TextPatternRangeEndpoint]::Start)
    $start = $before.GetText(-1).Length
    $text = $range.GetText(-1)
    [pscustomobject]@{ Start = $start; End = $start + $text.Length; Text = $text }
}

# Gives an element the keyboard focus through UI Automation.
function Set-HarnessFocus {
    param([Parameter(Mandatory)]$App, [Parameter(Mandatory)]$Element)
    Set-HarnessForeground $App
    $Element.SetFocus()
    Start-Sleep -Milliseconds 150
}

function Get-HarnessFocused {
    $focused = [System.Windows.Automation.AutomationElement]::FocusedElement
    if (-not $focused) { return $null }
    [pscustomobject]@{ Name = $focused.Current.Name; ControlType = ($focused.Current.ControlType.ProgrammaticName -replace '^ControlType\.', ''); ProcessId = $focused.Current.ProcessId; Element = $focused }
}

# Polls until the script block returns something true, or the time is up. Returns the last value.
function Wait-Harness {
    param([Parameter(Mandatory)][scriptblock]$Until, [int]$TimeoutMs = 3000)
    $deadline = (Get-Date).AddMilliseconds($TimeoutMs)
    do {
        $value = & $Until
        if ($value) { return $value }
        Start-Sleep -Milliseconds 80
    } while ((Get-Date) -lt $deadline)
    return $value
}

# --- the Japanese IME -----------------------------------------------------------

$script:WM_INPUTLANGCHANGEREQUEST = 0x0050
$script:WM_IME_CONTROL = 0x0283

function Get-HarnessLayout {
    param([Parameter(Mandatory)]$App)
    [uint32]$owner = 0
    $thread = [UiHarness.Native5]::GetWindowThreadProcessId($App.Hwnd, [ref]$owner)
    [UiHarness.Native5]::GetKeyboardLayout($thread)
}

# Open state and conversion mode of the IME on the app's window (IMM).
function Get-HarnessImeState {
    param([Parameter(Mandatory)]$App)
    $ime = [UiHarness.Native5]::ImmGetDefaultIMEWnd($App.Hwnd)
    $open = [UiHarness.Native5]::SendMessage($ime, $script:WM_IME_CONTROL, [IntPtr]5, [IntPtr]::Zero).ToInt64()
    $mode = [UiHarness.Native5]::SendMessage($ime, $script:WM_IME_CONTROL, [IntPtr]1, [IntPtr]::Zero).ToInt64()
    $layout = (Get-HarnessLayout $App).ToInt64() -band 0xFFFF
    [pscustomobject]@{ Language = ('{0:x4}' -f $layout); Open = ($open -ne 0); ConversionMode = $mode; Hiragana = (($mode -band 0x1) -ne 0 -and ($mode -band 0x2) -eq 0) }
}

# Whether the Japanese keyboard layout is one of this user's.
function Test-HarnessJapaneseIme {
    $preload = Get-ItemProperty 'HKCU:\Keyboard Layout\Preload' -ErrorAction SilentlyContinue
    if (-not $preload) { return $false }
    return @($preload.PSObject.Properties | Where-Object { $_.Value -is [string] -and $_.Value -match '0411$' }).Count -gt 0
}

# Switches the app's window to a keyboard layout (a KLID such as '00000411'), opens its
# IME and sets the conversion mode (IMM's IME_CMODE bits: 1 is native). Undo with
# Disable-HarnessIme. The layout has to be one of the user's input languages: see
# Add-HarnessInputLanguage.
function Enable-HarnessIme {
    param([Parameter(Mandatory)]$App, [Parameter(Mandatory)][string]$Layout, [int]$ConversionMode = 1)
    Set-HarnessForeground $App
    if ($App.OriginalLayout -eq [IntPtr]::Zero) { $App.OriginalLayout = Get-HarnessLayout $App }
    $language = [Convert]::ToInt32($Layout.Substring(4), 16)
    $handle = [UiHarness.Native5]::LoadKeyboardLayout($Layout, 1)
    [UiHarness.Native5]::PostMessage($App.Hwnd, $script:WM_INPUTLANGCHANGEREQUEST, [IntPtr]::Zero, $handle) | Out-Null
    $switched = Wait-Harness -TimeoutMs 3000 -Until { ((Get-HarnessLayout $App).ToInt64() -band 0xFFFF) -eq $language }
    if (-not $switched) { throw "the window did not switch to the keyboard layout $Layout" }
    $ime = [UiHarness.Native5]::ImmGetDefaultIMEWnd($App.Hwnd)
    # IMC_SETOPENSTATUS, then IMC_SETCONVERSIONMODE.
    [UiHarness.Native5]::SendMessage($ime, $script:WM_IME_CONTROL, [IntPtr]6, [IntPtr]1) | Out-Null
    [UiHarness.Native5]::SendMessage($ime, $script:WM_IME_CONTROL, [IntPtr]2, [IntPtr]$ConversionMode) | Out-Null
    Start-Sleep -Milliseconds 300
    # Microsoft's current Japanese IME does not open for that message; it does for the
    # "IME on" key (VK_IME_ON), which other IMEs ignore.
    if (-not (Get-HarnessImeState $App).Open) {
        Send-HarnessKeys $App 'imeon'
        Start-Sleep -Milliseconds 300
        [UiHarness.Native5]::SendMessage($ime, $script:WM_IME_CONTROL, [IntPtr]2, [IntPtr]$ConversionMode) | Out-Null
        Start-Sleep -Milliseconds 200
    }
    Get-HarnessImeState $App
}

# Switches the app's window to the Japanese layout, opens its IME (whichever one the user
# has for Japanese: Microsoft's, Google Japanese Input) and puts it in hiragana mode by
# romaji. Undo with Disable-HarnessJapaneseIme.
function Enable-HarnessJapaneseIme {
    param([Parameter(Mandatory)]$App)
    if (-not (Test-HarnessJapaneseIme)) { throw 'the Japanese keyboard layout (0411) is not installed for this user: add Japanese under Settings > Time & language > Language & region' }
    # Native + full shape + roman = hiragana by romaji.
    Enable-HarnessIme $App '00000411' 0x19
}

# Changing the user's input languages for a check, safely:
#
#   $saved = Save-HarnessInputLanguages          # before the try: takes the harness lock
#   try { Add-HarnessInputLanguage 'ko'; ... }
#   finally { Restore-HarnessInputLanguages $saved; Stop-HarnessApp $app }
#
# The list is saved before anything is changed, so a check that is interrupted in the
# middle of a change still puts it back. All of it happens under the harness lock (a
# second check waiting its turn must not save the first one's temporary list as "the
# user's own"), so restore before Stop-HarnessApp, which gives the lock up. None of it
# needs an administrator, but it is the user's own setting: while the check runs, the
# language switcher shows the change.
function Save-HarnessInputLanguages {
    Enter-HarnessLock
    [pscustomobject]@{ Original = Get-WinUserLanguageList; Snapshot = ((Get-HarnessInputMethods) -join '; ') }
}

# Puts the saved list back if it is not what is there now. Returns whether it is back.
function Restore-HarnessInputLanguages {
    param([Parameter(Mandatory)]$Saved)
    if (((Get-HarnessInputMethods) -join '; ') -ne $Saved.Snapshot) {
        Set-WinUserLanguageList $Saved.Original -Force -WarningAction SilentlyContinue
        Start-Sleep -Seconds 1
    }
    ((Get-HarnessInputMethods) -join '; ') -eq $Saved.Snapshot
}

# Adds input languages (BCP 47 tags such as 'ko') to the user's list when they are not
# there. Returns whether it changed anything. Only the languages Windows ships an IME for
# work this way (Korean does; Chinese Pinyin needs its language feature installed first,
# which this does not do). Call Save-HarnessInputLanguages first.
function Add-HarnessInputLanguage {
    param([Parameter(Mandatory)][string[]]$Tag)
    Enter-HarnessLock
    $list = Get-WinUserLanguageList
    $added = $false
    foreach ($one in $Tag) {
        if (-not ($list | Where-Object { $_.LanguageTag -eq $one -or $_.LanguageTag.StartsWith("$one-") })) { $list.Add($one); $added = $true }
    }
    if ($added) {
        Set-WinUserLanguageList $list -Force -WarningAction SilentlyContinue
        Start-Sleep -Seconds 2
    }
    $added
}

# Microsoft's Japanese IME, as an input method "tip" of the language list.
$script:MicrosoftJapaneseIme = '0411:{03B5835F-F03C-411B-9CE2-AA23E1171E36}{A76C93D9-5523-4E90-AAFA-4DB112F9AC76}'

# Makes one input method the only one of a language in the user's list: with
# -Language ja -Tip Microsoft, Japanese is typed with Microsoft's IME whatever the user
# normally has (Google Japanese Input, say), everywhere, until the list is restored.
# Returns whether it changed anything. Call Save-HarnessInputLanguages first.
function Set-HarnessInputMethod {
    param([Parameter(Mandatory)][string]$Language, [Parameter(Mandatory)][string]$Tip)
    Enter-HarnessLock
    if ($Tip -eq 'Microsoft' -and $Language -eq 'ja') { $Tip = $script:MicrosoftJapaneseIme }
    $list = Get-WinUserLanguageList
    $entry = $list | Where-Object { $_.LanguageTag -eq $Language -or $_.LanguageTag.StartsWith("$Language-") } | Select-Object -First 1
    if (-not $entry) { throw "$Language is not one of this user's languages" }
    if ($entry.InputMethodTips.Count -eq 1 -and $entry.InputMethodTips[0] -eq $Tip) { return $false }
    $entry.InputMethodTips.Clear()
    $entry.InputMethodTips.Add($Tip)
    Set-WinUserLanguageList $list -Force -WarningAction SilentlyContinue
    Start-Sleep -Seconds 2
    $true
}

# The user's languages and their input methods, one per line, to show a list is back as it was.
function Get-HarnessInputMethods {
    , @(Get-WinUserLanguageList | ForEach-Object { $_.LanguageTag + ' ' + (($_.InputMethodTips | Sort-Object) -join ',') })
}

function Disable-HarnessJapaneseIme {
    param([Parameter(Mandatory)]$App)
    Disable-HarnessIme $App
}

# Closes the IME and puts the window back on the layout it had.
function Disable-HarnessIme {
    param([Parameter(Mandatory)]$App)
    if ($App.Process.HasExited) { return }
    $ime = [UiHarness.Native5]::ImmGetDefaultIMEWnd($App.Hwnd)
    [UiHarness.Native5]::SendMessage($ime, $script:WM_IME_CONTROL, [IntPtr]6, [IntPtr]::Zero) | Out-Null
    if ($App.OriginalLayout -ne [IntPtr]::Zero) {
        [UiHarness.Native5]::PostMessage($App.Hwnd, $script:WM_INPUTLANGCHANGEREQUEST, [IntPtr]::Zero, $App.OriginalLayout) | Out-Null
        Start-Sleep -Milliseconds 200
    }
}

# The IMEs whose candidate list is a window of its own that can be found: its class, and
# the process that draws it. Microsoft's IMEs draw theirs inside a system window that
# neither moves nor says what it shows, so theirs cannot be checked this way.
$script:CandidateWindows = @(
    @{ Ime = 'Google Japanese Input'; Class = 'GoogleJapaneseInputCandidateWindow'; Process = 'GoogleIMEJaRenderer' }
)

# The name of the running IME whose candidate list can be found, or $null.
function Get-HarnessCandidateIme {
    foreach ($known in $script:CandidateWindows) {
        if (Get-Process -Name $known.Process -ErrorAction SilentlyContinue) { return $known.Ime }
    }
    $null
}

# The IME's candidate list, if one is on screen: its screen rectangle. $null when none is
# shown (or the IME is one whose list cannot be found: see Get-HarnessCandidateIme).
function Get-HarnessCandidateWindow {
    param([int]$TimeoutMs = 1500)
    $classes = [string[]]@($script:CandidateWindows | ForEach-Object { $_.Class })
    $deadline = (Get-Date).AddMilliseconds($TimeoutMs)
    do {
        $rect = [UiHarness.Native5]::ShownWindowRect($classes)
        if ($rect) { return [pscustomobject]@{ X = $rect[0]; Y = $rect[1]; Width = $rect[2] - $rect[0]; Height = $rect[3] - $rect[1]; Right = $rect[2]; Bottom = $rect[3] } }
        Start-Sleep -Milliseconds 100
    } while ((Get-Date) -lt $deadline)
    $null
}

# The screen rectangle of the last character of a text field's text, or $null when the
# text is empty or ends a line. With the caret at the end, the caret is at its right edge.
function Get-HarnessLastCharacterRectangle {
    param([Parameter(Mandatory)]$Element)
    $pattern = $Element.GetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern)
    $document = $pattern.DocumentRange
    $text = $document.GetText(-1)
    if (-not $text -or $text.EndsWith("`n")) { return $null }
    $start = [System.Windows.Automation.Text.TextPatternRangeEndpoint]::Start
    $character = [System.Windows.Automation.Text.TextUnit]::Character
    $range = $document.Clone()
    $range.MoveEndpointByUnit($start, $character, $text.Length - 1) | Out-Null
    $boxes = $range.GetBoundingRectangles()
    if (-not $boxes -or $boxes.Count -eq 0) { return $null }
    $box = $boxes[$boxes.Count - 1]
    [pscustomobject]@{ X = [int]$box.X; Y = [int]$box.Y; Width = [int]$box.Width; Height = [int]$box.Height; Right = [int]($box.X + $box.Width); Bottom = [int]($box.Y + $box.Height) }
}

# --- NVDA ----------------------------------------------------------------------

$script:NvdaVersion = '2026.3.1'
$script:NvdaUrl = "https://github.com/nvaccess/nvda/releases/download/release-$script:NvdaVersion/nvda_$script:NvdaVersion.exe"

function Get-HarnessNvdaHome { Join-Path $env:LOCALAPPDATA "ui-harness\nvda\$script:NvdaVersion" }

# Makes sure a portable NVDA is there, downloading NV Access's signed installer
# and unpacking it as a portable copy on first use. Needs no administrator rights
# and installs nothing. Returns the path of nvda.exe.
function Install-HarnessNvda {
    $nvdaHome = Get-HarnessNvdaHome
    $exe = Join-Path $nvdaHome 'nvda.exe'
    if (Test-Path $exe) { return $exe }
    $download = Join-Path (Split-Path $nvdaHome) 'download'
    New-Item -ItemType Directory -Force -Path $download | Out-Null
    $installer = Join-Path $download "nvda_$script:NvdaVersion.exe"
    if (-not (Test-Path $installer)) {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        (New-Object Net.WebClient).DownloadFile($script:NvdaUrl, $installer)
    }
    $signature = Get-AuthenticodeSignature $installer
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'NV Access Limited') {
        throw "the NVDA installer's signature is not a valid NV Access one ($($signature.Status)); not running it"
    }
    $run = Start-Process -FilePath $installer -ArgumentList '--create-portable-silent', "--portable-path=`"$nvdaHome`"", '--minimal' -PassThru -Wait
    if (-not (Test-Path $exe)) { throw "creating the portable NVDA failed (exit code $($run.ExitCode))" }
    return $exe
}

# Starts the portable NVDA with speech going to its log instead of the speakers.
# Returns the session to pass to Get-HarnessSpeech and Stop-HarnessNvda.
function Start-HarnessNvda {
    param([Parameter(Mandatory)][string]$WorkDirectory)
    Enter-HarnessLock
    if (Get-Process -Name nvda -ErrorAction SilentlyContinue) { throw 'NVDA is already running; quit it first, the harness needs its own instance and log' }
    $exe = Install-HarnessNvda
    New-Item -ItemType Directory -Force -Path $WorkDirectory | Out-Null
    $config = Join-Path $WorkDirectory 'nvda-config'
    New-Item -ItemType Directory -Force -Path $config | Out-Null
    $log = Join-Path $WorkDirectory 'nvda.log'
    Remove-Item $log -ErrorAction SilentlyContinue
    # No speech synthesiser (nothing is heard), no braille, no dialogs, no network.
    @'
[general]
	showWelcomeDialogAtStartup = False
	playStartAndExitSounds = False
	askToExit = False
	saveConfigurationOnExit = False
[update]
	autoCheck = False
	askedAllowUsageStats = True
	allowUsageStats = False
[speech]
	synth = silence
[braille]
	display = noBraille
[keyboard]
	speakTypedCharacters = True
	speakTypedWords = False
'@ | Set-Content -Path (Join-Path $config 'nvda.ini') -Encoding UTF8
    $process = Start-Process -FilePath $exe -ArgumentList '--minimal', '--debug-logging', '--disable-addons', "--config-path=`"$config`"", "--log-file=`"$log`"" -PassThru
    $ready = Wait-Harness -TimeoutMs 60000 -Until { (Test-Path $log) -and (Select-String -Path $log -Pattern 'NVDA initialized' -Quiet) }
    if (-not $ready) { throw "NVDA did not finish starting; see $log" }
    Start-Sleep -Milliseconds 500
    # On a machine that is busy (builds running), a starved screen reader speaks seconds late
    # or drops a typed character's echo. Give it, and the app, priority over background work.
    Get-Process -Name nvda* -ErrorAction SilentlyContinue | ForEach-Object { try { $_.PriorityClass = 'High' } catch { } }
    $script:ScreenReaderActive = $true
    [pscustomobject]@{ Process = $process; Exe = $exe; Log = $log; Offset = 0 }
}

function Stop-HarnessNvda {
    param([Parameter(Mandatory)]$Nvda)
    $script:ScreenReaderActive = $false
    $script:HeldBefore = @()
    Start-Process -FilePath $Nvda.Exe -ArgumentList '--quit' -Wait
    Wait-Harness -TimeoutMs 10000 -Until { -not (Get-Process -Name nvda -ErrorAction SilentlyContinue) } | Out-Null
    Get-Process -Name nvda -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}

function Read-HarnessNvdaLog {
    param($Nvda)
    $stream = [IO.File]::Open($Nvda.Log, 'Open', 'Read', 'ReadWrite')
    try { $reader = New-Object IO.StreamReader($stream, [Text.Encoding]::UTF8); $reader.ReadToEnd() } finally { $stream.Dispose() }
}

# What NVDA has spoken since the last call (or since it started): one string per
# utterance, its parts joined with ', '. Waits until NVDA has been quiet for a moment.
function Get-HarnessSpeech {
    param([Parameter(Mandatory)]$Nvda, [int]$SettleMs = 700, [int]$TimeoutMs = 6000)
    $deadline = (Get-Date).AddMilliseconds($TimeoutMs)
    $length = -1
    do {
        Start-Sleep -Milliseconds $SettleMs
        $text = Read-HarnessNvdaLog $Nvda
        $stable = $text.Length -eq $length
        $length = $text.Length
    } while (-not $stable -and (Get-Date) -lt $deadline)
    $new = $text.Substring([Math]::Min($Nvda.Offset, $text.Length))
    $Nvda.Offset = $text.Length
    $utterances = @()
    foreach ($match in [regex]::Matches($new, '(?m)^Speaking (\[.*\])\s*$')) {
        # Drop the speech commands (language, pitch, beeps) and keep the spoken strings.
        $sequence = [regex]::Replace($match.Groups[1].Value, '[A-Za-z]+Command ?[(][^()]*[)]', '')
        $parts = @([regex]::Matches($sequence, "'((?:[^'\\]|\\.)*)'|`"((?:[^`"\\]|\\.)*)`"") | ForEach-Object {
            $value = if ($_.Groups[1].Success) { $_.Groups[1].Value } else { $_.Groups[2].Value }
            $value = [regex]::Replace($value, '\\u([0-9a-fA-F]{4})', { param($m) [string][char][Convert]::ToInt32($m.Groups[1].Value, 16) })
            $value -replace "\\'", "'" -replace '\\"', '"' -replace '\\n', ' ' -replace '\\\\', '\'
        } | Where-Object { $_ -ne '' })
        if ($parts.Count) { $utterances += ($parts -join ', ') }
    }
    , $utterances
}

# Checks that something NVDA just spoke matches the wildcard (-Like '*edit*') or contains the text.
function Assert-HarnessSpoke {
    param([Parameter(Mandatory)][AllowEmptyCollection()][string[]]$Speech, [string]$Contains, [string]$Like, [Parameter(Mandatory)][string]$Name)
    $all = $Speech -join ' | '
    $hit = if ($Like) { @($Speech | Where-Object { $_ -like $Like }).Count -gt 0 } else { $all.IndexOf($Contains, [StringComparison]::OrdinalIgnoreCase) -ge 0 }
    Assert-Harness -Condition $hit -Name $Name -Detail "wanted <$Contains$Like>; NVDA said: $all" | Out-Null
}

Export-ModuleMember -Function *-Harness*
