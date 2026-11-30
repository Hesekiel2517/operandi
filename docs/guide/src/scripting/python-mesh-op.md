<!-- help-ids: python.meshop.item ; template: tool ; since: 0.1.0 -->
# Python Mesh Op

A Python Mesh Op is a mesh operation whose result a short Python script
works out. It sits in the **Mesh Stack** like any other operation: it gets
the mesh below it, and what it returns is passed up the stack.

Use it for shapes and patterns no tool makes yet: a pyramid with any
number of sides, scales laid over a surface, an animated wave. Its
settings are your own **channels**, shown as ordinary rows in
**Properties**.

## How to use

1. Select a mesh item.
2. In the **Mesh Stack**, click **Add Operator** and choose
   **Mesh Operations > Python > Python Mesh Op**.
3. In **Properties**, pick an example from **Load Preset** (try
   **Pyramid**), or type a script into the editor.
4. Click **Apply Script**. The script runs, and the channels its header
   declares appear under **Channels**.
5. Change a channel's value: the result updates as you drag.

**Apply Script** is one undo step. **Revert Script** throws away edits
you haven't applied.

## Writing a script

A script defines one function, `run(mesh, channels)`:

```python
# python
# channels:
#   height: distance = 0.2  "Height"
def run(mesh, channels):
    out = Mesh(points=list(mesh.points))
    for i, poly in enumerate(mesh.polygons):
        cx, cy, cz = mesh.polygon_center(i)
        nx, ny, nz = mesh.polygon_normal(i)
        h = channels["height"]
        tip = out.add_point(cx + nx * h, cy + ny * h, cz + nz * h)
        for a, b in zip(poly, poly[1:] + poly[:1]):
            out.add_polygon([a, b, tip], mesh.materials[i])
    return out
```

- `mesh.points` is a list of `(x, y, z)` in metres, in the item's own
  space, Y up.
- `mesh.polygons` is a list of point-index lists. A polygon's front is
  the side its points run anticlockwise round.
- `mesh.materials` holds one material tag per polygon.
- `Mesh()` makes an empty mesh; `add_point(x, y, z)` and
  `add_polygon([i, j, k], material)` add to it and return the new index.
  `copy()`, `polygon_center(i)` and `polygon_normal(i)` help too.
- `channels["name"]` reads a channel. Vector channels come as
  `(x, y, z)`.
- `scene_time` is the scene time in seconds. A script that reads it runs
  again when the time changes, so it plays with the timeline.

Return a new `Mesh` to replace the mesh below. To move points only, edit
`mesh.points` and return `None`: when the polygons stay the same, the
mesh keeps its UVs, vertex maps and materials.

`print()` text shows under the editor. An error turns the operation's
row red: the mesh below passes through unchanged, and **Properties**
shows the error with the script line it happened on.

## Channels

Channels are the script's settings. Declare them in a comment block at
the top, and **Apply Script** adds any that are missing:

```python
# channels:
#   size: distance = 1.0  "Size"
#   count: integer = 3
#   tint: rgb = (1.0, 0.5, 0.0)
```

One `name: type = value` per line, with an optional label in quotes.
The types are `float`, `integer`, `boolean`, `string`, `distance`
(metres), `angle` (radians, shown in degrees), `percent` (a fraction,
shown as a percentage), `xyz` and `rgb`.

You can also add one with **New Channel**, **Type** and **Add Channel**,
and take one away with **Remove Channel**.

## Approving scripts

A script runs only once it is approved on this computer. **Apply Script**
approves what you wrote. A scene from someone else, or from another
computer, opens with its scripts waiting: its rows say *Not approved*,
and nothing runs until you read the script and click **Approve**. Any
change to the script needs approving again.

## What a script can't do

Scripts run in a sandbox: no files, no other programs, no network.
`open`, `eval`, `exec`, `getattr` and similar are gone, names with double
underscores are refused, and only these modules can be imported: `math`,
`cmath`, `random`, `itertools`, `functools`, `operator`, `collections`,
`re`, `json`, `string`, `statistics`, `heapq`, `bisect`, `copy`, `enum`,
`dataclasses`, `typing`, `numbers`, `array`, `struct`, `colorsys`,
`decimal`, `fractions`, and `numpy` when it is installed. A run that
takes longer than 10 seconds is stopped.

The sandbox keeps mistakes and unwanted extras out; it is not a wall
against someone set on harm. That is what approving is for.

A build made without Python keeps the operation and its script, and its
row says *Python isn't in this build*.

## Writing scripts with an assistant

The test bridge (**Window > MCP Bridge**) has tools for writing these
operations live: `pymeshop_list`, `pymeshop_get`, `pymeshop_validate`,
`pymeshop_set_code`, `pymeshop_channels` and `pymeshop_presets`.
`pymeshop_set_code` checks a script, adds its channels, approves it, runs
it and answers with the error or the result's point and polygon counts,
all as one undo step. With `viewport_capture` an assistant can look at
the result and fix the script.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Approval** | Whether the script may run on this computer | — |
| **Approve** | Lets a script from a file or another computer run | — |
| **Load Preset** | Puts an example script into the editor | — |
| **Apply Script** | Writes, approves and runs the edited script | — |
| **Revert Script** | Throws away edits not yet applied | — |
| Channel rows | The script's own settings | As declared |
| **New Channel**, **Type**, **Add Channel** | Add a channel | — |
| **Remove Channel** | Take a channel away | — |

## Related

- [Python scripting](python.md)
- [Mesh Stack selections](../panels/mesh-stack-selections.md)
