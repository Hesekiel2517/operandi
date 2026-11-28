<!-- help-ids: scene.importReference format:gltf ; template: concept ; since: 0.1.0 -->
# glTF files

**File > Import…** and **File > Open…** read glTF files (`.gltf` and `.glb`) as a whole scene: the items with their places and parents, their materials with pictures, cameras and lights.

## What comes in

- **Items and parents.** Every node of the file becomes an item under its parent, with its own position, rotation and scale. A node with a mesh becomes a mesh item, a camera node a camera, a light node a light, and any other node a **Group Locator**. A mesh's points stay in the mesh's own space, so moving the parent moves everything under it.
- **Instances.** When several nodes show the same mesh, the mesh comes in once and the other items are **Mesh Instances** of it. Copies a file asks to draw many times (GPU instancing) come in as Mesh Instances under their node.
- **Materials.** Each material becomes a material group in the **Shader Tree**, named after the material, with a **Material** and an **Image Map** layer per picture: base colour, metallic, roughness, normal, occlusion, emissive, alpha and the rest the file uses. The Material gets the file's factors, including clearcoat, sheen, transmission, specular, IOR and emission strength.
- **Pictures.** Pictures stored inside the file are unpacked into a folder named `<file name>_textures` next to the file, so the scene can find them. Pictures next to the file are used where they are.
- **Texture coordinates and colours.** Every UV set comes in: the first as **Texture**, the next as **Texture 2** and so on. Vertex colours come in as a colour map named **Color**.
- **Cameras** keep their field of view and clipping. **Lights** (directional, point and spot) keep their colour, cone and brightness.

A glTF file is in metres with Y up, so nothing is rescaled.

## What is left out

The import report lists what didn't come in. The common ones:

- Skins, morph targets, animation and material variants.
- Compressed files (Draco or meshopt) are refused with the name of what they need. WebP and KTX2 pictures are left out.
- A few material pictures: clearcoat normal and roughness, sheen and thickness. Their factors still come in.
- Vertex colours don't tint the material yet; they're kept as the **Color** map.

## Tips

- A file Operandi exported comes back with its materials exactly as they were saved.
- Keep the `_textures` folder next to the scene you save, or the pictures show as missing.

## Related

- [File menu](../menus/file.md)
