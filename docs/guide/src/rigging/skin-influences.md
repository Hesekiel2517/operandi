<!-- help-ids: operandi.skin.addInfluence, operandi.skin.fillByDistance, operandi.skin.fillByDistanceDialog, operandi.skin.removeInfluence ; template: tool ; since: 0.1.2 -->
# Skin influences

A bound mesh follows its joints. An **influence** is anything the skin follows, and it doesn't have to be a joint: a locator, a group, a mesh or a muscle can pull part of the skin along too. Use one where a joint is the wrong tool: a locator to slide a shoulder blade, a group to nudge a cheek, a prop pressing into a sleeve.

An item influence moves its points by its own position, rotation and scale, measured from where it sat when you added it. Its shape doesn't matter: a mesh influence moves the skin as one solid piece. For a skin that follows a shape, use [Muscles](muscles.md).

## How to use

### Add an influence

1. Turn on **Setup** (Rig tab). Like Bind, this changes what the mesh is bound to, so it happens in the setup pose.
2. Select the item or items to add, then the bound mesh last.
3. Click **Rig tab ▸ Skin ▸ Add Influence**.

Each item joins the mesh's skin with an empty weight map named after it. Nothing moves yet, because it has no weights. Adding the same item again does nothing. It is one undo step.

### Give it weights

An item has no bone to measure from, so its weights come from you.

**By distance**

1. Select the influence, then the bound mesh.
2. Click **Rig tab ▸ Skin ▸ Fill by Distance**.
3. Set **Radius** and click **OK**.

Points within the Radius of the item get weight: all of it right at the item, fading smoothly to none at the Radius. The other influences give up exactly that much at each point, so every point still adds up to 100%. Filling again replaces the last fill, so try a Radius, look, and try another.

The distance is measured from the item's origin for a locator or group, from the nearest edge of the shape for a mesh, and from the line between **Start** and **End** for a muscle.

**By painting**

Select the influence item. Its weight map is now the one the Vertex Map brushes paint, the same as selecting a joint.

### See and manage a skin's influences

In the **Items** list, open a bound mesh, then its **Skin** row. Joints show the joint icon; other items show their own. Right-click an influence for:

- **Disable / Enable**: switch it off without losing its weights.
- **Select Item**: select the item itself.
- **Fill by Distance…**: the dialog above, for this influence.
- **Remove Influence**: take it out of the skin (Setup mode). Its weight map is deleted and its share goes back to the other influences at every point it held.

Deleting an influence item from the scene leaves the skin to the others in the same way; undo brings it back with its weights.

## Properties

| Name | What it does | Default |
| --- | --- | --- |
| **Radius** (Fill by Distance) | How far from the item its weight reaches. | 10 cm |

## Tips

- Add the influence where you want its rest position to be. Moving it in Setup mode moves that rest position; moving it outside Setup moves the skin.
- A small Radius gives a firm, local push. A large one drags a soft, wide area.
- Parent a locator influence to a joint and it rides the skeleton while you animate just its offset.

## Commands

`operandi.skin.addInfluence`, `operandi.skin.fillByDistance`, `operandi.skin.removeInfluence`. See the commands reference for their arguments.
