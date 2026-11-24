# ThreadMap with the real keyboard and mouse, against the thread-map example
# (the Story Lines design's sample story): Tab into the map, the arrow keys
# along a thread and between threads, Enter, the Menu key, a click on a beat,
# and Tab out again.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools/ui-harness/checks/map-keys.ps1 -Exe <target>\release\slint-thread-map.exe
#
# Exit code: the number of failed checks.
param(
    [Parameter(Mandatory)][string]$Exe,
    [string]$ReportPath
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path (Split-Path $PSScriptRoot) 'UiHarness.psm1') -Force

# The status line under the map says what the app was told.
function Status($app, [string]$prefix) {
    $element = Find-HarnessElement -App $app -NameLike "$prefix*" -TimeoutMs 1500 -Optional
    if ($element) { $element.Current.Name.Substring($prefix.Length) } else { $null }
}
function Wait-Status($app, [string]$prefix, [string]$value) {
    [bool](Wait-Harness -TimeoutMs 2000 -Until { (Status $app $prefix) -eq $value })
}

Reset-HarnessResults
$app = Start-HarnessApp -Path $Exe
try {
    Set-HarnessForeground $app
    Assert-Harness ($null -ne (Find-HarnessElement -App $app -Name 'Story lines' -TimeoutMs 10000 -Optional)) 'the map is there, by the name the app gave it' | Out-Null
    Assert-HarnessEqual (Status $app 'Selected: ') 'none' 'nothing is selected at the start'

    # --- The keyboard ----------------------------------------------------------------
    Send-HarnessKeys $app 'tab'
    Assert-Harness (Wait-Status $app 'Selected: ' 'corran-1') 'Tab into the map selects the first place of the first thread' "selected: $(Status $app 'Selected: ')" | Out-Null
    Assert-HarnessEqual (Status $app 'Thread: ') 'corran' 'and that thread'
    Send-HarnessKeys $app 'right' -Times 2
    Assert-Harness (Wait-Status $app 'Selected: ' 'corran-7') 'Right moves along the thread' "selected: $(Status $app 'Selected: ')" | Out-Null
    Send-HarnessKeys $app 'right'
    Assert-Harness (Wait-Status $app 'Selected: ' 'salt-office') 'a shared scene is the next place on the thread' "selected: $(Status $app 'Selected: ')" | Out-Null
    Send-HarnessKeys $app 'down'
    Assert-Harness ((Wait-Status $app 'Thread: ' 'mara-ilse') -and (Status $app 'Selected: ') -eq 'salt-office') 'Down from a shared scene keeps it and changes thread' "thread: $(Status $app 'Thread: '), selected: $(Status $app 'Selected: ')" | Out-Null
    Send-HarnessKeys $app 'left'
    Assert-Harness (Wait-Status $app 'Selected: ' 'mara-9') 'Left then follows the second thread' "selected: $(Status $app 'Selected: ')" | Out-Null
    Send-HarnessKeys $app 'home'
    Assert-Harness (Wait-Status $app 'Selected: ' 'mara-2') 'Home goes to the thread''s first place' "selected: $(Status $app 'Selected: ')" | Out-Null
    Send-HarnessKeys $app 'end'
    Assert-Harness (Wait-Status $app 'Selected: ' 'mara-23') 'End goes to its last' "selected: $(Status $app 'Selected: ')" | Out-Null
    Send-HarnessKeys $app 'down'
    Assert-Harness (Wait-Status $app 'Selected: ' 'clock-20') 'Down lands on the nearest place of the next thread' "selected: $(Status $app 'Selected: ')" | Out-Null
    Send-HarnessKeys $app 'up' -Times 3
    Assert-Harness (Wait-Status $app 'Thread: ' 'ilses-debt') 'Up from the first thread comes round to the last' "thread: $(Status $app 'Thread: ')" | Out-Null
    Send-HarnessKeys $app 'enter'
    $activated = Status $app 'Activated: '
    Assert-Harness ($activated -and $activated -ne 'none' -and $activated -eq (Status $app 'Selected: ')) 'Enter activates what is selected' "activated: $activated" | Out-Null
    Send-HarnessKeys $app 'shift+f10'
    Assert-Harness (Wait-Status $app 'Menu for: ' (Status $app 'Selected: ')) 'Shift+F10 asks for the menu of what is selected' "menu for: $(Status $app 'Menu for: ')" | Out-Null

    # --- The mouse -------------------------------------------------------------------
    $beat = @(foreach ($element in (Find-HarnessElements -App $app -Name 'Chapter 13. Beat: the harbourmaster changes sides')) { $element })[0]
    Assert-Harness ($null -ne $beat) 'a beat is exposed by the words the app gave it' | Out-Null
    Send-HarnessClick $app $beat
    Assert-Harness (Wait-Status $app 'Selected: ' 'vote-13') 'a click on a beat selects it' "selected: $(Status $app 'Selected: ')" | Out-Null
    Assert-HarnessEqual (Status $app 'Thread: ') 'harbour-vote' 'and its thread'
    Send-HarnessKeys $app 'left'
    Assert-Harness (Wait-Status $app 'Selected: ' 'vote-10') 'the keyboard carries on from where the click was' "selected: $(Status $app 'Selected: ')" | Out-Null

    # --- Leaving ---------------------------------------------------------------------
    Send-HarnessKeys $app 'tab'
    Send-HarnessKeys $app 'right'
    Start-Sleep -Milliseconds 300
    Assert-HarnessEqual (Status $app 'Selected: ') 'vote-10' 'after Tab the arrow keys no longer move the selection: the map let the focus go'
} catch {
    Assert-Harness $false 'the scenario ran to the end' $_.Exception.Message | Out-Null
} finally {
    Stop-HarnessApp $app
}
exit (Complete-Harness -Path $ReportPath)
