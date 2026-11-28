<!-- help-ids: meshop.falloffAdd, meshop.falloffLink, meshop.falloffUnlink, meshop.falloffSet, Falloffs, Add Falloff ; template: concept ; since: 0.1.2 -->
# Falloffs in the Mesh Stack

A falloff fades a Mesh Stack step in and out across the mesh: full
strength where the falloff is 100%, nothing where it's 0%. Each step that
can use one has its own **Falloffs** row, so a falloff shapes only the
steps it's plugged into.

## Add a falloff to a step

1. In the **Mesh Stack**, click the arrow on the step's row to show its
   **Falloffs** row.
2. Click **(Add Falloff)** under it.
3. Under **New**, pick **Linear**, **Radial**, **Cylinder** or **Noise**.

The new falloff is fitted to the step's shape: a Linear falloff runs along
a primitive's axis, from full at its top to nothing at its base. It also
shows in the **Items** list as an item of its own, named after its type
(**Linear Falloff**).

A step takes one falloff for now. Adding another replaces the one that's
there (the old falloff item stays in the scene).

## Change a falloff

Select the step. **Properties** shows the step's own tab and, beside it,
a tab named after its falloff, with the falloff's **Falloff Type** and its
values (**Start** and **End**, or **Center** and **Size**, and **Shape**).
Clicking the falloff's row in the list brings that tab up.

With the step selected you can also drag the falloff's points in the view.

A falloff is read in its item's own space. To move, turn or scale it as a
whole, click **Select Falloff Item** and change its **Position**,
**Rotation** and **Scale** like any other item.

## Share one falloff between steps

Click **(Add Falloff)** under another step and pick the falloff under
**Existing**. Both steps now follow the same falloff item: change it once
and both update. The falloff's tab says how many steps use it.

## Remove a falloff

Right-click the falloff's row and choose **Remove Falloff**, or click
**Remove Falloff** on its tab. The falloff item stays in the scene, so you
can plug it in again. Deleting the falloff item removes it from every step
that used it.

## What a falloff does to each step

- Steps that move points (**Push**, **Jitter**, **Edge Slide**,
  **Edge Relax** ...) move each point by the falloff's strength at its old
  place.
- Deformers (**Bend**, **Twist**, **Magnet**, **Lattice**, **Wrap** ...)
  move each point by the falloff's strength there, on top of their own
  **Strength**.
- **Polygon Bevel** and **Smooth Shift** weigh their shift and inset by
  it, as their tools do.
- The primitives (**Cube**, **Sphere**, **Cylinder**, **Cone**,
  **Capsule**, **Ellipsoid**, **Torus**) are built with it through their
  own **Falloff Scale**, **Offset** and **Twist** rows.
- A step that adds or removes points, such as **Subdivide**, and the UV
  and vertex map steps aren't shaped yet: their row says "Not shaped by
  falloffs yet".

Only the steps that can use a falloff have a **Falloffs** row. Booleans,
drills, curve steps and the **Symmetry** and **Set Work Plane** steps
don't.

## Older scenes

Scenes saved with a **Falloff** step open with that step turned into a
falloff item, plugged into each step above it that has a **Falloffs** row,
so they look as they did.

## Scripts

- `meshop.falloffAdd type:linear` adds a new falloff to the selected step
  (or the one named with `op:op:<item>:<op>`).
- `meshop.falloffLink falloff:<id>` plugs an existing falloff item in.
- `meshop.falloffUnlink falloff:<id>` takes it out.
- `meshop.falloffSet falloff:<id> layers:<json>` sets its values.

## Related

- [Tool steps in the Mesh Stack](mesh-stack-tool-steps.md)
- [Mesh Stack selections](mesh-stack-selections.md)
