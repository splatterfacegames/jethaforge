# Atomic inline tags in ProseEditor, with the real keyboard and mouse against
# the text-tools spike's target editor: the arrow keys step over a tag,
# Backspace and Delete remove all of it, a click in it lands beside it, and a
# selection takes all of it.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools/ui-harness/checks/spike-tags.ps1 -Exe <target>\release\slint-text-tools-spike.exe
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
    $edit = Find-HarnessElement -App $app -Name 'Target text' -ControlType Edit -TimeoutMs 10000
    Set-HarnessFocus $app $edit
    Send-HarnessKeys $app 'ctrl+a'
    $text = 'ab{1}cd{2}'
    Send-HarnessText $app $text
    $typed = Wait-Harness -TimeoutMs 2000 -Until { (Get-HarnessText $edit) -eq $text }
    Assert-Harness ([bool]$typed) 'a segment with two tags was typed' (Get-HarnessText $edit) | Out-Null
    function Caret { (Get-HarnessSelection $edit).Start }

    # --- The arrow keys ---------------------------------------------------------------
    Send-HarnessKeys $app 'ctrl+home'
    Send-HarnessKeys $app 'right' -Times 2
    Assert-HarnessEqual (Caret) 2 'two Rights reach the tag'
    Send-HarnessKeys $app 'right'
    Assert-HarnessEqual (Caret) 5 'the next Right steps over all of it'
    Send-HarnessKeys $app 'left'
    Assert-HarnessEqual (Caret) 2 'and Left steps back over it'

    # --- Selection --------------------------------------------------------------------
    Send-HarnessKeys $app 'shift+right'
    Assert-HarnessEqual (Get-HarnessSelection $edit).Text '{1}' 'Shift+Right selects the whole tag'
    Send-HarnessKeys $app 'shift+left'
    Assert-HarnessEqual (Get-HarnessSelection $edit).Text '' 'Shift+Left lets go of it'

    # --- Deleting ---------------------------------------------------------------------
    Send-HarnessKeys $app 'end'
    Send-HarnessKeys $app 'backspace'
    Assert-HarnessEqual (Get-HarnessText $edit) 'ab{1}cd' 'Backspace after a tag removes all of it'
    Send-HarnessKeys $app 'ctrl+z'
    Assert-HarnessEqual (Get-HarnessText $edit) $text 'one Ctrl+Z brings it back'
    Send-HarnessKeys $app 'ctrl+home'
    Send-HarnessKeys $app 'right' -Times 2
    Send-HarnessKeys $app 'delete'
    Assert-HarnessEqual (Get-HarnessText $edit) 'abcd{2}' 'Delete before a tag removes all of it'
    Send-HarnessKeys $app 'ctrl+z'
    Assert-HarnessEqual (Get-HarnessText $edit) $text 'and Ctrl+Z brings it back'
    Send-HarnessKeys $app 'ctrl+home'
    Send-HarnessKeys $app 'right'
    Send-HarnessKeys $app 'delete'
    Assert-HarnessEqual (Get-HarnessText $edit) 'a{1}cd{2}' 'Delete before a letter removes the letter'
    Send-HarnessKeys $app 'ctrl+z'

    # --- The mouse --------------------------------------------------------------------
    Send-HarnessKeys $app 'ctrl+home'
    $tag = Get-HarnessTextRectangle $edit '{1}'
    Assert-Harness ($null -ne $tag) 'the tag is on screen' | Out-Null
    Send-HarnessMouse $app $tag.CenterX $tag.CenterY -Click
    $caret = Caret
    Assert-Harness ($caret -eq 2 -or $caret -eq 5) 'a click in the tag puts the caret beside it, not in it' "caret at $caret" | Out-Null
    Send-HarnessText $app 'X'
    $after = Get-HarnessText $edit
    Assert-Harness ($after -eq 'abX{1}cd{2}' -or $after -eq 'ab{1}Xcd{2}') 'typing there leaves the tag whole' $after | Out-Null
} catch {
    Assert-Harness $false 'the scenario ran to the end' $_.Exception.Message | Out-Null
} finally {
    Stop-HarnessApp $app
}
exit (Complete-Harness -Path $ReportPath)
