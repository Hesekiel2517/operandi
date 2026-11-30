<!-- help-ids: scene.importReference format:gltf ; template: concept ; since: 0.1.0 -->
# glTF files

**File > Import…** and **File > Open…** read glTF files (`.gltf` and `.glb`) as a whole scene: the items with their places and parents, their materials with pictures, cameras and lights. **File > Export ▸ glTF** and **glTF Binary** write them the same way.

## What comes in

- **Items and parents.** Every node of the file becomes an item under its parent, with its own position, rotation and scale. A node with a mesh becomes a mesh item, a camera node a camera, a light node a light, and any other node a **Group Locator**. A mesh's points stay in the mesh's own space, so moving the parent moves everything under it.
- **Instances.** When several nodes show the same mesh, the mesh comes in once and the other items are **Mesh Instances** of it. Copies a file asks to draw many times (GPU instancing) come in as Mesh Instances under their node.
- **Materials.** Each material becomes a material group in the **Shader Tree**, named after the material, with a **Material** and an **Image Map** layer per picture: base colour, metallic, roughness, normal, occlusion, emissive, alpha and the rest the file uses. The Material gets the file's factors, including clearcoat, sheen, transmission, specular, IOR and emission strength.
- **Pictures.** Pictures stored inside the file are unpacked into a folder named `<file name>_textures` next to the file, so the scene can find them. Pictures next to the file are used where they are. WebP and KTX2 (GPU-compressed) pictures are turned into PNG in that folder, so rendering and export can use them too.
- **Compressed files.** Files made smaller with Draco or meshopt compression, or with packed (quantized) points and UVs, come in like any other; the import report says what was unpacked.
- **Texture coordinates and colours.** Every UV set comes in: the first as **Texture**, the next as **Texture 2** and so on. Vertex colours come in as a colour map named **Color**, and a **Vertex Colors** layer in the material multiplies the base colour by it, as glTF does.
- **Cameras** keep their field of view and clipping. **Lights** (directional, point and spot) keep their colour, cone and brightness.
- **Morph targets.** Each morph target becomes a morph map on its mesh, named as the file names it (or **Morph 1**, **Morph 2** and so on). The mesh's **Mesh Stack** gets one **Morph Influence** step per target, with **Strength** set to the file's weight, so the model looks as the file shows it and you can dial each target in or out.
- **Skins.** The nodes a skin moves become joints, posed as the file binds them. Each joint gets a weight map named after it on the skinned mesh, and the mesh's **Mesh Stack** gets a **Skin** step after its morph steps. Moving or animating a joint bends the mesh just as glTF viewers do. Turn on **Setup** to see the model in its bind pose.
- **Material variants.** When a file offers several looks for the same model (a red and a blue version, say), every variant's materials come into the **Shader Tree** and the model shows the file's default. The mesh lists its variants in its **Tags** (as **glTF Variants**). To switch, run `operandi.gltf.variant Red` on the command line, with the variant's name; `operandi.gltf.variant` with no name goes back to the default. Each switch is one undo step.
- **Animation.** Moves, turns and scales of nodes come in as keys on their position, rotation and scale, with a key on every frame so curves and smooth turns play back exactly. The frame rate is set to the one the file's keys are spaced on (24, 25, 30, 60 and other common rates). When a file holds several animations, they are laid one after another on the **Timeline**, a second apart, each with a marker named after it; a node an animation doesn't move holds its own pose there.

A glTF file is in metres with Y up, so nothing is rescaled.

## What is left out

The import report lists what didn't come in. The common ones:

- Animated morph target weights: the **Morph Influence** steps keep the file's starting weights.
- A few material pictures: clearcoat normal and roughness, sheen and thickness. Their factors still come in.

## What goes out

- **Items and parents.** Every visible mesh item, **Group Locator**, camera and light becomes a node under its parent, with its own position, rotation and scale. An item that glTF has no node for (a backdrop, say) is left out, and the items under it move up to the next item above, keeping their places.
- **Instances.** A **Mesh Instance** shares its mesh with the original, so the file holds the mesh once.
- **Materials** are what the renderer shades with: base colour, alpha, metallic, roughness, normal map, occlusion, emission, clearcoat, sheen, transmission, specular and IOR. Pictures go inside the file. When a picture's channels don't match what glTF expects (roughness in the red channel, for example), Operandi writes a new picture that does.
- **UV maps and colours.** Every UV map goes out, **Texture** first, and the **Color** map as the vertex colours.
- **Lights.** Directional, point and spot lights go out; other kinds are left out and the export report says so.
- **Material variants.** A mesh that came in with variants goes out with them again; the variant showing becomes the file's default.
- **Joints, skins and morphs.** Joints go out as nodes. A mesh whose **Mesh Stack** holds only **Morph Influence** and **Skin** steps goes out in its rest shape: each **Morph Influence** step becomes a morph target with its **Strength** as the starting weight, and the **Skin** step a glTF skin, so other programs bend it as Operandi does. A point keeps its eight strongest joints. A **Skin** set to **Dual Quaternion** goes out blending linearly, as glTF does.
- **Animation.** Moving items go out sampled once a frame. Each range marker on the **Timeline** becomes one animation named after it; with none, the whole scene range is one animation. Constraints and IK aren't baked in yet.

The **File I/O** preferences choose what goes out: all items, the selection, or the selection with everything under it, and whether materials, geometry and tangents are written.

## Tips

- A file Operandi exported comes back with its materials exactly as they were saved.
- Turn on **Save Tangent Basis** in the File I/O preferences when a material uses a normal map, so other programs shade it the same way.
- Keep the `_textures` folder next to the scene you save, or the pictures show as missing.

## Related

- [Seeing a glTF model as it will look](gltf-look.md)
- [File menu](../menus/file.md)
