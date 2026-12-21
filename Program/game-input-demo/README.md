# GameInputDemo

Shows what gamepads, keyboards and mice send through Microsoft's
[GameInput](https://learn.microsoft.com/en-us/gaming/gdk/docs/features/common/input/overviews/input-overview)
API, on [Library/gui-1](../../Library/gui-1/README.md).

## Run

```powershell
cargo run --release -- --display <id>
```

Or double-click `HumanRun.cmd`, which opens it on the primary display.
[IdentifyDisplays](../identify-displays/README.md) prints the displays' identifiers.

| Key  | Action                                                                                              |
| ---- | --------------------------------------------------------------------------------------------------- |
| `F2` | Clears the event log                                                                                |
| `F3` | Rumble test on or off: the left stick drives the left grip's motor, and the right stick the right's |

`Settings.json` has the settings that every program has, and `RumbleTestInnerDeadZone`, the rumble
test's dead zone for both sticks, from 0 to less than 1. Everything else shows the sticks' raw
values.

## Choosing a gamepad

The combo box on the Gamepad card picks the one gamepad that the demo listens to. It ignores the
others, along with any keyboard or mouse input from the same device, like a GameSir's in Xbox 360
mode. A gamepad that connects is picked, and once the picked one disconnects, another connected one
is.

## Devices

The pointer resting on a row of the Devices card shows all that GameInput and Windows say about the
device. Devices that share a container are parts of one physical device, like a mouse and the
keyboard it has for its macros.

Input sent with `SendInput`, and a precision touchpad's, reaches GameInput as from an "Unidentified"
keyboard or mouse with ID `0000:0000`. The virtual gamepad that Windows'
`InputInjector.InitializeGamepadInjection` makes doesn't reach GameInput.

## Testing

```powershell
cargo test -p game-input-demo-tests
Program\RunInBackground\RunInBackground.ps1 game-input-demo --display <id> --all-scripts
```

Besides [Library/gui-1](../../Library/gui-1/README.md#testing)'s steps, scripts have `Program`
steps, which connect devices and give their readings:

```json
{ "Frame": 1, "Program": { "Connect": { "Id": 1, "Name": "Pad", "Input": ["Gamepad"], "Motors": ["LowFrequency"] } } },
{ "Frame": 2, "Program": { "Gamepad": { "Id": 1, "LeftStick": [0.5, 0], "Buttons": ["A"] } } },
{ "Frame": 3, "Expect": { "Listen": "Pad" } }
```

| Step         | Members                                                                                                                                                                                       |
| ------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Connect`    | `Id`, a whole number from 1, `Name`, `Input` from `Gamepad`, `Keyboard` and `Mouse`, and `Motors` from `LowFrequency`, `HighFrequency`, `LeftTrigger` and `RightTrigger`                      |
| `Gamepad`    | `Id`, `LeftStick` and `RightStick` as `[x, y]`, `LeftTrigger`, `RightTrigger`, and `Buttons`, named as the Gamepad card names them                                                            |
| `Keyboard`   | `Id`, and the keys `Down`, like `F3`, `A` or `Left`                                                                                                                                           |
| `Mouse`      | `Id`, `Motion` and `Wheel` as `[x, y]`, and `Buttons`, named as the Mouse card names them. Or `Id` and `"AtRest": true`, for GameInput's reading of a mouse at rest as the window loses focus |
| `Disconnect` | The device's `Id`                                                                                                                                                                             |
| `Focus`      | `true` or `false`: gives the window focus, which it has from the start, or takes it away                                                                                                      |

A step gives the whole state of that kind of input: what it leaves out is at rest, except that a
mouse's `Motion` and `Wheel` add to its totals.
