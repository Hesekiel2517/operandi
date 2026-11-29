<!-- help-ids: Heat Weight..., operandi.heatWeight ; template: tool ; since: 0.1.0 -->
# Heat Weight

Fill a weight map with how far each point is from the selection, measured across the surface rather than straight through space.

## How to use

1. Select the points, edges or polygons the weights start from.
2. Click **Heat Weight...** in the Setup tab's Weighting section.
3. Set the map name, the distance and the shape, and click **OK**. One undo step takes it back.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Weight Map** | The map to write; it is made if the mesh has none of this name. | Weight |
| **Maximum Distance** | Points farther than this across the surface get 0. 0 reaches the farthest point. | 0 m |
| **Falloff Shape** | How the weight ramps from the selection outward: **Linear**, **Ease-In**, **Ease-Out**, **Smooth**, or **Constant** (the same weight everywhere inside Maximum Distance). | Linear |
| **Value** | The weight at the selection. | 100% |
| **Invert** | Turn the weights round (1 − w). | Off |

## Tips

- Distances follow the surface, so the far side of a thin wall counts as far away even when it is close in space.
- Pieces not connected to the selection get weight 0.
- The **Geodesic Weight** mesh operation's **Advanced Solver** uses the same measure.

## Related

- [Random falloff](random-falloff.md)
