# What NVDA has to say on the thread-map example, step by step. Run with
# tools/ui-harness/Test-Nvda.ps1 -Steps map-nvda.psd1 -Exe <target>\release\slint-thread-map.exe
@{
    Steps = @(
        # The map. Seven Tabs: the six toolbar buttons, then the map.
        @{ Name = 'Tab into the map: its name, and the first place of the first thread'; Press = 'tab'; Times = 7; Expect = 'Story lines', 'Chapter 1. Who sank the Corran is raised' }
        @{ Name = 'Right reads the next beat'; Press = 'right'; Expect = 'Chapter 4. Beat: the salvage crew will not talk' }
        @{ Name = 'a shared scene is read with the threads it carries'; Press = 'right'; Times = 2; Expect = 'Shared scene: The Salt Office' }
        @{ Name = 'Down on a shared scene says the thread it is now followed on'; Press = 'down'; Expect = 'Mara and Ilse. Open'; Absent = 'station', 'interchange' }
        @{ Name = 'Left reads the beat before on that thread'; Press = 'left'; Expect = 'Chapter 9. Beat: Ilse asks a favour' }
        @{ Name = 'End reads the planned end of the thread'; Press = 'end'; Expect = 'Chapter 23. Planned: Mara and Ilse is paid off' }
        @{ Name = 'Up twice comes round to the last thread'; Press = 'up'; Times = 2; Expect = 'Dropped after chapter 7' }

        # Placing an idea with the keyboard: what is carried, the chapter and the thread are said.
        @{ Name = 'an idea is picked up: what it is and where it would go'; Focus = 'Place: The bell rings on its own'; ControlType = 'Button'; Press = 'space'; Expect = 'The bell rings on its own, 9, Ilse''s debt' }
        @{ Name = 'Right moves it a chapter on'; Press = 'right'; Expect = 'The bell rings on its own, 10, Ilse''s debt' }
        @{ Name = 'Down, under the last thread, makes it a thread of its own'; Press = 'down'; Expect = 'The bell rings on its own, 10, a thread of its own' }
        @{ Name = 'Esc gives up and the map is as it was'; Press = 'esc' }

        # The grid of the same records.
        @{ Name = 'the Grid button'; Focus = 'Grid'; ControlType = 'Button'; Press = 'space' }
        @{ Name = 'Tab into the grid: its name and the cell it is on'; Press = 'tab'; Expect = 'Story lines as a grid' }
        @{ Name = 'Home reads the first chapter of that thread'; Press = 'home'; Expect = '1, Ilse''s debt' }
        @{ Name = 'Down three reads the cell with something in it'; Press = 'down'; Times = 3; Expect = '4, Ilse''s debt. Chapter 4. Ilse''s debt is raised' }
        @{ Name = 'Left reads the next thread''s cell, empty'; Press = 'left'; Expect = '4, The ledger key' }
        @{ Name = 'Tab leaves the grid'; Press = 'tab'; Expect = 'Map', 'button' }
    )
}
