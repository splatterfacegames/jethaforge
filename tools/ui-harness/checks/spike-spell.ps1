# Spell checking in ProseEditor, with the real mouse and keyboard against the
# text-tools spike and the system's spell checker: the squiggle under a
# misspelled word, its suggestions in the context menu, the fix as one undo
# step, Ignore, and Japanese left alone.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools/ui-harness/checks/spike-spell.ps1 -Exe <target>\release\slint-text-tools-spike.exe
#
# "Add to the dictionary" is never chosen: it would write to the user's own
# dictionary. Exit code: the number of failed checks.
param(
    [Parameter(Mandatory)][string]$Exe,
    [string]$ReportPath
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path (Split-Path $PSScriptRoot) 'UiHarness.psm1') -Force

function Find-Named($app, [string]$name, [int]$timeout = 1500) { Find-HarnessElement -App $app -Name $name -TimeoutMs $timeout -Optional }
function Find-Like($app, [string]$like, [int]$timeout = 1500) { Find-HarnessElement -App $app -NameLike $like -TimeoutMs $timeout -Optional }
function Count-Of([string]$text, [string]$word) { ([regex]::Matches($text, [regex]::Escape($word))).Count }

Reset-HarnessResults
$app = Start-HarnessApp -Path $Exe -Arguments '--words', '300', '--rows', '2000'
try {
    Set-HarnessForeground $app
    $edit = Find-HarnessElement -App $app -Name 'Scene text' -ControlType Edit -TimeoutMs 10000
    Set-HarnessFocus $app $edit
    Send-HarnessKeys $app 'ctrl+home'
    $original = Get-HarnessText $edit
    $plain = Get-HarnessTextRectangle $edit 'ignored'

    # --- The squiggle -----------------------------------------------------------------
    $typo = Get-HarnessTextRectangle $edit 'teh'
    Assert-Harness ($null -ne $typo) 'the misspelled word is on screen' | Out-Null
    Send-HarnessMouse $app $plain.CenterX $plain.CenterY
    Send-HarnessMouse $app $typo.CenterX $typo.CenterY
    Assert-Harness ($null -ne (Find-Named $app 'Spelling: teh')) 'the system''s checker marks the misspelled word' | Out-Null

    # --- Suggestions in the context menu -------------------------------------------
    Send-HarnessMouse $app $typo.CenterX $typo.CenterY -Right
    Assert-Harness ($null -ne (Find-Named $app 'Editor menu' 2000)) 'a right click on it opens the context menu' | Out-Null
    # The menu also names its highlighted item in a live region; the item itself is the button.
    $suggestion = Find-HarnessElement -App $app -Name 'the' -ControlType Button -TimeoutMs 1500 -Optional
    Assert-Harness ($null -ne $suggestion) 'the menu offers the correction' | Out-Null
    Assert-Harness ($null -ne (Find-Like $app 'Ignore *teh*')) 'and to ignore the word' | Out-Null
    Assert-Harness ($null -ne (Find-Like $app 'Add *teh* to the dictionary')) 'and to add it to the dictionary' | Out-Null
    Assert-Harness ($null -ne (Find-Named $app 'Paste')) 'above the editor''s own items' | Out-Null
    Send-HarnessClick $app $suggestion
    $fixed = Wait-Harness -TimeoutMs 2000 -Until { (Count-Of (Get-HarnessText $edit) 'teh') -eq (Count-Of $original 'teh') - 1 }
    $expected = ([regex]'teh').Replace($original, 'the', 1)
    Assert-Harness ([bool]$fixed) 'choosing it corrects that word' | Out-Null
    Assert-HarnessEqual (Get-HarnessText $edit) $expected 'and nothing else'
    Assert-Harness ($null -eq (Find-Named $app 'Editor menu' 300)) 'the menu closes' | Out-Null
    Send-HarnessKeys $app 'ctrl+z'
    Assert-HarnessEqual (Get-HarnessText $edit) $original 'one Ctrl+Z puts the misspelling back'

    # --- A correct word has no spelling items ----------------------------------------
    Send-HarnessMouse $app $plain.CenterX $plain.CenterY -Right
    Assert-Harness ($null -ne (Find-Named $app 'Editor menu' 2000)) 'a right click on a correct word opens the menu' | Out-Null
    Assert-Harness ($null -eq (Find-Like $app 'Ignore *' 400)) 'with no spelling items' | Out-Null
    Send-HarnessKeys $app 'esc'

    # --- Ignore -----------------------------------------------------------------------
    $second = Get-HarnessTextRectangle $edit 'recieved'
    Assert-Harness ($null -ne $second) 'a second misspelled word is on screen' | Out-Null
    Send-HarnessMouse $app $second.CenterX $second.CenterY
    Assert-Harness ($null -ne (Find-Named $app 'Spelling: recieved')) 'it is marked' | Out-Null
    Send-HarnessMouse $app $second.CenterX $second.CenterY -Right
    $ignore = Find-HarnessElement -App $app -NameLike 'Ignore *recieved*' -ControlType Button -TimeoutMs 2000 -Optional
    Assert-Harness ($null -ne $ignore) 'its menu offers to ignore it' | Out-Null
    Send-HarnessClick $app $ignore
    Send-HarnessMouse $app $plain.CenterX $plain.CenterY
    Send-HarnessMouse $app $second.CenterX $second.CenterY
    Assert-Harness ($null -eq (Find-Named $app 'Spelling: recieved' 600)) 'after Ignore the word is no longer marked' | Out-Null
    Assert-HarnessEqual (Get-HarnessText $edit) $original 'and the text is unchanged'
    Send-HarnessMouse $app $typo.CenterX $typo.CenterY
    Assert-Harness ($null -ne (Find-Named $app 'Spelling: teh')) 'the other misspelling still is' | Out-Null

    # --- Typing: a new misspelling is marked, Japanese is not --------------------------
    # U+706F U+53F0 U+5B88 U+306F U+6D77 U+3092 U+898B U+305F: a Japanese sentence.
    $japanese = -join ([char[]](0x706F, 0x53F0, 0x5B88, 0x306F, 0x6D77, 0x3092, 0x898B, 0x305F))
    Send-HarnessKeys $app 'ctrl+home'
    Send-HarnessText $app "$japanese xqzvw "
    $typed = Wait-Harness -TimeoutMs 2000 -Until { (Get-HarnessText $edit).StartsWith("$japanese xqzvw ") }
    Assert-Harness ([bool]$typed) 'Japanese and a misspelled word were typed at the start' | Out-Null
    $nonsense = Get-HarnessTextRectangle $edit 'xqzvw'
    Send-HarnessMouse $app $nonsense.CenterX $nonsense.CenterY
    Assert-Harness ($null -ne (Find-Named $app 'Spelling: xqzvw')) 'the typed misspelling is marked as it is typed' | Out-Null
    $kana = Get-HarnessTextRectangle $edit $japanese
    Assert-Harness ($null -ne $kana) 'the Japanese is on screen' | Out-Null
    Send-HarnessMouse $app $plain.CenterX ($plain.CenterY + 200)
    Send-HarnessMouse $app $kana.CenterX $kana.CenterY
    Assert-Harness ($null -eq (Find-Like $app 'Spelling: *' 600)) 'the Japanese is not marked' | Out-Null
} catch {
    Assert-Harness $false 'the scenario ran to the end' $_.Exception.Message | Out-Null
} finally {
    Stop-HarnessApp $app
}
exit (Complete-Harness -Path $ReportPath)
