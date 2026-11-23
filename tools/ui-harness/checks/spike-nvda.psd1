# What NVDA must say while the text-tools spike is driven from the keyboard.
# Run with Test-Nvda.ps1 (see run-spike-checks.ps1). The spike is started with
# --words 300 --rows 2000, whose generated text these lines quote.
@{
    Steps = @(
        # The prose editor.
        @{ Name = 'the scene editor is announced'; Press = 'ctrl+g', 'ctrl+e'; Expect = 'Scene text', 'edit' }
        @{ Name = 'the first line is read'; Press = 'ctrl+home'; Expect = 'The harbour master ignored the weather glass.' }
        @{ Name = 'moving by character reads the character'; Press = 'right'; Expect = 'h' }
        @{ Name = 'moving by word reads the word arrived at'; Press = 'ctrl+right'; Expect = 'harbour' }
        @{ Name = 'moving by line reads the line'; Press = 'down'; Expect = 'keeper' }
        @{ Name = 'a typed character is echoed'; Press = 'ctrl+home'; Type = 'q'; Expect = 'q' }
        @{ Name = 'a selection is read'; Press = 'shift+left'; Expect = 'q', 'selected' }
        @{ Name = 'delete the typed character'; Press = 'backspace' }

        # Decorations: the mark the caret enters is announced.
        @{ Name = 'caret to the start again'; Press = 'ctrl+home' }
        @{ Name = 'entering a glossary term announces it'; Press = 'right'; Times = 5; Expect = 'Glossary: harbour master' }

        # Find and the context menu.
        @{ Name = 'the find field is announced'; Press = 'ctrl+home', 'ctrl+f'; Expect = 'Find', 'edit' }
        @{ Name = 'typing a query is echoed and the match count is read'; Type = 'keeper'; Expect = 'r', ' of 7' }
        @{ Name = 'stepping reads the new position'; Press = 'enter'; Expect = ' of 7' }
        @{ Name = 'Esc returns to the text'; Press = 'esc'; Expect = 'Scene text', 'edit' }
        @{ Name = 'the context menu reads its first item'; Press = 'shift+f10'; Expect = 'Undo' }
        @{ Name = 'and the item moved to'; Press = 'down'; Expect = 'Redo' }
        @{ Name = 'Esc closes the context menu'; Press = 'esc'; Expect = 'Scene text' }

        # The segment grid.
        @{ Name = 'the grid is announced'; Press = 'ctrl+g'; Expect = 'Segment grid' }
        @{ Name = 'the row arrived at is read'; Press = 'down'; Expect = 'Segment 2', 'translated' }
        @{ Name = 'the next row is read with its status'; Press = 'down'; Expect = 'Segment 3', 'untranslated', 'The keeper followed' }
        @{ Name = 'Enter moves to the target editor'; Press = 'enter'; Expect = 'Target text', 'edit' }
        @{ Name = 'Esc returns to the grid'; Press = 'esc'; Expect = 'Segment grid' }
        @{ Name = 'confirming reads the next row'; Press = 'ctrl+enter'; Expect = 'Segment 4' }

        # The command palette.
        @{ Name = 'the palette is announced as a dialog'; Press = 'ctrl+k'; Expect = 'Command palette', 'dialog', 'Search commands', 'edit' }
        @{ Name = 'typing in the palette is echoed'; Type = 'theme'; Expect = 'm' }
        @{ Name = 'the highlighted command is read'; Press = 'down'; Expect = 'Toggle theme' }
        @{ Name = 'Esc closes the palette'; Press = 'esc'; Absent = 'Command palette' }

        # The shell's controls, by Tab.
        @{ Name = 'a menu button is announced'; Focus = 'File'; Expect = 'File', 'button' }
        @{ Name = 'Tab moves along the menu bar'; Press = 'tab'; Expect = 'View', 'button' }
        @{ Name = 'Tab reaches the command search'; Press = 'tab'; Times = 3; Expect = 'Search commands', 'button' }
        @{ Name = 'Tab enters the editor without selecting its text'; Press = 'tab'; Expect = 'Scene text', 'edit'; Absent = 'selected' }
        @{ Name = 'Shift+Tab goes back'; Press = 'shift+tab'; Expect = 'Search commands', 'button' }

        # Menus.
        @{ Name = 'a menu opens on its first item, which is read'; Focus = 'Go'; Press = 'enter'; Expect = 'Focus the scene editor' }
        @{ Name = 'the highlighted menu item is read'; Press = 'down'; Expect = 'Focus the segment grid' }
        @{ Name = 'Esc closes the menu'; Press = 'esc'; Expect = 'Go', 'button' }

        # Marks and toasts.
        @{ Name = 'jumping to a mark reads the marked text'; Press = 'ctrl+e', 'ctrl+home', 'f8'; Expect = 'harbour master', 'selected' }
        @{ Name = 'a toast is read'; Press = 'f12'; Expect = 'Glossary under the caret: harbour master' }
    )
}
