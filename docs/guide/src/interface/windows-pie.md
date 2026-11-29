<!-- help-ids: operandi.panel.edge, operandi.panel.uvSplit, operandi.window.toggle ; template: concept ; since: 0.1.1 -->
# Windows pie

The **Windows** pie changes what a view panel shows and opens or closes the editors you use beside the views, without leaving the view. Hold **Alt+Space** (**Option+Space** on a Mac) over a view panel.

## Open an editor beside the views

1. Point at a view.
2. Hold **Alt+Space**. The pie opens around the pointer.
3. Move toward **Mesh Stack**, **Shader Tree**, **Node View** or **Schematic** and let go of the keys.

The editor docks against the views, and the views get smaller to make room for it:

| Button | Docks |
| --- | --- |
| **Mesh Stack** | On the left of the views. |
| **Shader Tree** | On the right of the views. |
| **Node View** | Under the views. Greyed when the scene has no material: add one in the **Shader Tree** first. |
| **Schematic** | Under the views. |

A button is lit while its editor is docked. Pick it again and the editor closes; the views get back exactly the room they had before. **Node View** and **Schematic** share one row of tabs under the views when both are open.

If the editor was a tab in a side column, it leaves the column while it is docked and goes back to the same tab when it closes.

## Show a UV view beside a 3D view

Pick **UV View** over a view: the view splits, and its right half shows a UV view. Pick **UV View** again, over either half, and the UV view closes; the view fills its old place again.

**3D View** makes the panel under the pointer a 3D view, in the same place and at the same size.

## Render and Preview

**Render** opens the render window and **Preview** the live preview window. They open in their own windows. A lit button closes its window again; closing the render window stops a render that is still running. **Preview** is greyed when this build has no renderer.

## Tap instead of hold

Tap **Alt+Space** without moving and the pie stays open. Click a button to run it, or press Esc or click elsewhere to close the pie and change nothing.

## Use another key

The pie is **Pie: Windows** in Edit > Input Map. Give it any key there, the same way as any other shortcut. Its buttons are a pie form, so you can change them in the Form Editor like any other pie.
