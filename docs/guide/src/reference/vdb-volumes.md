<!-- help-ids: item.create volume.vdb ; template: concept ; since: 0.1.0 -->
# VDB Volumes

A **VDB Volume** item shows smoke, clouds or fire from an OpenVDB (`.vdb`) file in the viewport, lit and self-shadowed, so you can place it in your scene and see it with the rest of your models.

The file stays where it is: the scene keeps its path, not a copy. If you move the scene to another computer, move the `.vdb` file with it and pick it again with **Browse...**.

## Add a volume

1. In the **Items** list, click **Add Item** and choose **Volumes > VDB Volume**.
2. A file panel opens: pick a `.vdb` file. (Cancelled it? Click **Browse...** in the **VDB Volume** tab of the Properties panel.)
3. The volume's box appears straight away; the smoke follows once the file is read (big files take a moment, and the app keeps working meanwhile).

## Play a sequence

A simulation is usually saved as one file per frame, such as `smoke.0001.vdb`, `smoke.0002.vdb` and so on. Pick any one of them and the volume finds the others in the same folder: **Sequence** turns on, and the volume shows the file whose number matches the current frame as you play or scrub the timeline.

- Before the first file and after the last, the volume holds the first or last file.
- A number with no file of its own shows the file before it.
- **Frame Offset** shifts which file a frame shows: at 10, frame 1 shows file 11.
- Turn **Sequence** off to show only the file you picked, at every frame.

While a file is being read, the volume keeps showing the one before, so playback doesn't blink; on a big cache it may lag behind the timeline.

Move, rotate and scale the item like any other. Hide it with its eye in the **Items** list. Select it and press **Shift+A** to frame it.

Meshes in front of the volume hide it, and a mesh inside the smoke shows through only where the smoke is thin.

## Properties

### File

| Name | What it does | Default |
|---|---|---|
| **VDB File** | The file to show. | None |
| **Reload File** | Reads the file again after it changed on disk. | |
| **Sequence** | Plays the numbered files beside the picked one, one per frame. Shown only when there are such files; the line below it says which file is showing. | On when found |
| **Frame Offset** | Added to the current frame to choose the file. | 0 |
| **Density Grid** | The grid that makes the smoke. **(automatic)** takes a grid named density, smoke or d, else the first float grid. | (automatic) |
| **Temperature Grid** | The grid that makes fire. **(automatic)** takes a grid named temperature, flames, flame, heat, fire or temp; a file without one has no fire. | (automatic) |
| **Density Cutoff** | Parts of the volume with no voxel denser than this are left out. Higher uses less memory but loses thin wisps. | 0.001 |
| **Max Memory** | The most graphics memory this volume may take. A bigger file is read at every second (or third...) voxel to fit, so it looks a little softer. | 512 MiB |

### Placement

| Name | What it does | Default |
|---|---|---|
| **Unit Scale** | Multiplies the file's own size. Files are often in centimetres: 0.01 turns them into metres. | 1 |
| **Center** | Puts the volume's centre at the item's origin instead of where the file has it. | Off |
| **Axis Order** | Which file axis becomes the item's X, Y and Z, for files whose up axis isn't Y. | XYZ |

### Quality

| Name | What it does | Default |
|---|---|---|
| **Ray Steps** | The most samples along each ray through the volume. Lower is faster while you scrub; higher is smoother. | 192 |
| **Step Scale** | How far apart the samples are, in voxels. Larger is faster and coarser. | 1 vox |
| **Jitter** | Starts each ray a little offset, which turns banding into fine grain. | On |

### Smoke, Light, Fire and Output

| Name | What it does | Default |
|---|---|---|
| **Density Scale** | Makes the smoke thicker or thinner. Try this first when the smoke looks wrong. | 1 |
| **Opacity** | How much of what is behind the volume it can hide. | 100 % |
| **Smoke Color** | The smoke's colour in full light. | Light grey |
| **Self Shadow** | How strongly the smoke shadows itself; 0 turns the shadows off and is fastest. | 1 |
| **Shadow Steps** | Samples along each shadow ray. | 6 |
| **Shadow Reach** | How far a shadow reaches, in voxels. Larger is softer. | 24 vox |
| **Light Direction** | Where the light comes from, in the item's own space. | 0.4, 0.8, 0.3 |
| **Light Color** | The light's colour. | Warm white |
| **Ambient** | Light every part of the smoke gets, shadowed or not. | 25 % |
| **Emission** | How bright the fire is. Needs a temperature grid. | 0.3 |
| **Temp Min** | Where in the file's range of heat the fire starts. Usually the setting that makes fire look right. | 0 % |
| **Temp Max** | Where in that range the fire is hottest. | 100 % |
| **Blackbody** | 0 % gives the fire one flat colour; 100 % colours it from dark red through orange to white by its heat. | 100 % |
| **Exposure** | Brightens or darkens all the volume's light. | 1 |

## Tips

- The viewport preview is for placing and judging the volume. Renders don't include VDB Volumes yet.
- A volume that looks empty is often in a different unit: try **Unit Scale** 0.01, then press **Shift+A**.
- Scenes with a VDB Volume save in a format older versions of the app can't open.

## Related

- [Items list](../panels/items-list.md)
