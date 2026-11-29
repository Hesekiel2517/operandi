//! Gaussian splats: reading 3DGS PLYs, cleanup filters, baking, depth
//! order and proxy deformation (operandi-core `splats/`).

use glam::{Mat4, Quat, Vec3};
use operandi_core::splat_cloud::{self, LoadOptions, SH_C0};
use operandi_core::splat_deform;
use operandi_core::splat_filter::{self, CropShape, SplatFilters};
use operandi_core::splat_sort::{self, SortCull};

/// One splat record for [`ply`]: position, base colour, opacity (0..1),
/// sigma per axis and rotation.
pub(crate) struct Rec {
    pub(crate) p: Vec3,
    pub(crate) rgb: Vec3,
    pub(crate) alpha: f32,
    pub(crate) sigma: Vec3,
    pub(crate) rot: Quat,
}

pub(crate) fn rec(p: Vec3) -> Rec {
    Rec {
        p,
        rgb: Vec3::splat(0.5),
        alpha: 0.9,
        sigma: Vec3::new(0.03, 0.02, 0.01),
        rot: Quat::IDENTITY,
    }
}

/// A 3DGS PLY with SH band 0 and an extra property (`f_rest_0..44`, so
/// SH band 1 is present when `with_sh`).
pub(crate) fn ply(records: &[Rec], with_sh: bool) -> Vec<u8> {
    let mut names: Vec<String> = [
        "x", "y", "z", "nx", "ny", "nz", "f_dc_0", "f_dc_1", "f_dc_2",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if with_sh {
        names.extend((0..45).map(|i| format!("f_rest_{i}")));
    }
    names.extend(
        [
            "opacity", "scale_0", "scale_1", "scale_2", "rot_0", "rot_1", "rot_2", "rot_3",
        ]
        .map(String::from),
    );
    let mut out = format!(
        "ply\nformat binary_little_endian 1.0\nelement vertex {}\n",
        records.len()
    );
    for n in &names {
        out += &format!("property float {n}\n");
    }
    out += "end_header\n";
    let mut bytes = out.into_bytes();
    for (i, r) in records.iter().enumerate() {
        let dc = (r.rgb - Vec3::splat(0.5)) / SH_C0;
        let logit = (r.alpha / (1.0 - r.alpha)).ln();
        let mut values = vec![r.p.x, r.p.y, r.p.z, 0.0, 0.0, 0.0, dc.x, dc.y, dc.z];
        if with_sh {
            values.extend((0..45).map(|c| (i * 100 + c) as f32));
        }
        values.extend([
            logit,
            r.sigma.x.ln(),
            r.sigma.y.ln(),
            r.sigma.z.ln(),
            r.rot.w,
            r.rot.x,
            r.rot.y,
            r.rot.z,
        ]);
        for v in values {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
    }
    bytes
}

fn no_flip() -> LoadOptions {
    LoadOptions {
        flip_axes: false,
        ..LoadOptions::default()
    }
}

fn close(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-4
}

#[test]
fn splat_files_are_told_apart_from_mesh_plys() {
    assert!(splat_cloud::is_splat_ply(&ply(&[rec(Vec3::ZERO)], false)));
    let mesh = b"ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\nproperty float y\n\
        property float z\nelement face 0\nproperty list uchar int vertex_indices\nend_header\n0 0 0\n";
    assert!(!splat_cloud::is_splat_ply(mesh));
    assert!(!splat_cloud::is_splat_ply(b"solid stl"));
}

#[test]
fn a_splat_decodes_colour_opacity_size_and_rotation() {
    let turn = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let mut r = rec(Vec3::new(1.0, 2.0, 3.0));
    r.rgb = Vec3::new(0.8, 0.4, 0.1);
    r.alpha = 0.25;
    r.sigma = Vec3::new(0.01, 0.05, 0.02); // largest along local Y
    r.rot = turn;
    let cloud = splat_cloud::load(&ply(&[r], true), no_flip()).unwrap();
    let s = cloud.splats[0];
    assert!(cloud.has_sh);
    assert!(close(s.position, Vec3::new(1.0, 2.0, 3.0)));
    assert!(close(s.rgb, Vec3::new(0.8, 0.4, 0.1)));
    assert!((s.alpha - 0.25).abs() < 1e-5);
    assert!((s.max_scale - 0.05).abs() < 1e-6);
    // Local Y turned 90° about Z points along -X; second axis is local Z.
    assert!(
        close(s.axis_u, Vec3::new(-0.05, 0.0, 0.0)),
        "{:?}",
        s.axis_u
    );
    assert!(close(s.axis_v, Vec3::new(0.0, 0.0, 0.02)), "{:?}", s.axis_v);
    assert!((s.radius - 0.05).abs() < 1e-6);
    // Band 1, red channel: f_rest_0..2; green: f_rest_15..17.
    assert_eq!(&s.sh1[..6], &[0.0, 15.0, 30.0, 1.0, 16.0, 31.0]);
}

#[test]
fn colmap_axes_flip_to_y_up() {
    let cloud = splat_cloud::load(
        &ply(&[rec(Vec3::new(1.0, 2.0, 3.0))], true),
        LoadOptions::default(),
    )
    .unwrap();
    let s = cloud.splats[0];
    assert!(close(s.position, Vec3::new(1.0, -2.0, -3.0)));
    // The disc's axes turn with it: local X stays, local Y flips.
    assert!(close(s.axis_u, Vec3::new(0.03, 0.0, 0.0)));
    assert!(close(s.axis_v, Vec3::new(0.0, -0.02, 0.0)));
    // Band-1 y and z basis functions change sign, x stays.
    assert_eq!(
        &s.sh1[..9],
        &[-0.0, -15.0, -30.0, -1.0, -16.0, -31.0, 2.0, 17.0, 32.0]
    );
}

#[test]
fn subsampling_keeps_every_nth_and_grows_the_survivors() {
    let records: Vec<Rec> = (0..10)
        .map(|i| rec(Vec3::new(i as f32, 0.0, 0.0)))
        .collect();
    let options = LoadOptions {
        max_points: 3,
        ..no_flip()
    };
    let cloud = splat_cloud::load(&ply(&records, false), options).unwrap();
    assert_eq!((cloud.total_count, cloud.step), (10, 4));
    let kept: Vec<u32> = cloud.splats.iter().map(|s| s.index).collect();
    assert_eq!(kept, [0, 4, 8]);
    assert!((cloud.splats[0].axis_u.length() - 0.03 * 2.0).abs() < 1e-6);
}

#[test]
fn unsupported_files_say_why() {
    let ascii = b"ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\nend_header\n0\n";
    assert!(
        splat_cloud::load(ascii, no_flip())
            .unwrap_err()
            .contains("binary_little_endian")
    );
    let double =
        b"ply\nformat binary_little_endian 1.0\nelement vertex 1\nproperty double x\nend_header\n";
    assert!(
        splat_cloud::load(double, no_flip())
            .unwrap_err()
            .contains("double")
    );
    let mesh = b"ply\nformat binary_little_endian 1.0\nelement vertex 1\nproperty float x\n\
        property float y\nproperty float z\nend_header\n\0\0\0\0\0\0\0\0\0\0\0\0";
    assert!(
        splat_cloud::load(mesh, no_flip())
            .unwrap_err()
            .contains("missing 3DGS")
    );
    // A truncated body reads the whole records it has.
    let mut cut = ply(&[rec(Vec3::ZERO), rec(Vec3::ONE)], false);
    cut.truncate(cut.len() - 3);
    assert_eq!(splat_cloud::load(&cut, no_flip()).unwrap().splats.len(), 1);
}

#[test]
fn baking_writes_exactly_the_kept_records_byte_for_byte() {
    let records: Vec<Rec> = (0..5).map(|i| rec(Vec3::new(i as f32, 0.0, 0.0))).collect();
    let source = ply(&records, true);
    let baked = splat_cloud::write_records(&source, &[1, 3]).unwrap();
    let header = splat_cloud::read_header(&source).unwrap();
    let out_header = splat_cloud::read_header(&baked).unwrap();
    assert_eq!(out_header.properties, header.properties);
    assert_eq!(out_header.count, 2);
    let rb = header.record_bytes();
    let record = |bytes: &[u8], h: &splat_cloud::SplatHeader, i: usize| {
        bytes[h.data_offset + i * rb..h.data_offset + (i + 1) * rb].to_vec()
    };
    assert_eq!(record(&baked, &out_header, 0), record(&source, &header, 1));
    assert_eq!(record(&baked, &out_header, 1), record(&source, &header, 3));
    assert_eq!(baked.len(), out_header.data_offset + 2 * rb);
    assert!(splat_cloud::write_records(&source, &[9]).is_err());
}

#[test]
fn filters_hide_by_opacity_size_colour_and_crop() {
    let mut faint = rec(Vec3::ZERO);
    faint.alpha = 0.02;
    let mut big = rec(Vec3::new(0.5, 0.0, 0.0));
    big.sigma = Vec3::splat(2.0);
    let mut green = rec(Vec3::new(0.0, 0.5, 0.0));
    green.rgb = Vec3::new(0.1, 0.9, 0.1);
    let far = rec(Vec3::new(5.0, 0.0, 0.0));
    let plain = rec(Vec3::new(0.0, 0.0, 0.5));
    let cloud =
        splat_cloud::load(&ply(&[faint, big, green, far, plain], false), no_flip()).unwrap();
    let s = &cloud.splats;
    let shown = |f: SplatFilters| f.visible(s, None);

    assert_eq!(shown(SplatFilters::default()), [0, 1, 2, 3, 4]);
    assert_eq!(
        shown(SplatFilters {
            alpha_min: 0.05,
            ..Default::default()
        }),
        [1, 2, 3, 4]
    );
    assert_eq!(
        shown(SplatFilters {
            scale_max: 1.0,
            ..Default::default()
        }),
        [0, 2, 3, 4]
    );
    let key = SplatFilters {
        key_on: true,
        key_colour: Vec3::new(0.0, 1.0, 0.0),
        ..Default::default()
    };
    assert_eq!(shown(key), [0, 1, 3, 4]);
    assert_eq!(
        shown(SplatFilters {
            key_invert: true,
            ..key
        }),
        [2]
    );
    assert_eq!(
        shown(SplatFilters {
            saturation_min: 0.5,
            ..Default::default()
        }),
        [2]
    );
    let crop = SplatFilters {
        crop_on: true,
        ..Default::default()
    };
    assert_eq!(shown(crop), [0, 1, 2, 4]);
    assert_eq!(
        shown(SplatFilters {
            crop_invert: true,
            ..crop
        }),
        [3]
    );
    // The sphere is the largest one inside the box: radius 0.4 here.
    let sphere = SplatFilters {
        crop_shape: CropShape::Sphere,
        crop_min: Vec3::splat(-0.4),
        crop_max: Vec3::splat(0.4),
        ..crop
    };
    assert_eq!(shown(sphere), [0]);
}

#[test]
fn isolation_finds_floaters() {
    let mut records: Vec<Rec> = Vec::new();
    for x in 0..6 {
        for y in 0..6 {
            records.push(rec(Vec3::new(x as f32 * 0.05, y as f32 * 0.05, 0.0)));
        }
    }
    records.push(rec(Vec3::new(3.0, 3.0, 3.0)));
    let cloud = splat_cloud::load(&ply(&records, false), no_flip()).unwrap();
    let iso = splat_filter::isolation(&cloud.splats, 6);
    let floater = *iso.last().unwrap();
    assert!(iso[..36].iter().all(|d| *d < 0.1), "{iso:?}");
    assert!(floater > 0.2, "{floater}");
    let f = SplatFilters {
        isolation_max: 0.2,
        ..Default::default()
    };
    assert!(f.needs_isolation());
    assert_eq!(f.visible(&cloud.splats, Some(&iso)).len(), 36);
}

#[test]
fn splats_sort_far_to_near_and_cull_outside_the_view() {
    // Camera at +Z looking down -Z.
    let view = Mat4::look_at_rh(Vec3::new(0.0, 0.0, 10.0), Vec3::ZERO, Vec3::Y);
    let projection = Mat4::perspective_rh(1.0, 1.0, 0.1, 100.0);
    let positions = [
        Vec3::new(0.0, 0.0, 2.0),
        Vec3::new(0.0, 0.0, -5.0),
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(100.0, 0.0, 0.0), // far off to the side
        Vec3::new(0.0, 0.0, 20.0),  // behind the camera
    ];
    let radii = [0.01; 5];
    let all = [0, 1, 2, 3, 4];
    let order = splat_sort::back_to_front(
        &positions,
        &radii,
        &all,
        view,
        projection,
        SortCull::default(),
    );
    assert_eq!(order, [1, 2, 0]);
    let no_cull = SortCull {
        frustum: false,
        ..SortCull::default()
    };
    let order = splat_sort::back_to_front(&positions, &radii, &all, view, projection, no_cull);
    assert_eq!(order, [1, 2, 3, 0, 4]);
    // Tiny on screen: dropped once below three quarters of the minimum.
    let tiny = SortCull {
        min_pixels: 4.0,
        viewport_height: 100.0,
        ..SortCull::default()
    };
    assert!(splat_sort::back_to_front(&positions, &radii, &all, view, projection, tiny).is_empty());
    assert!(splat_sort::needs_resort(Vec3::Z, -Vec3::Z));
    assert!(!splat_sort::needs_resort(
        Vec3::Z,
        Vec3::new(0.0, 0.01, 1.0)
    ));
}

#[test]
fn a_proxy_deformation_moves_and_turns_the_splats() {
    let rest: Vec<Vec3> = (0..27)
        .map(|i| Vec3::new((i % 3) as f32, ((i / 3) % 3) as f32, (i / 9) as f32) * 0.1)
        .collect();
    let targets = vec![Vec3::new(0.1, 0.1, 0.1), Vec3::new(0.12, 0.08, 0.1)];
    let binding = splat_deform::bind(&rest, &targets, 6, 0.1);
    assert_eq!(binding.drivers.len(), 12);
    let sums: Vec<f32> = binding.weights.chunks(6).map(|w| w.iter().sum()).collect();
    assert!(sums.iter().all(|s| (s - 1.0).abs() < 1e-5), "{sums:?}");

    // A pure move: every splat moves the same, no rotation.
    let shift = Vec3::new(1.0, -2.0, 0.5);
    let moved: Vec<Vec3> = rest.iter().map(|p| *p + shift).collect();
    let mut turns = Vec::new();
    let out = splat_deform::apply(&binding, &rest, &moved, &targets, Some(&mut turns));
    assert!(out.iter().zip(&targets).all(|(o, t)| close(*o, *t + shift)));
    assert!(turns.iter().all(|q| q.angle_between(Quat::IDENTITY) < 1e-3));

    // A rigid turn about the cloud's centre: the splats turn with it.
    let turn = Quat::from_rotation_y(0.6);
    let centre = Vec3::splat(0.1);
    let turned: Vec<Vec3> = rest.iter().map(|p| centre + turn * (*p - centre)).collect();
    let out = splat_deform::apply(&binding, &rest, &turned, &targets, Some(&mut turns));
    assert!(close(out[0], centre));
    assert!(
        turns.iter().all(|q| q.angle_between(turn) < 1e-3),
        "{turns:?}"
    );
}
