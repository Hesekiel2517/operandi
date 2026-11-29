# Add Arm Muscles: hand test (MU-72, branch muscles-stage2-b-leftovers)

Use the QA build with its own data folder. Animate layout, Rig tab. Write
down anything that looks or behaves wrong, with the step number; each
finding becomes a fix and a regression test.

The steps a script can do (a second bound mesh, a mesh bound later, run
from Animate at another frame, undo/redo, save/reopen, no doubles) are
covered by `mu72_add_arm_muscles_in_use` in core's `muscle.rs`. This list
is what needs eyes and a mouse.

## Set up

1. New scene. **Rig tab ▸ Add Rig ▸ ACS3 Biped**, fit the guides to a
   character mesh and **Build Skeleton**, then **Bind** the mesh
   (docs/AUTO_RIG_GUI_QA.md has the long version).

## Add Arm Muscles

2. Select the rig (or the bound mesh). **Rig tab ▸ Add Arm Muscles**. A
   "Muscles" group appears under the rig with Bicep_L, Tricep_L, Bicep_R
   and Tricep_R, each with the muscle icon and a red wire.
3. Look from the front, the side and the top with the mesh in wireframe:
   each bicep lies along the front of its upper arm and each tricep
   along the back, **inside** the skin, about the thickness of the arm's
   muscle. Left and right mirror each other. Note any that poke out, sit
   on the wrong side or look far too thin or fat.
4. The bound mesh's Mesh Stack shows **Muscle Push** right after its
   skin step. One Cmd+Z removes the muscles, the group and the push
   step; Cmd+Shift+Z brings them all back.
5. Run **Add Arm Muscles** again: nothing new, no doubles, and no new
   undo step.

## In use

6. Animate context. Bend the left elbow with the pose tool: the bicep
   fattens and the upper arm's skin swells over it. Straighten past
   rest (if the joint allows): the tricep side fills instead. The right
   arm doesn't change.
7. Turn the Muscle Push step's eye off and on with the elbow bent: the
   swell goes and comes back. The skin never caves in or spikes.
8. Twist the forearm and raise the whole arm at the shoulder: the
   muscles stay along the arm and don't flip or shoot off.
9. Select Bicep_L. In Properties, **Tension** and **Bulge** each have a
   key status light. Click Tension's light: it turns red (a key on this
   frame). Move to another frame, drag Tension up, key it again, and
   play: the flex animates with no joint moving. Bulge keys the same
   way. (MU-70)
10. Set Bicep_L's **Jiggle** to 50%. With playback stopped, drag the
    hand's joint (or the forearm) quickly and stop: the bicep wobbles
    while you drag and for about half a second after you let go, then
    is still. Cmd+Z undoes the drag only; nothing about the wobble is in
    the undo list. (MU-71)
11. Scrub the timeline and step frames: no wobble that depends on how
    fast you scrub. A frame looks the same every time you land on it.
12. F9 while the bicep is mid-wobble (drag, let go, press F9 at once):
    the render shows the settled shape, not the wobble.
13. Save, close, reopen: the muscles, the push step and the Tension keys
    are as saved.
