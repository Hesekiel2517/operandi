# vdb-rs in Operandi

`src/` is vdb-rs 0.6.0 from crates.io (Traverse Research,
<https://github.com/Traverse-Research/vdb-rs>, commit
`f146fc083a2df19da555b1c976ed8cd6b5498748`), with the changes below.
`LICENSE` is the crate's own, unchanged: MIT, Copyright (c) 2023 Traverse
Research BV, which fits Operandi's GPL-3.0-or-later.

Only `operandi-core`'s VDB volume loader (`volume_bricks.rs`) uses it.
It is kept out of the workspace's members (root `Cargo.toml`, `exclude`),
so the workspace's clippy and tests don't run on it.

## Changes (each marked `Operandi:` in the source)

- A user's file can't panic the app: the `todo!`, `panic!` and `unwrap`
  calls on file data return the new `ParseError::Unsupported` or
  `ParseError::Damaged` instead, and a block or string claiming more than
  64 MiB is refused before it is allocated. A file without grid offsets
  is refused, and a second grid with a name already read is left out.
  The one assert left (`offset_to_local_coord`) checks offsets the crate
  computes itself; Operandi's loader also catches a panic as an error.
- Half-float grids: an empty block is read as nothing, as OpenVDB
  writes it (upstream read a size there and lost its place in the file).
- The magic number check compares against OpenVDB's real value
  (`0x56444220`); upstream compared against a value no file has.
- Transforms: `ScaleMap`, `TranslationMap`, `AffineMap` and `UnitaryMap`
  are read too (upstream: only the uniform and scale-translate maps).
- `VdbReader::read_transform_only`: a grid's transform without its
  voxels, so Operandi can frame a volume from the file's header.
- `Cargo.toml` is new: glam 0.30 (the workspace's) instead of `<=0.24`,
  no dev-dependencies (they were Bevy, for upstream's examples).

To update: copy `src/` from a newer release, re-apply the changes above,
and update the commit here and in docs/DEPENDENCIES.md.
