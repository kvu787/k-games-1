# RunInBackground

Builds a GUI program in `Program`, opens it on a display without taking focus, saves a screenshot of
its window, and closes it. Or runs it with scripts of input.

```powershell
Program\RunInBackground\RunInBackground.ps1 ui-showcase --display <id>
Program\RunInBackground\RunInBackground.ps1 ui-showcase --display <id> --script Test\ui-showcase\Scripts\Sliders.json
Program\RunInBackground\RunInBackground.ps1 ui-showcase --display <id> --all-scripts
```

`--help` lists its other arguments. It needs the .NET 10 SDK.

It runs [lightly](../RunLightly/README.md) itself, so run it directly, not through RunLightly. A run
fails if the program's window ever takes focus, and what the program writes to standard error goes to
`target\RunInBackground\<program>Errors.log`.

## Scripts

A script gives the program its input instead of the user, on a fixed clock, as
[Library/gui-1](../../Library/gui-1/README.md#testing) and
[Library/gui-2](../../Library/gui-2/README.md#testing) describe. The frames and state that it
captures, the program's logs, and the files that the program writes go to
`target\RunInBackground\<program>\<script>`.
