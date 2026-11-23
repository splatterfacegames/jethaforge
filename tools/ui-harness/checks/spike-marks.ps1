# Decorations in ProseEditor, with the real mouse and keyboard against the
# text-tools spike: the tooltip on hover, a click on a link, a click on plain
# and on decorated text placing the caret, and what the caret is in.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools/ui-harness/checks/spike-marks.ps1 -Exe <target>\release\slint-text-tools-spike.exe
#
# Exit code: the number of failed checks.
param(
    [Parameter(Mandatory)][string]$Exe,
    [string]$ReportPath
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path (Split-Path $PSScriptRoot) 'UiHarness.psm1') -Force

function Find-Named($app, [string]$name) { Find-HarnessElement -App $app -Name $name -TimeoutMs 1500 -Optional }

Reset-HarnessResults
$app = Start-HarnessApp -Path $Exe -Arguments '--words', '300', '--rows', '2000'
try {
    Set-HarnessForeground $app
    $edit = Find-HarnessElement -App $app -Name 'Scene text' -ControlType Edit -TimeoutMs 10000
    Set-HarnessFocus $app $edit
    Send-HarnessKeys $app 'ctrl+home'
    $original = Get-HarnessText $edit

    # --- Hover ----------------------------------------------------------------------
    $term = Get-HarnessTextRectangle $edit 'harbour master'
    Assert-Harness ($null -ne $term) 'the glossary term is on screen' | Out-Null
    $plain = Get-HarnessTextRectangle $edit 'ignored'
    Send-HarnessMouse $app $plain.CenterX $plain.CenterY
    Assert-Harness ($null -eq (Find-HarnessElement -App $app -Name 'Glossary: harbour master' -TimeoutMs 400 -Optional)) 'nothing is shown over plain text' | Out-Null
    Send-HarnessMouse $app $term.CenterX $term.CenterY
    $tip = Find-Named $app 'Glossary: harbour master'
    Assert-Harness ($null -ne $tip) 'resting the pointer on a glossary term shows what it is' | Out-Null
    $typo = Get-HarnessTextRectangle $edit 'teh'
    if ($typo) {
        Send-HarnessMouse $app $typo.CenterX $typo.CenterY
        Assert-Harness ($null -ne (Find-Named $app 'Spelling: teh')) 'and on a misspelling that it is one' | Out-Null
    } else {
        Write-HarnessNote 'no typo in the visible part of this scene; the squiggle hover was not checked'
    }
    Send-HarnessMouse $app $plain.CenterX $plain.CenterY
    $gone = Wait-Harness -TimeoutMs 1500 -Until { -not (Find-HarnessElement -App $app -Name 'Glossary: harbour master' -TimeoutMs 100 -Optional) }
    Assert-Harness ([bool]$gone) 'the tooltip goes when the pointer leaves' | Out-Null

    # --- Clicks ---------------------------------------------------------------------
    # On decorated text that is not interactive, a click just places the caret.
    Send-HarnessMouse $app $term.CenterX $term.CenterY -Click
    $caret = Get-HarnessSelection $edit
    $termStart = $original.IndexOf('harbour master')
    Assert-Harness ($caret -and $caret.Start -ge $termStart -and $caret.Start -le $termStart + 14 -and $caret.Text -eq '') 'a click on a glossary term places the caret in it' "caret at $($caret.Start), the term is at $termStart" | Out-Null
    Assert-Harness ($null -eq (Find-HarnessElement -App $app -NameLike 'Activated:*' -TimeoutMs 300 -Optional)) 'and activates nothing' | Out-Null
    # With the caret in it, the mark is what a screen reader is told (a live region).
    Send-HarnessMouse $app $plain.CenterX ($plain.CenterY + 200)
    $told = @(foreach ($element in (Find-HarnessElements -App $app -Name 'Glossary: harbour master')) { $element })
    Assert-Harness ($told.Count -ge 1) 'the mark the caret is in is exposed by name' | Out-Null

    # A link is interactive: a click activates it.
    $link = Get-HarnessTextRectangle $edit '[[marker-1]]'
    Assert-Harness ($null -ne $link) 'the marker link is on screen' | Out-Null
    Send-HarnessMouse $app $link.CenterX $link.CenterY -Click
    $activated = Find-Named $app 'Activated: marker-1'
    Assert-Harness ($null -ne $activated) 'a click on a link activates it' | Out-Null

    # From the keyboard: arrow into the link and it is announced by name.
    Send-HarnessKeys $app 'ctrl+home'
    $linkStart = $original.IndexOf('[[marker-1]]')
    Send-HarnessKeys $app 'right' -Times ($linkStart + 3)
    $named = Find-Named $app 'Link: marker-1'
    Assert-Harness ($null -ne $named) 'moving the caret into a link exposes its name' | Out-Null
    Assert-HarnessEqual (Get-HarnessText $edit) $original 'the text is unchanged at the end'
} catch {
    Assert-Harness $false 'the scenario ran to the end' $_.Exception.Message | Out-Null
} finally {
    Stop-HarnessApp $app
}
exit (Complete-Harness -Path $ReportPath)
