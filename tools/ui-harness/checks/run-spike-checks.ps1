# jethaForge's own run of the harness: the real-IME and NVDA checks against the
# text-tools spike. Build the spike first:
#
#   cargo build --release --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-text-tools-spike
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools/ui-harness/checks/run-spike-checks.ps1 -Exe <target>\release\slint-text-tools-spike.exe
#
# Reports go to -OutDirectory (default docs/evidence/slint-text-tools). Real
# keys are sent for about three minutes: leave the keyboard alone meanwhile.
# Exit code: the number of failed checks.
param(
    [Parameter(Mandatory)][string]$Exe,
    [string]$OutDirectory,
    [string]$WorkDirectory = (Join-Path $env:TEMP 'ui-harness-spike')
)
$ErrorActionPreference = 'Stop'
# Not a parameter default: Windows PowerShell 5.1 has no $PSScriptRoot there under -File.
if (-not $OutDirectory) { $OutDirectory = Join-Path $PSScriptRoot '..\..\..\docs\evidence\slint-text-tools' }
$harness = Split-Path $PSScriptRoot
New-Item -ItemType Directory -Force -Path $OutDirectory, $WorkDirectory | Out-Null
$arguments = '--words', '300', '--rows', '2000'
$failed = 0

Write-Host "`n== Japanese IME, scene editor"
& (Join-Path $harness 'Test-Ime.ps1') -Exe $Exe -Arguments $arguments -EditName 'Scene text' -ComposingLike 'IME composing*' -ReportPath (Join-Path $OutDirectory 'ime-scene.txt')
$failed += $LASTEXITCODE

Write-Host "`n== Korean IME, target editor"
& (Join-Path $harness 'Test-ImeKorean.ps1') -Exe $Exe -Arguments $arguments -EditName 'Target text' -ReportPath (Join-Path $OutDirectory 'ime-korean.txt')
$failed += $LASTEXITCODE

Write-Host "`n== Emoji and combining sequences, target editor"
& (Join-Path $harness 'Test-Clusters.ps1') -Exe $Exe -Arguments $arguments -EditName 'Target text' -ReportPath (Join-Path $OutDirectory 'clusters.txt')
$failed += $LASTEXITCODE

Write-Host "`n== Japanese IME, target editor"
& (Join-Path $harness 'Test-Ime.ps1') -Exe $Exe -Arguments $arguments -EditName 'Target text' -ReportPath (Join-Path $OutDirectory 'ime-target.txt')
$failed += $LASTEXITCODE

Write-Host "`n== Microsoft Japanese IME, scene editor"
& (Join-Path $harness 'Test-Ime.ps1') -Exe $Exe -Arguments $arguments -EditName 'Scene text' -ComposingLike 'IME composing*' -JapaneseIme Microsoft -ReportPath (Join-Path $OutDirectory 'ime-microsoft-scene.txt')
$failed += $LASTEXITCODE

Write-Host "`n== Microsoft Japanese IME, target editor"
& (Join-Path $harness 'Test-Ime.ps1') -Exe $Exe -Arguments $arguments -EditName 'Target text' -JapaneseIme Microsoft -ReportPath (Join-Path $OutDirectory 'ime-microsoft-target.txt')
$failed += $LASTEXITCODE

Write-Host "`n== Find, replace and the context menu"
& (Join-Path $PSScriptRoot 'spike-editor.ps1') -Exe $Exe -ReportPath (Join-Path $OutDirectory 'editor.txt')
$failed += $LASTEXITCODE

Write-Host "`n== Decorations: hover, click, the mark under the caret"
& (Join-Path $PSScriptRoot 'spike-marks.ps1') -Exe $Exe -ReportPath (Join-Path $OutDirectory 'marks.txt')
$failed += $LASTEXITCODE

Write-Host "`n== Spell checking: squiggles, suggestions in the context menu, Ignore"
& (Join-Path $PSScriptRoot 'spike-spell.ps1') -Exe $Exe -ReportPath (Join-Path $OutDirectory 'spell.txt')
$failed += $LASTEXITCODE

Write-Host "`n== Atomic tags: arrows, selection, Backspace and Delete, a click"
& (Join-Path $PSScriptRoot 'spike-tags.ps1') -Exe $Exe -ReportPath (Join-Path $OutDirectory 'tags.txt')
$failed += $LASTEXITCODE

Write-Host "`n== NVDA"
& (Join-Path $harness 'Test-Nvda.ps1') -Exe $Exe -Arguments $arguments -Steps (Join-Path $PSScriptRoot 'spike-nvda.psd1') -WorkDirectory $WorkDirectory -ReportPath (Join-Path $OutDirectory 'nvda.txt')
$failed += $LASTEXITCODE
Copy-Item (Join-Path $WorkDirectory 'speech.txt') (Join-Path $OutDirectory 'nvda-speech.txt') -Force

Write-Host "`n$failed check(s) failed in total"
exit $failed
