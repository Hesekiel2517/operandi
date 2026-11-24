<!-- help-ids: operandi.acs.rigAdd, operandi.acs.guideFit, operandi.acs.guideMove, operandi.acs.guideMirror, operandi.acs.guideReset, operandi.acs.options, operandi.acs.context, operandi.acs.build, operandi.acs.bind, operandi.acs.query ; template: tool ; since: 0.1.0 -->
# Auto Rig

**Auto Rig** builds a biped skeleton for your character: you fit a set of guides to the character, build the skeleton from them and bind the mesh to it.

Auto Rig is based on Auto Character System by Lukasz Pazera (MIT).

## How to use

1. Model or import your character standing in a T pose, facing the front view, its left arm pointing to +X.
2. Open the **Setup** toolset and its **Rig** tab. The **Auto Rig** buttons are at the bottom.
3. Click **New Biped Rig**. Small diamonds appear: green on the left, red on the right, blue down the middle.
4. Select the character's mesh and click **Fit Guides to Mesh**. The rig takes the character's height and each guide moves inside its limb.
5. Drag any guide that isn't quite right. With no tool active, a press on a guide drags it; its twin on the other side follows.
6. Click **Build Skeleton**. Joints appear on the guides.
7. Select the mesh and click **Bind to Rig**. The mesh now follows the joints.

You can go back to step 5 at any time: move guides, then **Build Skeleton** again. The joints move onto the guides and a bound mesh keeps its weights.

## Contexts

A rig shows a different face for each step. Pick one from the context flyout:

| Context | What you see |
|---|---|
| **Guide Context** | Only the rig's guides, to fit them. |
| **Assemble Context**, **Meshes Context** | The skeleton in its setup pose. |
| **Form Context** | The skeleton in its setup pose, for binding and weights. |
| **Animate Context** | The animated pose (Setup off). |

Switching context isn't an undo step, and the scene remembers it.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Guide Symmetry** | Moving a guide moves its twin on the other side; centre guides stay on the centre line. | On |
| **Vertebrae** | Spine joints between the hips and the chest (1 to 8). | 3 |
| **Neck Joints** | Joints in the neck (1 to 4). | 1 |
| **Upper Arm Twist**, **Forearm Twist**, **Thigh Twist**, **Shin Twist** | Extra joints along each bone (0 to 4), on both sides. | 0 |

**More** and **Fewer** in the options flyout change a count; a built skeleton rebuilds. A count can't go down while a mesh is bound to the joints it would remove.

## Tips

- **Mirror Left to Right** copies one side's guides onto the other, handy after you've fitted one side with symmetry off.
- **Reset Guides** puts every guide back at the biped's proportions, and brings back any you deleted.

## Related

- [Python scripting](../scripting/python.md): every Auto Rig button is a command (`operandi.acs.*`) you can run from scripts and the test bridge.
