# Find and replace and the context menu of ProseEditor, driven with the real
# keyboard and mouse against the text-tools spike.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools/ui-harness/checks/spike-editor.ps1 -Exe <target>\release\slint-text-tools-spike.exe
#
# Exit code: the number of failed checks.
param(
    [Parameter(Mandatory)][string]$Exe,
    [string]$ReportPath
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path (Split-Path $PSScriptRoot) 'UiHarness.psm1') -Force

Reset-HarnessResults
$app = Start-HarnessApp -Path $Exe -Arguments '--words', '300', '--rows', '2000'
try {
    Set-HarnessForeground $app
    $edit = Find-HarnessElement -App $app -Name 'Scene text' -ControlType Edit -TimeoutMs 10000
    Set-HarnessFocus $app $edit
    Send-HarnessKeys $app 'ctrl+home'
    $original = Get-HarnessText $edit
    $firstKeeper = $original.IndexOf('keeper')

    # --- Find -----------------------------------------------------------------------
    Send-HarnessKeys $app 'ctrl+f'
    $focused = Wait-Harness -TimeoutMs 2000 -Until { $now = Get-HarnessFocused; if ($now -and $now.Name -eq 'Find') { $now } }
    Assert-Harness ([bool]$focused) 'Ctrl+F puts the focus in the find field' "focus is on '$((Get-HarnessFocused).Name)'" | Out-Null
    Send-HarnessText $app 'keeper'
    $selection = Wait-Harness -TimeoutMs 2000 -Until { $now = Get-HarnessSelection $edit; if ($now -and $now.Text -eq 'keeper') { $now } }
    Assert-Harness ([bool]$selection) 'typing in the find field selects the first match in the text' | Out-Null
    Assert-HarnessEqual (Get-HarnessText $edit) $original 'typing in the find field does not change the text'
    if ($selection) { Assert-HarnessEqual $selection.Start $firstKeeper 'the first match is the first occurrence' }
    Send-HarnessKeys $app 'enter'
    $second = Wait-Harness -TimeoutMs 2000 -Until { $now = Get-HarnessSelection $edit; if ($now -and $selection -and $now.Start -gt $selection.Start) { $now } }
    Assert-Harness ($second -and $second.Text -eq 'keeper') 'Enter selects the next match' | Out-Null
    Send-HarnessKeys $app 'shift+enter'
    $back = Wait-Harness -TimeoutMs 2000 -Until { $now = Get-HarnessSelection $edit; if ($now -and $selection -and $now.Start -eq $selection.Start) { $now } }
    Assert-Harness ([bool]$back) 'Shift+Enter goes back to the previous match' | Out-Null
    $status = @(foreach ($element in (Find-HarnessElements -App $app -NameLike '* of *')) { if ($element.Current.Name -match '^[0-9]+ of [0-9]+$') { $element } })
    Assert-Harness ($status.Count -gt 0 -and $status[0].Current.Name -match '^1 of [0-9]+$') 'the find bar says which match of how many' "status: '$(if ($status.Count) { $status[0].Current.Name })'" | Out-Null
    Send-HarnessKeys $app 'esc'
    $focused = Wait-Harness -TimeoutMs 2000 -Until { $now = Get-HarnessFocused; if ($now -and $now.Name -eq 'Scene text') { $now } }
    Assert-Harness ([bool]$focused) 'Esc closes the find bar and returns the focus to the text' | Out-Null

    # --- Replace --------------------------------------------------------------------
    Send-HarnessKeys $app 'ctrl+home', 'ctrl+h'
    Wait-Harness -TimeoutMs 2000 -Until { (Get-HarnessFocused).Name -eq 'Find' } | Out-Null
    Send-HarnessKeys $app 'ctrl+a'
    Send-HarnessText $app 'keeper'
    $replace = Find-HarnessElement -App $app -Name 'Replace with' -TimeoutMs 2000
    Set-HarnessFocus $app $replace
    Send-HarnessText $app 'pilot'
    $count = ([regex]::Matches($original, 'keeper', 'IgnoreCase')).Count
    Assert-Harness ($count -ge 3) 'the scene has several matches to replace' "only $count" | Out-Null
    Send-HarnessKeys $app 'enter'
    $afterOne = Wait-Harness -TimeoutMs 2000 -Until { $now = Get-HarnessText $edit; if ($now -cne $original) { $now } }
    $expectedOne = ([regex]'(?i)keeper').Replace($original, 'pilot', 1)
    Assert-HarnessEqual $afterOne $expectedOne 'Enter in the replace field replaces the selected match only'
    Send-HarnessKeys $app 'ctrl+alt+enter'
    $expectedAll = [regex]::Replace($original, '(?i)keeper', 'pilot')
    $afterAll = Wait-Harness -TimeoutMs 2000 -Until { $now = Get-HarnessText $edit; if ($now -ceq $expectedAll) { $now } }
    Assert-Harness ([bool]$afterAll) "Ctrl+Alt+Enter replaces all the matches ($count)" "the text ends <$(Format-HarnessTail (Get-HarnessText $edit) 40)>" | Out-Null
    Send-HarnessKeys $app 'esc'
    Wait-Harness -TimeoutMs 2000 -Until { (Get-HarnessFocused).Name -eq 'Scene text' } | Out-Null
    Send-HarnessKeys $app 'ctrl+z'
    $undoneAll = Wait-Harness -TimeoutMs 2000 -Until { (Get-HarnessText $edit) -ceq $expectedOne }
    Assert-Harness ([bool]$undoneAll) 'one Ctrl+Z undoes Replace all' | Out-Null
    Send-HarnessKeys $app 'ctrl+z'
    $undoneOne = Wait-Harness -TimeoutMs 2000 -Until { (Get-HarnessText $edit) -ceq $original }
    Assert-Harness ([bool]$undoneOne) 'a second Ctrl+Z undoes the single replacement' | Out-Null

    # --- Context menu ---------------------------------------------------------------
    Send-HarnessKeys $app 'ctrl+home', 'shift+f10'
    $menu = Find-HarnessElement -App $app -Name 'Editor menu' -TimeoutMs 2000 -Optional
    Assert-Harness ($null -ne $menu) 'Shift+F10 opens the editor''s context menu' | Out-Null
    foreach ($label in 'Undo', 'Cut', 'Copy', 'Paste', 'Select all', 'Find') {
        Assert-Harness ($null -ne (Find-HarnessElement -App $app -Name $label -TimeoutMs 500 -Optional)) "the menu has $label" | Out-Null
    }
    Send-HarnessKeys $app 'end', 'up', 'enter'
    $all = Wait-Harness -TimeoutMs 2000 -Until { $now = Get-HarnessSelection $edit; if ($now -and $now.Text.Length -eq $original.Length) { $now } }
    Assert-Harness ([bool]$all) 'choosing Select all from the menu selects the whole text' | Out-Null
    Assert-Harness ($null -eq (Find-HarnessElement -App $app -Name 'Editor menu' -TimeoutMs 300 -Optional)) 'the menu closes after a choice' | Out-Null

    Send-HarnessClick $app $edit -Right -OffsetX 200 -OffsetY 60
    $menu = Find-HarnessElement -App $app -Name 'Editor menu' -TimeoutMs 2000 -Optional
    Assert-Harness ($null -ne $menu) 'a right click on the text opens the context menu' | Out-Null
    $copy = Find-HarnessElement -App $app -Name 'Copy' -TimeoutMs 500 -Optional
    Assert-Harness ($copy -and $copy.Current.IsEnabled) 'Copy is enabled while text is selected' | Out-Null
    Send-HarnessKeys $app 'esc'
    Assert-Harness ($null -eq (Find-HarnessElement -App $app -Name 'Editor menu' -TimeoutMs 300 -Optional)) 'Esc closes the menu' | Out-Null
    Assert-HarnessEqual (Get-HarnessText $edit) $original 'the text is unchanged at the end'
} catch {
    Assert-Harness $false 'the scenario ran to the end' $_.Exception.Message | Out-Null
} finally {
    Stop-HarnessApp $app
}
exit (Complete-Harness -Path $ReportPath)
