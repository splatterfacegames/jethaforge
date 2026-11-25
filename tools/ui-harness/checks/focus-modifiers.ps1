# A modifier held across a change of foreground: Ctrl goes down in the app, a
# window of the harness's own takes the foreground for a moment and gives it
# back, then A goes down. The app must see Ctrl+A (select all), not "a".
#
# A person's held Ctrl repeats, and each repeat tells the app again that it is
# down. A Ctrl pressed by injected input does not repeat, so this is what an
# app driven by a harness on a busy desktop meets when a notification or
# another window flashes up mid-chord.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools/ui-harness/checks/focus-modifiers.ps1 -Exe <target>\release\slint-text-tools-spike.exe
#
# No key goes down while the harness's own window has the foreground; the
# release of Ctrl is the only key event that can arrive there.
#
# Exit code: the number of failed checks.
param(
    [Parameter(Mandatory)][string]$Exe,
    [int]$AwayMs = 300,
    [int]$Rounds = 3,
    [int]$SettleMs = 150,
    [string]$ReportPath
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path (Split-Path $PSScriptRoot) 'UiHarness.psm1') -Force
Add-Type -AssemblyName System.Windows.Forms

$ctrl = 0x11
$a = Get-HarnessVirtualKey 'a'

Reset-HarnessResults
$app = Start-HarnessApp -Path $Exe -Arguments '--words', '200', '--rows', '200'
$away = $null
try {
    # The window that takes the foreground: small, in the corner, nothing in it.
    $away = New-Object System.Windows.Forms.Form
    $away.Text = 'ui-harness: foreground probe'
    $away.StartPosition = 'Manual'
    $away.Location = New-Object System.Drawing.Point(900, 24)
    $away.Size = New-Object System.Drawing.Size(240, 80)
    $away.ShowInTaskbar = $false
    $away.Show()
    [System.Windows.Forms.Application]::DoEvents()

    Set-HarnessForeground $app
    $edit = Find-HarnessElement -App $app -Name 'Scene text' -ControlType Edit -TimeoutMs 10000
    Set-HarnessFocus $app $edit
    $original = Get-HarnessText $edit

    # Ctrl+A with no change of foreground, so a failure below means the change.
    Send-HarnessKeys $app 'ctrl+end'
    Send-HarnessKeys $app 'ctrl+a'
    $all = Wait-Harness -TimeoutMs 2000 -Until { $now = Get-HarnessSelection $edit; if ($now -and $now.Text.Length -eq $original.Length) { $now } }
    Assert-Harness ([bool]$all) 'Ctrl+A selects the whole text (no change of foreground)' | Out-Null

    for ($round = 1; $round -le $Rounds; $round++) {
        Set-HarnessForeground $app
        Send-HarnessKeys $app 'ctrl+end'
        $before = Get-HarnessText $edit
        try {
            Assert-HarnessCanType $app
            [UiHarness.Native5]::Key($app.Process.Id, $ctrl, $true, $false)
            Start-Sleep -Milliseconds 50
            [UiHarness.Native5]::Activate($away.Handle) | Out-Null
            $deadline = (Get-Date).AddMilliseconds($AwayMs)
            while ((Get-Date) -lt $deadline) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 20 }
            $wasAway = -not (Test-HarnessForeground $app)
            Set-HarnessForeground $app
            if ($SettleMs) { Start-Sleep -Milliseconds $SettleMs }
            # Key() refuses to press if the app is not in the foreground.
            [UiHarness.Native5]::Key($app.Process.Id, $a, $true, $false)
            [UiHarness.Native5]::Key($app.Process.Id, $a, $false, $false)
        } finally {
            [UiHarness.Native5]::Key($app.Process.Id, $ctrl, $false, $false)
        }
        Assert-Harness $wasAway "round ${round}: the probe window took the foreground" | Out-Null
        $selected = Wait-Harness -TimeoutMs 2000 -Until { $now = Get-HarnessSelection $edit; if ($now -and $now.Text.Length -eq $before.Length) { $now } }
        $after = Get-HarnessText $edit
        Assert-HarnessEqual $after.Length $before.Length "round ${round}: no 'a' was typed: Ctrl was still held when the app came back"
        Assert-Harness ([bool]$selected) "round ${round}: Ctrl+A after the foreground came back selects the whole text" | Out-Null
        if ($after -cne $before) {
            # Put the text back for the next round.
            Send-HarnessKeys $app 'ctrl+z'
        }
    }
} catch {
    Assert-Harness $false 'the scenario ran to the end' $_.Exception.Message | Out-Null
} finally {
    if ($away) { $away.Close(); $away.Dispose() }
    Stop-HarnessApp $app
}
exit (Complete-Harness -Path $ReportPath)
