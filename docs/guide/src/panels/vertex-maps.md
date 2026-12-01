<!-- help-ids: Vertex Maps ; template: panel ; since: 0.1.1 -->
# Vertex Maps

The **Vertex Maps** panel lists every vertex map of the selected mesh,
grouped by kind: **Weight Maps**, **UV Maps**, **Morph Maps**, **Color
Maps**, **Normal Maps** and **Other Maps**. Add it to a panel group with
**+** > **Data Lists** > **Vertex Maps**.

## Parts

| Part | What it does |
|---|---|
| Kind rows | One row per kind the mesh has. Click the triangle to close or open the kind. |
| Map rows | The maps of that kind, by name. The selected weight map and the current UV map are highlighted. |

## Common tasks

- **Select a weight map**: click it. Vertex Map falloffs and the weight
  tools use it.
- **Pick the UV map to work on**: click it, as in the **UV Maps** panel.
  Double-click it to open the **UV Editor** on it.
- **Pick several maps**: **Shift**-click or **Control**-click (**Cmd**-click
  on a Mac) more maps.
- **Rename a map**: click it, pause, and click it again, or right-click it
  and choose **Rename…**. One **Undo** takes it back.
- **Delete a map**: right-click it and choose **Delete**. The mesh's
  points stay; only the map goes.

## Related

- [Properties panel](properties.md)
- [Items list](items-list.md)
