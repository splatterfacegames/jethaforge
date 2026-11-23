# Dumps what Windows UI Automation (the API Narrator, NVDA and JAWS read) sees
# of a running window: each element's control type, name, the patterns it
# supports, and for text fields the text, selection and caret.
#
#   powershell -NoProfile -File uia-dump.ps1 -ProcessId <pid> [-MaxDepth 14] [-MaxChildren 8]
#
# This shows what is exposed. It does not show how a screen reader speaks it.
param(
    [Parameter(Mandatory = $true)][int]$ProcessId,
    [int]$MaxDepth = 14,
    [int]$MaxChildren = 8
)
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$AE = [System.Windows.Automation.AutomationElement]
$condition = New-Object System.Windows.Automation.PropertyCondition($AE::ProcessIdProperty, $ProcessId)
$window = $null
for ($try = 0; $try -lt 40 -and -not $window; $try++) {
    $window = $AE::RootElement.FindFirst([System.Windows.Automation.TreeScope]::Children, $condition)
    if (-not $window) { Start-Sleep -Milliseconds 250 }
}
if (-not $window) { Write-Output "no top-level window for process $ProcessId"; exit 1 }
$walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
$script:count = 0
$script:types = @{}

function Describe($element, [int]$depth) {
    $current = $element.Current
    $type = $current.ControlType.ProgrammaticName -replace '^ControlType\.', ''
    $script:count++
    $script:types[$type] = 1 + [int]$script:types[$type]
    $name = $current.Name
    if ($name.Length -gt 70) { $name = $name.Substring(0, 70) + '...' }
    $name = $name -replace "`r?`n", '\n'
    $patterns = @($element.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName -replace 'PatternIdentifiers\.Pattern$', '' })
    $flags = @()
    if ($current.IsKeyboardFocusable) { $flags += 'focusable' }
    if ($current.HasKeyboardFocus) { $flags += 'FOCUSED' }
    if (-not $current.IsEnabled) { $flags += 'disabled' }
    $line = ('  ' * $depth) + "$type `"$name`""
    if ($patterns.Count) { $line += ' [' + ($patterns -join ', ') + ']' }
    if ($flags.Count) { $line += ' (' + ($flags -join ', ') + ')' }
    Write-Output $line
    $textPattern = $null
    if ($element.TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern, [ref]$textPattern)) {
        $indent = '  ' * ($depth + 1)
        try {
            $document = $textPattern.DocumentRange
            $all = $document.GetText(-1)
            # The provider ignores GetText's length limit, so cut here.
            $head = $all -replace "`r?`n", '\n'
            if ($head.Length -gt 60) { $head = $head.Substring(0, 60) + '...' }
            Write-Output "$indent> TextPattern: $($all.Length) UTF-16 units, starts `"$head`""
            $selection = $textPattern.GetSelection()
            foreach ($range in $selection) {
                $selected = $range.GetText(60) -replace "`r?`n", '\n'
                $before = $document.Clone()
                $before.MoveEndpointByRange([System.Windows.Automation.Text.TextPatternRangeEndpoint]::End, $range, [System.Windows.Automation.Text.TextPatternRangeEndpoint]::Start)
                $rects = $range.GetBoundingRectangles()
                Write-Output "$indent> selection/caret at UTF-16 offset $($before.GetText(-1).Length), selected `"$selected`", $($rects.Count) bounding rectangle(s)"
                # Can a screen reader read by line and by word from the caret?
                $line = $range.Clone(); $line.ExpandToEnclosingUnit([System.Windows.Automation.Text.TextUnit]::Line)
                $word = $range.Clone(); $word.ExpandToEnclosingUnit([System.Windows.Automation.Text.TextUnit]::Word)
                $lineText = $line.GetText(80) -replace "`r?`n", '\n'
                Write-Output "$indent> line at caret: `"$lineText`""
                Write-Output "$indent> word at caret: `"$($word.GetText(40))`""
            }
            Write-Output "$indent> supported selection: $($textPattern.SupportedTextSelection)"
        } catch {
            Write-Output "$indent> TextPattern error: $($_.Exception.Message)"
        }
    }
    $valuePattern = $null
    if ($element.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$valuePattern)) {
        $value = $valuePattern.Current.Value
        $shown = if ($value.Length -gt 50) { $value.Substring(0, 50) + '...' } else { $value }
        Write-Output (('  ' * ($depth + 1)) + "> Value: $($value.Length) UTF-16 units `"$($shown -replace "`r?`n", '\n')`" readonly=$($valuePattern.Current.IsReadOnly)")
    }
    if ($depth -ge $MaxDepth) { return }
    $child = $walker.GetFirstChild($element)
    $index = 0
    $skipped = 0
    while ($child) {
        if ($index -lt $MaxChildren) { Describe $child ($depth + 1) } else { $skipped++; $script:count++ }
        $index++
        $child = $walker.GetNextSibling($child)
    }
    if ($skipped) { Write-Output (('  ' * ($depth + 1)) + "... $skipped more sibling(s) not shown") }
}

Describe $window 0
Write-Output ''
Write-Output "elements visited: $script:count"
Write-Output ('control types shown: ' + (($script:types.GetEnumerator() | Sort-Object Name | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ', '))
$focused = $AE::FocusedElement
if ($focused -and $focused.Current.ProcessId -eq $ProcessId) {
    Write-Output "UIA focused element: $($focused.Current.ControlType.ProgrammaticName) `"$($focused.Current.Name)`""
} else {
    Write-Output 'UIA focused element: not in this process (the window is not in the foreground)'
}
