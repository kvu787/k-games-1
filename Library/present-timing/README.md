# PresentTiming

When each of a process's presents reached the screen, from Windows' ETW events, by the rules that
[PresentMon](https://github.com/GameTechDev/PresentMon) 2.6.1 follows, so that its times are the
same as PresentMon's.

## Screen times and G-SYNC

With G-SYNC and frames at the display's highest rate, NVIDIA's driver reports each flip as shown
before the display takes it, at its next refresh. Then the screen times, PresentMon's too, are up to
a refresh early. A frame rate limit under that rate prevents this.

## Privileges

The ETW session needs an elevated administrator, or membership in the **Performance Log Users**
group. To join the group, once, from an elevated PowerShell, then sign out and back in:

```powershell
Add-LocalGroupMember -Group 'Performance Log Users' -Member $env:USERNAME
```

## Checking against PresentMon

`Test/present-timing/tests/gold.rs` compares `read_file` with the gold traces in PresentMon's
repository, in `Tests/Gold`. They aren't in this repository, so it runs only when it's asked for:

```powershell
$env:PRESENTMON_GOLD = 'C:\PresentMon\Tests\Gold'
Program\RunLightly\RunLightly.ps1 cargo test -p present-timing-tests --test gold '--' --ignored --nocapture
```
