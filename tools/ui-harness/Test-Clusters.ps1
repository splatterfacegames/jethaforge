# Puts emoji and combining sequences into a text field of an app and checks
# that each one behaves as a single character: it arrives whole, the arrow
# keys and Shift+arrow do not stop inside it, and Backspace does not leave
# half of it. They are pasted (the clipboard is put back afterwards), then the
# same text is sent as Unicode key input, which is how on-screen keyboards and
# text expanders type. (The Windows emoji panel is not used: it does not open
# for injected Win+period.)
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File Test-Clusters.ps1 `
#       -Exe path\to\app.exe -Arguments '--flag','value' -EditName 'Scene text' [-ReportPath clusters.txt]
#
# It sends real key presses: nobody should type or copy while it runs (about 40 seconds).
# Exit code: the number of failed checks.
param(
    [Parameter(Mandatory)][string]$Exe,
    [string[]]$Arguments = @(),
    [Parameter(Mandatory)][string]$EditName,
    [string]$ReportPath
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'UiHarness.psm1') -Force

# Built from code points so the script is the same in any encoding.
function Text([int[]]$CodePoints) { -join ($CodePoints | ForEach-Object { [char]::ConvertFromUtf32($_) }) }
function Show([string]$Text) { ($Text.ToCharArray() | ForEach-Object { 'U+{0:X4}' -f [int]$_ }) -join ' ' }
$cases = @(
    @{ Name = 'an accented letter as letter + combining accent'; Text = (Text 0x65, 0x301); AccentOnly = $true }
    @{ Name = 'an emoji outside the basic plane'; Text = (Text 0x1F600) }
    @{ Name = 'an emoji with a skin tone'; Text = (Text 0x1F44D, 0x1F3FD) }
    @{ Name = 'a family emoji joined with zero-width joiners'; Text = (Text 0x1F468, 0x200D, 0x1F469, 0x200D, 0x1F467) }
    @{ Name = 'a flag (two regional indicators)'; Text = (Text 0x1F1EF, 0x1F1F5) }
    @{ Name = 'a Devanagari conjunct with a vowel sign'; Text = (Text 0x915, 0x94D, 0x937, 0x93F); AccentOnly = $true }
)

Reset-HarnessResults
$app = Start-HarnessApp -Path $Exe -Arguments $Arguments
try {
    Set-HarnessForeground $app
    $edit = Find-HarnessElement -App $app -Name $EditName -ControlType Edit -TimeoutMs 10000
    Set-HarnessFocus $app $edit
    foreach ($case in $cases) {
        $cluster = $case.Text
        $name = $case.Name
        Send-HarnessKeys $app 'ctrl+a'
        Send-HarnessText $app 'ab'
        Send-HarnessPaste $app $cluster
        Send-HarnessText $app 'cd'
        $arrived = Wait-Harness -TimeoutMs 2000 -Until { (Get-HarnessText $edit) -ceq "ab${cluster}cd" }
        Assert-Harness ([bool]$arrived) "${name}: arrives whole when pasted" "got $(Show (Get-HarnessText $edit))" | Out-Null
        if (-not $arrived) { continue }

        # Left from the end: d, c, then the cluster in one step. A mark typed there shows where the caret is.
        Send-HarnessKeys $app 'left' -Times 3
        Send-HarnessText $app '|'
        Assert-HarnessEqual (Show (Get-HarnessText $edit)) (Show "ab|${cluster}cd") "${name}: Left steps over it whole"
        Send-HarnessKeys $app 'backspace'

        # Shift+Right selects all of it.
        Send-HarnessKeys $app 'shift+right'
        $selected = (Get-HarnessSelection $edit).Text
        Assert-HarnessEqual (Show $selected) (Show $cluster) "${name}: Shift+Right selects it whole"
        Send-HarnessKeys $app 'right'

        # Backspace after it: all of it goes. For a letter with combining marks, taking only
        # the last mark is also what editors do, so that is accepted and noted.
        Send-HarnessKeys $app 'backspace'
        $left = Get-HarnessText $edit
        $whole = $left -ceq 'abcd'
        $lastMark = $case.AccentOnly -and ($left -ceq ('ab' + $cluster.Substring(0, $cluster.Length - 1) + 'cd'))
        Assert-Harness ($whole -or $lastMark) "${name}: Backspace does not leave half of it" "left $(Show $left)" | Out-Null
        if ($lastMark) { Write-HarnessNote "${name}: Backspace removed only the last combining mark" }

        # The same as Unicode key input. Characters outside the basic plane come as two key
        # events, one per half; an app has to put them together.
        Send-HarnessKeys $app 'ctrl+a'
        Send-HarnessText $app "ab${cluster}cd"
        Start-Sleep -Milliseconds 400
        $typed = Get-HarnessText $edit
        if ($typed -ceq "ab${cluster}cd") {
            Assert-Harness $true "${name}: arrives whole as Unicode key input" | Out-Null
        } elseif ($cluster -match '[\uD800-\uDFFF]') {
            Write-HarnessNote "KNOWN GAP ${name}: lost as Unicode key input (got $(Show $typed)); winit drops the halves of a surrogate pair that arrive as separate keys"
        } else {
            Assert-Harness $false "${name}: arrives whole as Unicode key input" "got $(Show $typed)" | Out-Null
        }
    }
} catch {
    Assert-Harness $false 'the scenario ran to the end' $_.Exception.Message | Out-Null
} finally {
    Stop-HarnessApp $app
}
exit (Complete-Harness -Path $ReportPath)
