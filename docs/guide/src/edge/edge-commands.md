<!-- help-ids: Edge Spin, edge.spinQuads, Join, edge.join, Join Averaged, Edge Collapse, edge.collapse, Edge Remove, edge.remove, Edges To Curves, edges.toCurve, Unbevel, edge.unbevel, Edge Subdivide, edge.subdivide ; template: tool ; since: 0.1.0 -->
# Edge commands

One-click commands on the selected edges.

## The commands

| Button | Key | What it does |
|---|---|---|
| **Spin** | **V** | Turns each selected edge to the next corners of its two polygons. |
| **Join** |  | Joins each selected edge into one point, at its end. |
| **Join Averaged** |  | Joins each selected edge into one point, at its middle. |
| **Collapse** | **Control+Backspace** | Removes the edges and joins their polygons. |
| **Remove** | **Shift+Backspace** | Removes the edges, merging the polygons either side into one. |
| **Edges To Curves** |  | Makes curves along the selected edges. |
| **Unbevel** |  | Turns a bevel's rows of edges back into a sharp edge. |
| **Edge Subdivide** | **D** | Adds points along the selected edges. |

## Spinning across a straight row of points

On a boxy model, a spin can line a polygon up with a straight row of
points, so every corner sits on one line and the polygon has no area.
Spin keeps that flat polygon rather than refusing; press **V** again and
the edge turns on to the next corners, giving the polygon its area back.

## Related

- [Edge tab](index.md)
- [Selection: loops and rings](../selection/loops.md)
- [Remove and Collapse (points)](../vertex/remove-collapse.md)
