<!-- help-ids: falloff.random ; template: concept ; since: 0.1.0 -->
# Random falloff

The Random falloff gives each element, each connected piece, or each part its own random weight, so a Move, Rotate or Scale changes every one by a different amount. Choose **Random** from the Falloff menu, or add it on top of another falloff.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Source** | **Element**: every selected point, edge or polygon draws its own weight. **Selection Island**: every connected piece of the selected polygons shares one. **Part Tag**: polygons with the same part share one. | Element |
| **Seed** | Another seed draws other weights; the same seed always draws the same ones. | 1074 |
| **Bipolar** | Weights run from −1 to 1 instead of 0 to 1, so some pieces move the opposite way. | Off |
| **Mix Mode** | How it combines with the falloffs before it. | Multiply |

## Tips

- With nothing selected, every element, piece or part takes part.
- A point shared by two selected polygons takes the weight of the first one, so Element keeps neighbouring polygons joined.
- To scatter separate pieces, use **Selection Island** or **Part Tag**: each piece then moves as a whole.

## Related

- [Soft Selection tools](soft-selection.md)
- [Auto Part by Distance](../polygon/auto-part.md)
