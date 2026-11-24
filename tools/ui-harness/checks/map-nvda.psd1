# What NVDA has to say on the thread-map example, step by step. Run with
# tools/ui-harness/Test-Nvda.ps1 -Steps map-nvda.psd1 -Exe <target>\release\slint-thread-map.exe
@{
    Steps = @(
        @{ Name = 'Tab into the map: its name, and the first place of the first thread'; Press = 'tab'; Expect = 'Story lines', 'Chapter 1. Who sank the Corran is raised' }
        @{ Name = 'Right reads the next beat'; Press = 'right'; Expect = 'Chapter 4. Beat: the salvage crew will not talk' }
        @{ Name = 'a shared scene is read with the threads it carries'; Press = 'right'; Times = 2; Expect = 'Shared scene: The Salt Office' }
        @{ Name = 'Down on a shared scene says the thread it is now followed on'; Press = 'down'; Expect = 'Mara and Ilse. Open'; Absent = 'station', 'interchange' }
        @{ Name = 'Left reads the beat before on that thread'; Press = 'left'; Expect = 'Chapter 9. Beat: Ilse asks a favour' }
        @{ Name = 'End reads the planned end of the thread'; Press = 'end'; Expect = 'Chapter 23. Planned: Mara and Ilse is paid off' }
        @{ Name = 'Up twice comes round to the last thread'; Press = 'up'; Times = 2; Expect = 'Dropped after chapter 7' }
        @{ Name = 'Tab leaves the map for the next control'; Press = 'tab'; Expect = 'Clear selection', 'button' }
    )
}
