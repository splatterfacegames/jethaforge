# Types Japanese into a text field of an app through the real Microsoft IME and
# checks what lands in the field.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Test-Ime.ps1 `
#       -Exe path\to\app.exe -Arguments '--flag','value' -EditName 'Scene text' `
#       [-ComposingLike 'IME composing*'] [-ReportPath ime.txt]
#
# -EditName is the accessible name of the text field (UI Automation Name).
# -ComposingLike is optional: the name wildcard of an element the app shows
# only while a composition is in progress, with the composing text in its
# name. With it the script also checks the app's own view of the composition.
#
# It sends real key presses, so the app window must be allowed to come to the
# front and nobody should type while it runs (about 15 seconds).
# Exit code: the number of failed checks.
param(
    [Parameter(Mandatory)][string]$Exe,
    [string[]]$Arguments = @(),
    [Parameter(Mandatory)][string]$EditName,
    [string]$ComposingLike,
    [string]$ReportPath
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'UiHarness.psm1') -Force

# Non-ASCII text is built from code points so the script is the same in any encoding.
function Text([int[]]$CodePoints) { -join ($CodePoints | ForEach-Object { [char]$_ }) }
$hiraganaNihongo = Text 0x306B, 0x307B, 0x3093, 0x3054   # nihongo in hiragana
$kanjiNihongo = Text 0x65E5, 0x672C, 0x8A9E             # the usual first conversion
$hiraganaKa = Text 0x304B

Reset-HarnessResults
$app = Start-HarnessApp -Path $Exe -Arguments $Arguments
try {
    Set-HarnessForeground $app
    $edit = Find-HarnessElement -App $app -Name $EditName -ControlType Edit -TimeoutMs 10000
    Set-HarnessFocus $app $edit
    Send-HarnessKeys $app 'ctrl+end'
    Start-Sleep -Milliseconds 300
    $before = Get-HarnessText $edit
    $focused = Get-HarnessFocused
    Assert-HarnessEqual $focused.Name $EditName 'the text field has the keyboard focus'

    $state = Enable-HarnessJapaneseIme $app
    Assert-HarnessEqual $state.Language '0411' 'the window is on the Japanese layout'
    Assert-Harness $state.Open 'the IME is open' "IME state: $($state | Out-String)" | Out-Null
    Assert-Harness $state.Hiragana 'the IME is in hiragana mode' "conversion mode 0x$('{0:x}' -f $state.ConversionMode)" | Out-Null

    # 1. Compose.
    Send-HarnessRomaji $app 'nihongo'
    Start-Sleep -Milliseconds 500
    # UI Automation gives the text as shown. Toolkits differ on whether that includes the
    # composition, so both are accepted; what must not happen is anything else.
    $shown = Get-HarnessText $edit
    Assert-Harness (($shown -ceq $before + $hiraganaNihongo) -or ($shown -ceq $before)) 'while composing, the field shows its text with at most the hiragana composition added at the caret' "it ends with <$(Format-HarnessTail $shown 30)>" | Out-Null
    Write-HarnessNote ("while composing, UI Automation reports the field's text " + $(if ($shown -ceq $before) { 'without' } else { 'with' }) + ' the composition')
    if ($ComposingLike) {
        $composing = Find-HarnessElement -App $app -NameLike $ComposingLike -TimeoutMs 2000 -Optional
        Assert-Harness ($null -ne $composing) 'the app reports a composition in progress' "no element named like '$ComposingLike'" | Out-Null
        if ($composing) {
            Assert-Harness ($composing.Current.Name.Contains($hiraganaNihongo)) 'the app shows the romaji composed to hiragana' "the element reads '$($composing.Current.Name)'" | Out-Null
        }
    }

    # 2. Convert.
    Send-HarnessKeys $app 'space'
    Start-Sleep -Milliseconds 600
    $shown = Get-HarnessText $edit
    Assert-Harness (($shown -ceq $before + $kanjiNihongo) -or ($shown -ceq $before)) 'while converting, the field shows its text with at most the kanji candidate added at the caret' "it ends with <$(Format-HarnessTail $shown 30)>" | Out-Null
    $candidate = $null
    if ($ComposingLike) {
        $composing = Find-HarnessElement -App $app -NameLike $ComposingLike -TimeoutMs 2000 -Optional
        if ($composing) {
            $candidate = $composing.Current.Name
            Assert-Harness ($candidate.Contains($kanjiNihongo)) 'Space converts the composition to kanji' "the element reads '$candidate'" | Out-Null
        }
    }

    # 3. Commit.
    Send-HarnessKeys $app 'enter'
    $after = Wait-Harness -TimeoutMs 3000 -Until { $now = Get-HarnessText $edit; if ($now -cne $before) { $now } }
    if (-not $after) { $after = Get-HarnessText $edit }
    $committed = if ($after.StartsWith($before)) { $after.Substring($before.Length) } else { $after }
    Assert-HarnessEqual $committed $kanjiNihongo 'Enter commits the converted text at the caret, once'
    if ($ComposingLike) {
        $gone = Wait-Harness -TimeoutMs 2000 -Until { -not (Find-HarnessElement -App $app -NameLike $ComposingLike -TimeoutMs 100 -Optional) }
        Assert-Harness ([bool]$gone) 'the app reports the composition over after the commit' | Out-Null
    }
    $selection = Get-HarnessSelection $edit
    Assert-Harness ($selection -and $selection.Start -eq $after.Length -and $selection.End -eq $after.Length) 'the caret is after the committed text' "caret at $($selection.Start)..$($selection.End), text length $($after.Length)" | Out-Null

    # 4. Undo takes the commit out again.
    Send-HarnessKeys $app 'ctrl+z'
    $undone = Wait-Harness -TimeoutMs 2000 -Until { (Get-HarnessText $edit) -ceq $before }
    Assert-Harness ([bool]$undone) 'Ctrl+Z removes the committed text' "the field now ends with '$((Get-HarnessText $edit) | ForEach-Object { $_.Substring([Math]::Max(0, $_.Length - 20)) })'" | Out-Null

    # 5. A cancelled composition leaves nothing behind.
    Send-HarnessRomaji $app 'ka'
    Start-Sleep -Milliseconds 400
    if ($ComposingLike) {
        $composing = Find-HarnessElement -App $app -NameLike $ComposingLike -TimeoutMs 1500 -Optional
        Assert-Harness ($composing -and $composing.Current.Name.Contains($hiraganaKa)) 'a second composition starts' | Out-Null
    }
    Send-HarnessKeys $app 'esc'
    Start-Sleep -Milliseconds 400
    if ($ComposingLike -and (Find-HarnessElement -App $app -NameLike $ComposingLike -TimeoutMs 300 -Optional)) {
        # The Microsoft IME may need Esc twice: once to clear the conversion, once to cancel.
        Send-HarnessKeys $app 'esc'
        Start-Sleep -Milliseconds 400
    }
    Assert-HarnessEqual (Get-HarnessText $edit) $before 'Esc cancels a composition without inserting anything'
    if ($ComposingLike) {
        Assert-Harness (-not (Find-HarnessElement -App $app -NameLike $ComposingLike -TimeoutMs 300 -Optional)) 'the app reports no composition after the cancel' | Out-Null
    }

    # 6. With the IME closed the same keys type Latin letters.
    Disable-HarnessJapaneseIme $app
    Start-Sleep -Milliseconds 300
    Send-HarnessRomaji $app 'ka'
    $latin = Wait-Harness -TimeoutMs 2000 -Until { (Get-HarnessText $edit) -ceq ($before + 'ka') }
    Assert-Harness ([bool]$latin) 'with the IME closed, the keys type Latin letters' | Out-Null
} catch {
    Assert-Harness $false 'the scenario ran to the end' $_.Exception.Message | Out-Null
} finally {
    try { Disable-HarnessJapaneseIme $app } catch { }
    Stop-HarnessApp $app
}
exit (Complete-Harness -Path $ReportPath)
