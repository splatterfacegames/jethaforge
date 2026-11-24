# Types Korean into a text field of an app through the real Microsoft Korean
# IME and checks what lands in the field: syllables composed from jamo, a
# Backspace that takes one jamo out of the syllable being composed, the commit,
# and Latin letters again with the IME closed.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Test-ImeKorean.ps1 `
#       -Exe path\to\app.exe -Arguments '--flag','value' -EditName 'Scene text' [-ReportPath ime-korean.txt]
#
# If Korean is not one of the user's input languages it is added for the length
# of the check and taken out again (no administrator needed; the language
# switcher shows it meanwhile).
#
# It sends real key presses: nobody should type while it runs (about 15 seconds).
# Exit code: the number of failed checks.
param(
    [Parameter(Mandatory)][string]$Exe,
    [string[]]$Arguments = @(),
    [Parameter(Mandatory)][string]$EditName,
    [string]$ReportPath
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'UiHarness.psm1') -Force

# Non-ASCII text is built from code points so the script is the same in any encoding.
function Text([int[]]$CodePoints) { -join ($CodePoints | ForEach-Object { [char]$_ }) }
function Show([string]$Text) { ($Text.ToCharArray() | ForEach-Object { 'U+{0:X4}' -f [int]$_ }) -join ' ' }
$hangeul = Text 0xD55C, 0xAE00     # "hangeul", typed g k s r m f on a two-set keyboard
$han = Text 0xD55C                 # g k s
$ha = Text 0xD558                  # g k

Reset-HarnessResults
# Saved before anything is changed, under the harness lock: see Save-HarnessInputLanguages.
$languages = Save-HarnessInputLanguages
$app = $null
try {
    if (Add-HarnessInputLanguage 'ko') { Write-HarnessNote 'Korean was added to the input languages for this check and is taken out again at the end' }
    $app = Start-HarnessApp -Path $Exe -Arguments $Arguments
    Set-HarnessForeground $app
    $edit = Find-HarnessElement -App $app -Name $EditName -ControlType Edit -TimeoutMs 10000
    Set-HarnessFocus $app $edit
    Send-HarnessKeys $app 'ctrl+end'
    Start-Sleep -Milliseconds 300
    $before = Get-HarnessText $edit

    $state = Enable-HarnessIme $app '00000412' 1
    Assert-HarnessEqual $state.Language '0412' 'the window is on the Korean layout'
    Assert-Harness (($state.ConversionMode -band 1) -ne 0) 'the IME is in Hangul mode' "conversion mode 0x$('{0:x}' -f $state.ConversionMode)" | Out-Null

    # 1. Jamo compose into syllables. The first syllable is committed when the second starts.
    Send-HarnessRomaji $app 'gksrmf'
    Start-Sleep -Milliseconds 600
    $shown = Get-HarnessText $edit
    Assert-Harness (($shown -ceq $before + $hangeul) -or ($shown -ceq $before + $han)) 'six jamo make two syllables, the second still composing' "the field ends with $(Show (Format-HarnessTail $shown 4))" | Out-Null

    # 2. Backspace takes one jamo out of the syllable being composed.
    Send-HarnessKeys $app 'backspace'
    Start-Sleep -Milliseconds 400
    Send-HarnessKeys $app 'right'
    $after = Wait-Harness -TimeoutMs 2000 -Until { $now = Get-HarnessText $edit; if ($now -cne $before -and $now.Length -eq $before.Length + 2) { $now } }
    if (-not $after) { $after = Get-HarnessText $edit }
    $committed = if ($after.StartsWith($before)) { $after.Substring($before.Length) } else { $after }
    $geu = Text 0xADF8             # the second syllable without its final consonant
    Assert-HarnessEqual (Show $committed) (Show ($han + $geu)) 'Backspace removes one jamo, and moving on commits the syllable'

    # 3. Undo and a clean field.
    Send-HarnessKeys $app 'ctrl+a'
    Send-HarnessKeys $app 'delete'
    Send-HarnessRomaji $app 'gk'
    Start-Sleep -Milliseconds 400
    Send-HarnessKeys $app 'space'
    $spaced = Wait-Harness -TimeoutMs 2000 -Until { (Get-HarnessText $edit) -ceq ($ha + ' ') }
    Assert-Harness ([bool]$spaced) 'Space commits the syllable and types a space' "the field holds $(Show (Get-HarnessText $edit))" | Out-Null

    # 4. With the IME closed the same keys type Latin letters.
    Disable-HarnessIme $app
    Start-Sleep -Milliseconds 300
    Send-HarnessRomaji $app 'gk'
    $latin = Wait-Harness -TimeoutMs 2000 -Until { (Get-HarnessText $edit) -ceq ($ha + ' gk') }
    Assert-Harness ([bool]$latin) 'with the IME closed, the keys type Latin letters' "the field holds $(Show (Get-HarnessText $edit))" | Out-Null
} catch {
    Assert-Harness $false 'the scenario ran to the end' $_.Exception.Message | Out-Null
} finally {
    if ($app) { try { Disable-HarnessIme $app } catch { } }
    # Before the lock is given up, so no other check sees the temporary list.
    $back = Restore-HarnessInputLanguages $languages
    Assert-Harness $back "the user's input languages are back as they were" "now: $((Get-HarnessInputMethods) -join '; ')" | Out-Null
    if ($app) { Stop-HarnessApp $app } else { Exit-HarnessLock }
}
exit (Complete-Harness -Path $ReportPath)
