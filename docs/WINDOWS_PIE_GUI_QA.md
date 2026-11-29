# Windows pie: GUI checks

For Leo, Jason or Codex (Claude can't click Operandi). Use the QA app from
`scripts/bundle-dev.sh` with its own data folder (`OPERANDI_DEV_DATA`),
never your installed app. Start on the Model layout with a cube. "Alt" is
the Option key on a Mac. Each line: do this → expect that.

## Opening

1. Pointer over the 3D view, hold Alt+Space → a pie opens at once around
   the pointer: 3D View at the top, then clockwise UV View, Shader Tree,
   Schematic, Node View, Preview, Mesh Stack, Render. Without Cycles,
   Preview is greyed; with no material in the scene, Node View is greyed
   and its tooltip says what to add.
2. Ctrl+Space still opens the View pie (Top, Perspective ...), unchanged.
3. Edit > Input Map, search "Pie" → **Pie: Windows** is listed with
   Alt+Space; no clash banner.

## Docking beside the views

4. Note the 3D view's size. Alt+Space, flick to Mesh Stack (left) → the
   Mesh Stack appears left of the views, the views get narrower, nothing
   floats. The Mesh Stack tab is gone from the side column's tabs.
5. Alt+Space again → Mesh Stack is lit; flick to it → the Mesh Stack
   closes, the 3D view is exactly as wide as in step 4, and the Mesh
   Stack tab is back in the side column where it was.
6. Same with Shader Tree → docks right of the views (between the views and
   the side column), back to the old size when closed.
7. Schematic → docks under the views, the views get shorter; flick again →
   closes, the views are as tall as before. Animate > Schematic while it is
   docked says it is docked and opens no second window.
8. With a material in the scene, Node View → docks under the views. With
   Schematic open too, both are tabs in one row under the views. Close
   both → the views are back to their old size.
9. Open Mesh Stack and Shader Tree together, close them in either order →
   the views end at their old size.
10. Drag a divider between the views and a dock, then close the dock → the
    views take the whole room again (the sizes before the drag don't come
    back; only the dock's room is returned).

## UV View and 3D View

11. Over a 3D view, flick to UV View → the view splits, the right half is a
    UV view. UV View is lit over either half. Flick to it again → the UV
    view closes, the 3D view fills its old place exactly.
12. Make a panel a UV view with its content arrow, Alt+Space over it,
    3D View → it shows a 3D view in place, same size.

## Render and Preview

13. Flick to Render → the render window opens; Render is lit. Flick again
    → the window closes (a running render is cancelled).
14. Same for Preview (with Cycles).

## Other

15. None of these leaves an undo step (Edit > Undo is unchanged).
16. Tap Alt+Space without moving → the pie stays; click Mesh Stack → it
    docks, pie closes. Tap again, Esc → closes, nothing changes.
17. Quit with Mesh Stack docked and reopen → the layout comes back with
    it docked; the pie shows it lit and closes it (the views take its room).
