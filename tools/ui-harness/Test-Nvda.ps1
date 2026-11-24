# Runs an app under the NVDA screen reader, presses real keys, and checks what
# NVDA says, as recorded in its own log.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Test-Nvda.ps1 `
#       -Exe path\to\app.exe -Arguments '--flag','value' -Steps my-steps.psd1 `
#       [-WorkDirectory out\nvda] [-ReportPath nvda.txt]
#
# The steps file is a PowerShell data file holding @{ Steps = @( ... ) }. Each
# step is a hashtable. It does one action and then checks the speech that
# followed it:
#
#   Name     what the step checks (the line in the report)
#   Focus    give the element with this accessible name the focus (UI Automation)
#   ControlType  with Focus: the element's control type, such as 'Edit', when the name alone is not enough
#   Press    chords to press, such as 'ctrl+e' or 'down' (a string or a list)
#   Times    press them this many times (default 1)
#   Type     text to type as Unicode characters
#   Expect   text NVDA must speak after the action (a string, or a list: all
#            of them); compared without regard to case
#   Absent   text NVDA must NOT speak after the action (a string or a list)
#   KnownGap why Expect is not met yet; the step is then reported as a known
#            gap instead of a failure (and noted when it starts passing)
#
# A step with no Expect and no Absent is only an action; what NVDA said is
# still written to the transcript. The whole transcript goes to
# <WorkDirectory>\speech.txt and NVDA's log to <WorkDirectory>\nvda.log.
#
# NVDA runs as a portable copy with no speech synthesiser, so nothing is heard
# and nothing is installed. Real key presses are sent: nobody should type while
# it runs. Exit code: the number of failed checks.
param(
    [Parameter(Mandatory)][string]$Exe,
    [string[]]$Arguments = @(),
    [Parameter(Mandatory)][string]$Steps,
    [string]$WorkDirectory = (Join-Path $env:TEMP 'ui-harness-nvda'),
    [string]$ReportPath
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'UiHarness.psm1') -Force

$plan = (Import-PowerShellDataFile -Path $Steps).Steps
New-Item -ItemType Directory -Force -Path $WorkDirectory | Out-Null
$transcript = New-Object System.Collections.ArrayList
Reset-HarnessResults
$nvda = $null
$app = $null
try {
    $nvda = Start-HarnessNvda -WorkDirectory $WorkDirectory
    $app = Start-HarnessApp -Path $Exe -Arguments $Arguments
    Set-HarnessForeground $app
    # What NVDA said while windows were changing belongs to whatever else is on the
    # desktop; it is read and dropped, not recorded.
    Get-HarnessSpeech $nvda -SettleMs 1200 | Out-Null

    $index = 0
    foreach ($step in $plan) {
        $index++
        $label = if ($step.Name) { $step.Name } else { "step $index" }
        if ($step.Focus) {
            # ControlType narrows it: a labelled field has a text element of the same name.
            $element = if ($step.ControlType) { Find-HarnessElement -App $app -Name $step.Focus -ControlType $step.ControlType -TimeoutMs 5000 } else { Find-HarnessElement -App $app -Name $step.Focus -TimeoutMs 5000 }
            Set-HarnessFocus $app $element
        }
        if ($step.Press) {
            $times = if ($step.Times) { [int]$step.Times } else { 1 }
            Send-HarnessKeys $app @($step.Press) -Times $times
        }
        if ($step.Type) { Send-HarnessText $app $step.Type }
        $speech = @()
        $speech += Get-HarnessSpeech $nvda
        # NVDA can take a moment to speak, more so on a busy machine: while something
        # expected has not been said yet, keep listening for up to twelve seconds.
        $wanted = @($step.Expect | Where-Object { $_ })
        $deadline = (Get-Date).AddSeconds(12)
        while ($wanted.Count -and (Get-Date) -lt $deadline) {
            $heard = $speech -join ' | '
            if (-not @($wanted | Where-Object { $heard.IndexOf($_, [StringComparison]::OrdinalIgnoreCase) -lt 0 }).Count) { break }
            $speech += Get-HarnessSpeech $nvda -SettleMs 400
        }
        $action = @(
            if ($step.Focus) { "focus '$($step.Focus)'" }
            if ($step.Press) { "press $(@($step.Press) -join ' ')" + $(if ($step.Times) { " x$($step.Times)" }) }
            if ($step.Type) { "type '$($step.Type)'" }
        ) -join ', '
        $transcript.Add("[$label] $action") | Out-Null
        if ($speech.Count) { $speech | ForEach-Object { $transcript.Add("    $_") | Out-Null } } else { $transcript.Add('    (nothing spoken)') | Out-Null }
        $all = $speech -join ' | '
        foreach ($wanted in @($step.Expect | Where-Object { $_ })) {
            if ($step.KnownGap) {
                # Recorded, not failed: a defect that is written down and waiting for a fix.
                $spoken = $all.IndexOf($wanted, [StringComparison]::OrdinalIgnoreCase) -ge 0
                if ($spoken) { Write-HarnessNote "$label`: NVDA now says '$wanted'; the known gap ($($step.KnownGap)) can be removed" }
                else { Write-HarnessNote "KNOWN GAP $label`: NVDA does not say '$wanted' ($($step.KnownGap)). It said: $all" }
            } else {
                Assert-HarnessSpoke -Speech $speech -Contains $wanted -Name "$label`: NVDA says '$wanted'"
            }
        }
        foreach ($unwanted in @($step.Absent | Where-Object { $_ })) {
            Assert-Harness ($all.IndexOf($unwanted, [StringComparison]::OrdinalIgnoreCase) -lt 0) "$label`: NVDA does not say '$unwanted'" "NVDA said: $all" | Out-Null
        }
    }
} catch {
    Assert-Harness $false 'the scenario ran to the end' $_.Exception.Message | Out-Null
} finally {
    if ($app) { Stop-HarnessApp $app -KeepLock }
    if ($nvda) { Stop-HarnessNvda $nvda }
    $transcript | Set-Content -Path (Join-Path $WorkDirectory 'speech.txt') -Encoding UTF8
}
exit (Complete-Harness -Path $ReportPath)
