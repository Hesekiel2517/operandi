<!-- help-ids: Auto Part by Distance..., operandi.autoPart ; template: tool ; since: 0.1.0 -->
# Auto Part by Distance

Give each group of nearby pieces its own part name, so they can be selected and edited group by group. A piece is a set of connected polygons.

## How to use

1. Select polygons, or none to work on the whole mesh.
2. Choose Geometry > Polygon > **Auto Part by Distance...**.
3. Set **Distance** and the other settings, and click **OK**.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Search Distance** | Pieces whose bounding boxes are this close or closer join a group; a chain of close pieces is one group. 0 keeps every piece apart. | 0 m |
| **Space** | Where the distance is measured: in the **XZ**, **XY** or **YZ** plane, or in 3D (**XYZ**). | XZ |
| **Prefix** | Text put in front of each part name. | (empty) |
| **Random Part Name** | Name each group with 12 random letters and digits instead of its number (counted from 0). | On |
| **Seed** | Another seed draws other names. | 0 |

## Tips

- Measuring on XZ ignores height, so stacked pieces such as floors of a building end up in one part.

## Related

- [Set Part and Set Material](part-material.md)
- [Selection modes](../selection/selection-modes.md): Parts mode selects by part
