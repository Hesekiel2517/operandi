# `uv_view/`: a view in UV space (app)

Any view can show UV space instead of 3D (View > UV View): U right, V up,
the 0-1 tile as the texture's home. The owner file `../uv_view.rs` draws
the active mesh's UV map and handles selection there; this folder's
`tools.rs` runs Element Move, Smooth and Slide in a UV view.

See [`uv/`](../uv/README.md) for the UV editor and tools.
