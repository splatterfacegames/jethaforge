# ThreadMap with the real keyboard and mouse, against the thread-map example
# (the Story Lines design's sample story): the arrow keys along a thread and
# between threads, Enter, the Menu key, a click on a beat, zoom, placing an idea
# with the keyboard, dragging one on with the mouse, the grid of the same
# records, and Tab out again.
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
    # The focus comes to the map (the toolbar is before it in the Tab order).
    # A click on the map where nothing is gives it the focus.
    Send-HarnessClick $app (Find-HarnessElement -App $app -Name 'Story lines' -TimeoutMs 2000) -OffsetX 12 -OffsetY 8
    Assert-Harness (Wait-Status $app 'Selected: ' 'corran-1') 'coming into the map selects the first place of the first thread' "selected: $(Status $app 'Selected: ')" | Out-Null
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

    # --- Zoom ------------------------------------------------------------------------
    Assert-HarnessEqual (Status $app 'Zoom: ') '100%' 'the map starts at its own size'
    Send-HarnessKeys $app 'ctrl+plus'
    Assert-Harness (Wait-Status $app 'Zoom: ' '125%') 'Ctrl with plus makes it larger' "zoom: $(Status $app 'Zoom: ')" | Out-Null
    Send-HarnessKeys $app 'left'
    Assert-Harness (Wait-Status $app 'Selected: ' 'vote-6') 'and the keyboard still walks it at that size' "selected: $(Status $app 'Selected: ')" | Out-Null
    $larger = @(foreach ($element in (Find-HarnessElements -App $app -Name 'Chapter 13. Beat: the harbourmaster changes sides')) { $element })[0]
    Send-HarnessClick $app $larger
    Assert-Harness (Wait-Status $app 'Selected: ' 'vote-13') 'and a click still lands on the beat' "selected: $(Status $app 'Selected: ')" | Out-Null
    Send-HarnessKeys $app 'ctrl+0'
    Assert-Harness (Wait-Status $app 'Zoom: ' '100%') 'Ctrl with 0 puts it back' "zoom: $(Status $app 'Zoom: ')" | Out-Null

    # --- Placing an idea with the keyboard ---------------------------------------------
    $place = Find-HarnessElement -App $app -Name 'Place: The bell rings on its own' -ControlType Button -TimeoutMs 2000
    Send-HarnessClick $app $place
    Send-HarnessKeys $app 'right' -Times 2
    Send-HarnessKeys $app 'down'
    Assert-HarnessEqual (Status $app 'Selected: ') 'vote-13' 'while placing, the arrow keys move the idea, not the selection'
    Send-HarnessKeys $app 'enter'
    Assert-Harness (Wait-Status $app 'Placed: ' 'idea-bell at chapter 15, row 5') 'Enter puts the idea down two chapters on and one thread down' "placed: $(Status $app 'Placed: ')" | Out-Null
    Send-HarnessClick $app $place
    Send-HarnessKeys $app 'esc'
    Assert-Harness (Wait-Status $app 'Placed: ' 'given up') 'Esc gives up' "placed: $(Status $app 'Placed: ')" | Out-Null

    # --- Dragging an idea onto the map with the mouse ----------------------------------
    $idea = Find-HarnessElement -App $app -Name 'Place: A second ledger in Ilse''s hand' -ControlType Button -TimeoutMs 2000
    $target = @(foreach ($element in (Find-HarnessElements -App $app -Name 'Chapter 8. Beat: the clock is wound and runs backwards')) { $element })[0]
    $from = $idea.Current.BoundingRectangle
    $to = $target.Current.BoundingRectangle
    Send-HarnessDrag $app ([int]($from.X + $from.Width / 2)) ([int]($from.Y + $from.Height / 2)) ([int]($to.X + $to.Width / 2)) ([int]($to.Y + $to.Height / 2))
    Assert-Harness (Wait-Status $app 'Placed: ' 'idea-ledger at chapter 8, row 3') 'an idea dragged onto a chapter of a thread is dropped there' "placed: $(Status $app 'Placed: ')" | Out-Null

    # --- The grid: the same records as a table -----------------------------------------
    Send-HarnessClick $app (Find-HarnessElement -App $app -Name 'Grid' -ControlType Button -TimeoutMs 2000)
    Assert-Harness ($null -ne (Find-HarnessElement -App $app -Name 'Story lines as a grid' -TimeoutMs 3000 -Optional)) 'the grid is there, by the name the app gave it' | Out-Null
    $cell = @(foreach ($element in (Find-HarnessElements -App $app -NameLike '5, Mara & Ilse. Chapter 5.*')) { $element })[0]
    Assert-Harness ($null -ne $cell) 'a cell is named by its row, its thread and what is in it' | Out-Null
    Send-HarnessClick $app $cell
    Assert-Harness ((Wait-Status $app 'Selected: ' 'mara-5') -and (Status $app 'Thread: ') -eq 'mara-ilse') 'a click on a cell selects what is in it' "thread: $(Status $app 'Thread: '), selected: $(Status $app 'Selected: ')" | Out-Null
    Send-HarnessKeys $app 'left'
    Assert-Harness ((Wait-Status $app 'Thread: ' 'corran') -and (Status $app 'Selected: ') -eq 'none') 'Left moves a thread over; an empty cell selects nothing' "thread: $(Status $app 'Thread: '), selected: $(Status $app 'Selected: ')" | Out-Null
    Send-HarnessKeys $app 'up'
    Assert-Harness (Wait-Status $app 'Selected: ' 'corran-4') 'Up moves a chapter back' "selected: $(Status $app 'Selected: ')" | Out-Null
    Send-HarnessKeys $app 'enter'
    Assert-Harness (Wait-Status $app 'Activated: ' 'corran-4') 'Enter activates what is in the cell' "activated: $(Status $app 'Activated: ')" | Out-Null
    # Back on the map the same beat is selected.
    Send-HarnessClick $app (Find-HarnessElement -App $app -Name 'Map' -ControlType Button -TimeoutMs 2000)
    Assert-HarnessEqual (Status $app 'Selected: ') 'corran-4' 'the map and the grid share the selection'
    $again = @(foreach ($element in (Find-HarnessElements -App $app -Name 'Chapter 10. Beat: the count is disputed')) { $element })[0]
    Send-HarnessClick $app $again
    Assert-Harness (Wait-Status $app 'Selected: ' 'vote-10') 'and the map is live again' "selected: $(Status $app 'Selected: ')" | Out-Null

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
