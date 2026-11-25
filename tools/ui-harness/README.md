# ui-harness

Automated checks that used to need a person at the keyboard: typing through
the real Japanese IME the user has (and the Microsoft Korean IME), and hearing what a screen reader says. It
drives any Windows app that has a UI Automation tree. Nothing in it is
specific to jethaForge or Slint, so an app points it at its own window.

- `UiHarness.psm1`: the PowerShell module. Start an app, send real key
  presses, read text fields and carets through UI Automation, switch on the
  Japanese IME, run NVDA and read what it spoke.
- `Test-Ime.ps1`: a ready-made Japanese IME check for one text field, including
  where the candidate list opens (Google Japanese Input only: Microsoft's IME
  draws its list where it cannot be found). `-JapaneseIme Microsoft` runs it
  with Microsoft's IME, made the only Japanese input method while it runs and
  the user's list put back and checked afterwards.
- Under a screen reader the harness sends chords the way a hand does: the
  modifiers stay down 200 ms after the key. NVDA swallows keys it has commands
  for and sends them on itself; a chord sent in one instant reached the app
  without its modifier, or left NVDA believing Ctrl was held. See
  `Clear-HarnessModifiers` in the module and "NVDA failures" in
  `docs/goal-status.md`.
- `Test-ImeKorean.ps1`: the same for the Microsoft Korean IME. It adds Korean
  to the user's input languages while it runs and takes it out again.
- `Test-Clusters.ps1`: emoji and combining sequences in one text field.
- `Test-Nvda.ps1`: runs a list of steps under NVDA and checks the speech.
- `checks/`: jethaForge's own use of both, against the text-tools spike.

Windows PowerShell 5.1 is enough. There is nothing to build.

## What a machine needs

- **Japanese input.** Japanese (0411) in the user's input languages, added
  under Settings > Time & language > Language & region.
  `Test-HarnessJapaneseIme` says whether it is there; the harness does not
  install it. On the machine this was written on its input method is Google
  Japanese Input. `Test-Ime.ps1 -JapaneseIme Microsoft` makes Microsoft's
  Japanese IME the only one for the length of the check and puts the user's
  list back afterwards (no administrator). Chinese input is not checked.
- **NVDA.** Nothing to install. On first use the harness downloads NV
  Access's installer (version pinned in the module), checks its Authenticode
  signature is NV Access's, and unpacks a portable copy under
  `%LOCALAPPDATA%\ui-harness\nvda`. No administrator rights are needed.
  NVDA runs with no speech synthesiser, so nothing is heard.
- **An interactive desktop.** Real key presses go to the foreground window,
  so the session must be unlocked. A CI runner needs an interactive session
  for the same reason.
- **Windows PowerShell 5.1 with its own module path.** If the shell that
  starts it has PowerShell 7's `PSModulePath` (Git Bash started from
  `pwsh` does), 5.1 cannot autoload its built-in modules and `Test-Nvda.ps1`
  stops at `Import-PowerShellDataFile`. Start it with the variable unset:
  `env -u PSModulePath powershell -NoProfile ...`.

## Two safeguards, built in

**One run at a time.** Two runs on one desktop would type into each other.
Every run holds a machine-wide lock: the directory `D:\build\ui-harness.lock`
(`%TEMP%\ui-harness.lock` where there is no `D:\build`; the environment
variable `UI_HARNESS_LOCK` overrides it), created with `mkdir`, which is
atomic. `Start-HarnessApp`, `Connect-HarnessApp` and `Start-HarnessNvda` take
it and wait, up to 30 minutes, while another run holds it. `Stop-HarnessApp`,
`Complete-Harness` and the end of the PowerShell process release it, also
after a failure. `holder.txt` inside names the holder: lane, process id and
start time. Set `UI_HARNESS_LANE` to name your lane. A lock is taken over
only when it is more than ten minutes old and its holder process is not
running.

Do not create the lock yourself before calling the harness: it would then
wait for its own caller. Only code that sends input some other way needs
`Enter-HarnessLock` and `Exit-HarnessLock` directly.

**Keys only go to the app under test.** Before every key goes down, the
native key function checks that the foreground window belongs to the app's
process, and throws if it does not: the run stops and nothing is typed into
another window. A key that is already down is always released, so a modifier
is never left stuck. The harness brings the app to the front by attaching to
the foreground thread's input queue, not by sending keys. If a person clicks
another window during a run, the run fails at its next key; it does not take
the focus back.

## The IME check

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\ui-harness\Test-Ime.ps1 `
    -Exe path\to\app.exe -Arguments '--some','flag' `
    -EditName 'Scene text' -ComposingLike 'IME composing*' -ReportPath ime.txt
```

`-EditName` is the text field's accessible name. The script focuses it, moves
to the end, switches the window to the Japanese layout, opens the IME in
hiragana mode, and then with real key presses:

1. types `nihongo` and checks the field shows the hiragana composition and
   nothing else changed;
2. presses Space and checks the composition became 日本語;
3. presses Enter and checks 日本語 was inserted once, at the caret, with the
   caret after it;
4. presses Ctrl+Z and checks the text is back to what it was;
5. types `ka`, presses Esc and checks nothing was inserted;
6. closes the IME and checks the same keys type Latin letters.

`-ComposingLike` is optional. If the app shows an element only while a
composition is in progress, with the composing text in its accessible name
(the spike's status bar item "IME composing: にほんご"), give its name as a
wildcard and the script also checks the app's own view of the composition.
An app's status bar or a hidden label bound to `ProseEditor.composing` and
`preedit-text` is enough.

The exit code is the number of failed checks.

## The screen reader check

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\ui-harness\Test-Nvda.ps1 `
    -Exe path\to\app.exe -Steps my-steps.psd1 -WorkDirectory out\nvda -ReportPath nvda.txt
```

The steps file is a PowerShell data file. Each step does something with real
keys and then says what NVDA must speak:

```powershell
@{
    Steps = @(
        @{ Name = 'the editor is announced'; Press = 'ctrl+e'; Expect = 'Scene text', 'edit' }
        @{ Name = 'a typed character is echoed'; Type = 'q'; Expect = 'q' }
        @{ Name = 'the row arrived at is read'; Press = 'ctrl+g', 'down'; Expect = 'Segment 2' }
        @{ Name = 'Tab does not select the text'; Press = 'tab'; Absent = 'selected' }
        @{ Name = 'a menu button'; Focus = 'File'; Expect = 'File', 'button' }
    )
}
```

| Field | Meaning |
| --- | --- |
| `Name` | The line in the report. |
| `Focus` | Give the element with this accessible name the focus. |
| `Press` | Chords to press: `'ctrl+k'`, `'down'`, `'shift+tab'`, `'f8'`. A string or a list. |
| `Times` | Press them this many times. |
| `Type` | Text to type as Unicode characters. |
| `Expect` | Text NVDA must speak after the action. A string or a list (all of them). Case is ignored. |
| `Absent` | Text NVDA must not speak. |
| `KnownGap` | Why `Expect` is not met yet. The step is reported as a known gap, not a failure, and the report says when it starts passing. |

Everything NVDA said goes to `<WorkDirectory>\speech.txt`, step by step. Read
it when writing steps: run once with no `Expect`, see what is said, then pin
what should stay. `checks\spike-nvda.psd1` is a full example.

NVDA's speech is read from its log (`Speaking [...]` lines at debug level).
The runner waits up to twelve seconds for speech a step expects, and runs
NVDA at high priority and the app above normal: on a machine busy with builds
a starved screen reader speaks seconds late or skips a typed character.
What it says while the app's window is still coming to the front is dropped,
because that belongs to other windows on the desktop.

## Writing your own check

```powershell
Import-Module tools\ui-harness\UiHarness.psm1
$app = Start-HarnessApp -Path app.exe -Arguments '--project', 'demo'
try {
    $edit = Find-HarnessElement -App $app -Name 'Target text' -ControlType Edit
    Set-HarnessFocus $app $edit
    Send-HarnessKeys $app 'ctrl+end'
    Enable-HarnessJapaneseIme $app | Out-Null
    Send-HarnessRomaji $app 'neko'
    Send-HarnessKeys $app 'space', 'enter'
    Assert-Harness ((Get-HarnessText $edit).EndsWith([string][char]0x732B)) 'neko converts to the cat kanji' | Out-Null
} finally {
    Disable-HarnessJapaneseIme $app
    Stop-HarnessApp $app
}
exit (Complete-Harness -Path report.txt)
```

| Function | What it does |
| --- | --- |
| `Start-HarnessApp`, `Connect-HarnessApp`, `Stop-HarnessApp` | Launch (or attach by process id) and close the app. The window used is the one with an accessibility tree. |
| `Set-HarnessForeground`, `Test-HarnessForeground` | Bring the app to the front (no input is sent to do it). |
| `Enter-HarnessLock`, `Exit-HarnessLock`, `Get-HarnessLockPath` | The one-run-at-a-time lock. Taken and released for you. |
| `Send-HarnessKeys` | Real key presses for chords. Names: letters, digits, `enter`, `esc`, `space`, `tab`, `backspace`, `delete`, `home`, `end`, `pageup`, `pagedown`, arrows, `f1`..`f12`, `convert`, `nonconvert`, with `ctrl`, `alt`, `shift`, `win`. |
| `Send-HarnessRomaji` | Letters as key presses, for the IME to compose. |
| `Send-HarnessText` | Any text as Unicode characters, bypassing layout and IME. |
| `Send-HarnessClick` | A real mouse click on an element (`-Right` for the context menu). The pointer moves there first and the button follows 80 ms later, as a hand does. Refused unless the point is on the app under test. |
| `Send-HarnessDrag` | A real drag: button down at one screen point, the pointer moved across in steps, button up at another. Same guard. |
| `Send-HarnessMouse` | Moves the real pointer to a screen point (hover), or clicks there with `-Click`. Same guard. |
| `Get-HarnessTextRectangle` | Where a piece of a text field's text is on screen, to hover or click it. |
| `Find-HarnessElement(s)`, `Get-HarnessElements` | Elements by name, name wildcard and control type. |
| `Get-HarnessText`, `Get-HarnessSelection` | A text field's text; its caret and selection in UTF-16 units. |
| `Set-HarnessFocus`, `Get-HarnessFocused` | Keyboard focus through UI Automation. |
| `Enable-HarnessJapaneseIme`, `Disable-HarnessJapaneseIme`, `Get-HarnessImeState`, `Test-HarnessJapaneseIme` | Layout 0411, IME open in hiragana mode, and back. |
| `Enable-HarnessIme`, `Disable-HarnessIme` | The same for any keyboard layout and conversion mode. |
| `Save-HarnessInputLanguages`, `Add-HarnessInputLanguage`, `Set-HarnessInputMethod`, `Restore-HarnessInputLanguages` | Changes the user's input languages for the length of a check: save first (it takes the lock), change inside `try`, restore in `finally` before `Stop-HarnessApp`. |
| `Get-HarnessCandidateWindow`, `Get-HarnessCandidateIme` | The IME's candidate list on screen, for IMEs that show it in a window of their own. |
| `Get-HarnessLastCharacterRectangle` | Where the last character of a field's text is, which is where the caret is after Ctrl+End. |
| `Set-HarnessValue` | Sets a field's whole text through UI Automation. For emoji, which cannot be typed as key input into a winit app. The harness never uses the clipboard. |
| `Start-HarnessNvda`, `Get-HarnessSpeech`, `Stop-HarnessNvda`, `Install-HarnessNvda` | NVDA and what it spoke since the last call. |
| `Assert-Harness`, `Assert-HarnessEqual`, `Assert-HarnessSpoke`, `Write-HarnessNote`, `Complete-Harness` | Checks, notes, and the report with its exit code. |
| `Wait-Harness` | Poll until a condition holds. |

Things to know:
- Offsets from UI Automation are UTF-16 units. `ProseEditor`'s own offsets
  are UTF-8 bytes.
- While the IME is composing, UI Automation gives a Slint text field's text
  with the composition in it, as it is shown. The app's own `text` does not
  contain it until the commit.
- Keep non-ASCII text out of `.ps1` files, or save them as UTF-8 with a byte
  order mark: PowerShell 5.1 reads a file without one in the system code
  page. `Test-Ime.ps1` builds its Japanese strings from code points.
- If the calling shell sets `PSModulePath` for PowerShell 7 (Git Bash started
  from one does), clear it for the call: `PSModulePath= powershell ...`.
- `-Arguments '--a','b'` is a PowerShell array. `powershell -File script.ps1
  -Arguments '--a','b'` only parses it as one when the caller is PowerShell.
  From Git Bash or cmd the app receives the single argument `--a,b`. From
  those shells use `-Command`:
  `powershell -NoProfile -ExecutionPolicy Bypass -Command "& 'tools\ui-harness\Test-Ime.ps1' -Exe app.exe -Arguments @('--a','b') -EditName 'Scene text'; exit $LASTEXITCODE"`.

## jethaForge's own checks

```sh
cargo build --release --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-text-tools-spike
powershell -NoProfile -ExecutionPolicy Bypass -File tools/ui-harness/checks/run-spike-checks.ps1 -Exe <target>/release/slint-text-tools-spike.exe
```

This runs the IME check on the scene and target editors and the NVDA steps in
`checks/spike-nvda.psd1`, and writes `ime-scene.txt`, `ime-target.txt`,
`nvda.txt` and `nvda-speech.txt` to `docs/evidence/slint-text-tools`.

### A modifier held across a change of foreground

`checks/focus-modifiers.ps1 -Exe <spike>` presses Ctrl in the app, lets a
window of the harness's own take the foreground for `-AwayMs` (300 by
default), brings the app back and presses A. The app must select all, not
type "a". It passes on the shell as it is: when a window gets the focus,
winit's Windows backend sends synthetic key presses for the keys that are
held, so Slint knows about Ctrl again (2026-11-25: 10 of 10 at 300 ms, 31
of 31 at 40 ms with no pause after coming back). An app that dispatches
key events itself (`Window::dispatch_event`) has no such re-sync: Slint
forgets its modifiers when the window is deactivated. So dispatch the whole
chord in one call, which the window test
`action_shortcuts_run_from_a_whole_chord_whatever_the_window_activation`
shows is safe whether or not the window is active.
