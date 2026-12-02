<!-- help-ids: Edge Relax ; template: tool ; since: 0.1.0 -->
# Edge Relax

**Edge Relax** evens out a bevel: it spreads the rows of a bevel's edges evenly round its curve. On any other run of edges it smooths the run into a curve.

## How to use

1. Select a bevel's edges, including the edge on either side.
2. Click **Edge Relax**.
3. Press **Q**, or click **Drop Tool**, to keep the result. **Cancel** takes it back.

## Smoothing a run of edges

Select a run of three or more connected edges that isn't a bevel, then
click **Edge Relax**. The run becomes a smooth curve:

- The first two and last two points of the run stay where they are.
- The points between are moved onto a curve that carries on the
  direction of the run's end edges. A dip in a straight row goes back
  onto the line.
- Dragging **Offset** slides the run's second and second-to-last points
  outward along its end edges (inward for a negative Offset).

A closed loop of edges, or a selection that branches, is refused.

## Related

- [Edge tab](index.md)
- [Selection: loops and rings](../selection/loops.md)
- [Edge Bevel](edge-bevel.md)
