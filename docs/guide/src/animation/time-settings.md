<!-- help-ids: operandi.time.settings ; template: panel ; since: 0.1.0 -->
# Time settings

The gear at the right end of the timeline opens **Time Settings**: the scene's frame rate, how times are shown, its frame ranges and how playback and keying behave. Every change applies as you make it. There is no OK button, and closing the popover keeps what you changed.

## Open and close it

1. Open the timeline with the clock button.
2. Click the gear (**⚙**) at the timeline's right end.

Click the gear again, click anywhere outside the popover or press Esc to close it. A dropdown inside it opens over it, and picking from that dropdown leaves the popover open.

## Its rows

| Row | What it does |
|---|---|
| **Frame Rate** | Picks a standard rate: **Film 24**, **PAL 25**, **NTSC 29.97**, 30, 48, 50 or 60 frames a second. |
| **Rate** | Any other frame rate. |
| **Time Display** | How times are written: **Frames**, **Seconds**, **SMPTE** or **Film Code**. |
| **Scene Start**, **Scene End** | The first and last frame of the whole scene. |
| **Current Start**, **Current End** | The part of the scene the timeline shows and plays. |
| **Auto Key** | Whether changing a value sets a key: **Off**, **Animated** (only channels that already have keys) or **All**. |
| **End Behavior** | What playback does at the end of the range: **Hold**, **Repeat** or **Wrap**. |
| **Time Snap** | Keeps the current time, and keys you drag, on whole frames. |
| **Play Real Time** | Plays at the scene's frame rate, skipping frames if needed. Off, playback shows every frame, however long each one takes. |
| **Auto Update Existing Keys** | A change made exactly on a key updates that key. Only available while **Auto Key** is **Off**. |

## Change a frame number

- **Type** a number in the box and press Enter or Tab.
- **Drag the small arrows** at the right of the box: right raises it, left lowers it. The scene follows as you drag, and the whole drag is one undo step.
- **Click the arrows**: the right half adds one frame, the left half takes one away. Hold Shift to step by ten.

## Related

- [Animate menu](../menus/animate.md): **Settings…** opens the same settings in a window.
- [Playblast](playblast.md)
