<!-- help-ids: Vertex Slide ; template: tool ; since: 0.1.0 -->
# Vertex Slide

**Vertex Slide** moves points along one of their edges, so the shape of the mesh stays the same.

## How to use

1. Press **1** for Vertices and select the points.
2. Press **S**, or click **Vertex Slide**.
3. Drag in the view.
4. Press **Q**, or click **Drop Tool**, to keep the result. **Cancel** takes it back.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Merge Vertices** | A point that reaches its neighbour merges with it. | Off |
| **Face Handle** | Kept as a setting; it doesn't change the slide yet. | Off |

With **Interpolation** set to Distance, a distance longer than the edge carries the point past its neighbour, which can fold the polygon at the end. Turn on **Stop Negative Slide** to halt each point at its neighbour instead; with **Merge Vertices** on it then merges there.

## Related

- [Vertex tab](index.md)
- [Selection modes](../selection/selection-modes.md)
- [Slide](../edit/slide.md)
