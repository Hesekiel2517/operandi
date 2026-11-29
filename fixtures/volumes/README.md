# VDB test volumes

`sphere.vdb` and `sphere-half.vdb` are a soft ball of smoke, 12 voxels
across at 0.1 m per voxel: a `density` grid falling from 1 at the centre to
0 at radius 6 voxels, and a `temperature` grid (y / 6) in its upper half.
`sphere-half.vdb` stores the same values as half floats.

Made with OpenVDB's Python module (`python3-openvdb` on Ubuntu):

    python3 make_sphere.py sphere.vdb
    python3 make_sphere.py sphere-half.vdb half

Used by `crates/operandi-core/tests/vdb_volumes.rs` and the app's
`volume_draw_tests.rs`.
