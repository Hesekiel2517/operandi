<!-- help-ids: Add Loop, edge.addLoop, Add Point, edge.addPoint ; template: tool ; since: 0.1.0 -->
# Add Loop and Add Point

**Add Loop** cuts a new loop of edges across the polygons where you click an edge; **Add Point** adds one point on the edge.

## How to use

1. Click **Add Loop** (or **Add Point**) on the **Edge** tool tab: it arms.
2. Click an edge in the view. The new loop (or point) goes where you click;
   **Control**-click puts it in the middle of the edge.
3. Hold after the click and slide to move it along the edge.
4. Click the button again to disarm.

## Options

Besides the placement options (Position, Both Sides, Absolute Distance,
Preserve Curvature), Add Loop has four more in Tool Properties:

- **Keep Quads**: where the loop ends in a polygon with more than four
  sides, extra edges keep that polygon made of quads when they can.
- **Split**: the mesh comes apart along the new loop, leaving two
  separate edge loops on the same spot.
- **Cap Sections** (with Split): when the loop runs all the way round,
  each side is closed with one polygon.
- **Gap** (with Split): pushes the two sides apart by this distance,
  centred on where the loop would be.

These work the same way as Loop Slice's options of the same names.

## Related

- [Edge tab](index.md)
- [Selection: loops and rings](../selection/loops.md)
- [Slice tools](../edit/slice-tools.md)
