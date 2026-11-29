<!-- help-ids: Edges by Length..., Edges by Normal..., Edges by Direction..., Polygons by Area..., Random Selection..., Edges by Polygon Angle..., Colinear by Angle..., operandi.select.edgeLength, operandi.select.edgeNormal, operandi.select.edgeDirection, operandi.select.polygonArea, operandi.select.random, operandi.select.edgePolygonAngle, operandi.select.vertexColinearAngle ; template: concept ; since: 0.1.0 -->
# Conditional selection

These commands select the elements that meet a measured condition: a length, a direction, an area, a chance, or an angle. They are in the Select > Conditional menu. Each opens a dialog with its settings first, and adds what it finds to the selection; **Deselect** removes it instead.

## Commands

| Button | Selects | Settings (defaults) |
|---|---|---|
| **Edges by Length...** | Edges shorter than, between or longer than a length. | **Operator** Range, **Length** 0.1 m, **Minimum** 0 m, **Maximum** 1 m |
| **Edges by Normal...** | Edges that face like the last selected edge. | **Tolerance** 0°; **Open Edges** Outward (a border edge faces out of its polygon) or Polygon Normal |
| **Edges by Direction...** | Edges that run like the last selected edge, either way along it. | **Tolerance** 0° |
| **Edges by Polygon Angle...** | Edges whose two polygons meet at an angle in range. | **Convex** on, **Concave** off; **Operator** Greater Than, **Angle** 30° |
| **Polygons by Area...** | Polygons smaller than, between or larger than an area. | **Operator** Range, **Area** 0.01, **Minimum** 0, **Maximum** 1 |
| **Colinear by Angle...** | Points where their two edges bend by at most **Angle**; curve points count too. | **Angle** 1° |
| **Random Selection...** | About **Percentage** of the current mode's elements, drawn from **Seed**. | **Seed** 0, **Percentage** 50% |

Every dialog also has **Deselect**, which takes the matching elements out of the selection instead of adding them. Edges by Normal and Edges by Direction compare with the last edge you selected, so select one edge first.

Lengths, areas and directions are measured in world space, so a scaled mesh is measured as you see it.

## Related

- [Select by shape](select-by-shape.md)
- [Select tab](select-tab.md)
