<!-- help-ids: operandi.acs.rigAdd, operandi.acs.guideFit, operandi.acs.guideMove, operandi.acs.guideMirror, operandi.acs.guideReset, operandi.acs.options, operandi.acs.context, operandi.acs.ikfk, operandi.acs.controllerMove, operandi.acs.controllerTurn, operandi.acs.build, operandi.acs.bind, operandi.acs.query ; template: tool ; since: 0.1.0 -->
# Auto Rig

**Auto Rig** builds a biped skeleton for your character: you fit a set of guides to the character, build the skeleton from them and bind the mesh to it.

Auto Rig is ported from Auto Character System 3 by Lukasz Pazera (MIT). Its Biped is ACS3's own: spine, neck, head, jaw, eyes, shoulders, arms with five fingers, and legs with heel, toe and bank pivots, with ACS3's proportions and names.

## How to use

1. Model or import your character standing, facing the front view, its left arm pointing to +X. The guides start in ACS3's relaxed A pose (arms angled down); a T pose works too, after you drag the arm guides up.
2. Open the **Setup** toolset and its **Rig** tab. The **Auto Rig** buttons are at the bottom.
3. Click **New Biped Rig**. Small diamonds appear: green on the left, red on the right, blue down the middle. Guides are named the ACS3 way, such as `Left.Leg_Thigh (Guide)`.
4. Select the character's mesh and click **Fit Guides to Mesh**. The rig takes the character's height and each guide moves inside its limb.
5. Drag any guide that isn't quite right. With no tool active, a press on a guide drags it; its twin on the other side follows, turned the mirrored way. Finger guides hang from the hand guide, so moving the hand brings the fingers.
6. Click **Build Skeleton**. Joints appear on the guides, joined as ACS3 joins its modules: legs to the spine's root, shoulders and neck to the chest, arms to the shoulders, fingers to the hand. Twist joints sit along the upper arm, forearm, thigh and shin, under the limb joint they share the bone with.
7. Select the mesh and click **Bind to Rig**. The mesh now follows the joints.

You can go back to step 5 at any time: move guides, then **Build Skeleton** again. The joints move onto the guides and a bound mesh keeps its weights.

## Contexts

A rig shows a different face for each step. Pick one from the context flyout:

| Context | What you see |
|---|---|
| **Guide Context** | Only the rig's guides, to fit them. |
| **Assemble Context**, **Meshes Context** | The skeleton in its setup pose. |
| **Form Context** | The skeleton in its setup pose, for binding and weights. |
| **Animate Context** | The animated pose (Setup off), with the rig's controllers in place of its joints. |

Switching context isn't an undo step, and the scene remembers it.

## Controllers

**Build Skeleton** also makes the rig's FK controllers, as ACS3 has them: a ring or box for each spine, neck, head, jaw, eye, shoulder, arm, hand, finger and leg joint, named the ACS3 way (`Left.Arm_Forearm (Ctrl)`), plus the Root controller, a flat box on the ground under the character. Each controller hangs from the one above it, so turning the upper arm swings the forearm and hand with it. The joints follow their controllers; twist and tip joints follow the joint they belong to.

Switch to **Animate Context** to see them. With no tool active, press a controller to select it and drag around it to turn it about the view; the turn is one undo step. The Rotate tool works on a selected controller too. Building again moves the controllers onto the new joints and keeps their animation.

## IK legs and arms

The legs are IK, as in ACS3: you place the foot and the leg follows.

- **Left.Leg_RevHeel (Ctrl)**, the box at the heel, is the foot's main control. Move it to plant the foot; the knee bends to reach it. Turn it to rock the foot back on its heel.
- **Left.Leg_RevFootTip (Ctrl)**, the flat box at the tip of the toes, rolls the foot up onto its toe tips.
- **Left.Leg_RevFootBall (Ctrl)**, the box at the ball of the foot, lifts the heel and keeps the toes on the floor, as in a step.
- **Left.Leg_RevFootToes (Ctrl)** lifts or curls the toes on their own.
- **Left.Leg_UpVector (Ctrl)**, the small ball out in front of the knee, points the knee: move it sideways to turn the knee in or out.

The arms have **Left.Arm_Hand_IK (Ctrl)** at the wrist and **Left.Arm_PoleVector (Ctrl)** behind the elbow, but they start in FK, as in ACS3.

### Switching IK and FK

Select any controller of an arm or leg and click **Switch IK/FK** on the Rig tab. The limb changes mode without moving: switching to FK sets the FK rings to the pose the IK made, and switching to IK brings the hand box (or the whole reverse foot) and the pole to where the FK pose has them. In the Animate context a limb shows only the controllers of its mode: the rings in FK, the hand or foot boxes and the pole in IK. The switch is one undo step; it sets the mode, it doesn't key it yet.

## Spline spine

The spine works the ACS3 way: two big boxes drive it.

- **Spine_Lower (Ctrl)**, the flat box at the bottom of the spine, carries the hips and legs. Turn it to swing the pelvis; the spine above bends to follow.
- **Spine_Upper (Ctrl)**, the box at the chest, carries the chest, neck, head and arms. Move it (with the Move tool) to lean the upper body; turn it to twist or bend the chest. The vertebrae between bend smoothly from one box to the other, each turning a little more than the one below it, and keep their lengths.
- **Spine_Hips (Ctrl)**, the ring below Lower, turns only the pelvis and legs.
- Each vertebra and the chest also has a small **Tweak** ring that rides on the spine. Turn or move one to adjust that vertebra alone; the vertebrae above it come along.

The parts that make the spine bend (its outputs and the points it aims at) are hidden in every context. Changing **Vertebrae** or moving the spine guides and building again rebuilds the spine to match.

The shoulders are plain FK for now; ACS3's IK limbs, foot roll, IK/FK switching and spine stretch come in later steps.

## Properties

| Name | What it does | Default |
|---|---|---|
| **Guide Symmetry** | Moving a guide moves its twin on the other side, position and turn; centre guides stay on the centre line. When both sides changed, the right side leads, as in ACS3. | On |
| **Vertebrae** | Vertebrae between the spine's root and the chest (2 to 15). Each has its own guide; changing the count spreads them evenly from the first vertebra to the chest. | 3 |
| **Neck Joints** | Joints in the neck (1 to 4). | 1 |
| **Upper Arm Twist**, **Forearm Twist**, **Thigh Twist**, **Shin Twist** | Twist joints along each bone (0 to 15), on both sides. | 2, 2, 2, 1 |

**More** and **Fewer** in the options flyout change a count; a built skeleton rebuilds. A count can't go down while a mesh is bound to the joints it would remove.

## Tips

- **Mirror Left to Right** copies one side's guides onto the other, handy after you've fitted one side with symmetry off.
- **Reset Guides** puts every guide back at the biped's proportions, and brings back any you deleted.
- Rigs made before Auto Rig used ACS3's Biped keep their own 15-guide biped (the **Simple Biped**): their guides, counts and skeleton work as before. Scripts can still make one with `operandi.acs.rigAdd preset:simpleBiped`.

## Related

- [Python scripting](../scripting/python.md): every Auto Rig button is a command (`operandi.acs.*`) you can run from scripts and the test bridge.
