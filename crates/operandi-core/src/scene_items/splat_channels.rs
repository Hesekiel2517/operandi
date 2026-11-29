//! `item.channel` table for Gaussian Splats items (splat_item.rs;
//! docs/COMMAND_REGISTRY.md, "How to add channels").
//!
//! The names are the ones Leonard Billeke's GSplatKit for Modo gives its
//! channels (`gsSizeScale`, `gsAlphaMin`...), so scripts written for that
//! kit carry over (provisional, GS-Q1). Every set is one
//! `Command::EditSplats` (one undo step).
use crate::channels::{Channel, ChannelType, ChannelValue, Result, Target};
use crate::splat_item::SplatItem;
use crate::{Command, Scene};

fn splats(scene: &Scene, target: Target) -> Option<&SplatItem> {
    match target {
        Target::Item(id) => scene.item(id)?.splats.as_deref(),
        _ => None,
    }
}

fn is_splats(scene: &Scene, target: Target) -> bool {
    splats(scene, target).is_some()
}

/// The command that sets `target`'s settings to `edit` of them.
fn edit(
    scene: &Scene,
    target: Target,
    edit: impl FnOnce(&mut SplatItem) -> Result<()>,
) -> Result<Command> {
    let Target::Item(item) = target else {
        return Err("Not a Gaussian Splats item".into());
    };
    let mut v = splats(scene, target)
        .ok_or("Not a Gaussian Splats item")?
        .clone();
    edit(&mut v)?;
    Ok(Command::EditSplats {
        item,
        splats: Box::new(v),
    })
}

fn float(v: ChannelValue) -> Result<f64> {
    match v {
        ChannelValue::Float(f) => Ok(f),
        ChannelValue::Int(i) => Ok(i as f64),
        _ => Err("Expected a number".into()),
    }
}

fn int(v: ChannelValue) -> Result<u32> {
    match v {
        ChannelValue::Int(i) => {
            u32::try_from(i).map_err(|_| "Expected a whole number 0 or more".into())
        }
        _ => Err("Expected a whole number".into()),
    }
}

fn boolean(v: ChannelValue) -> Result<bool> {
    match v {
        ChannelValue::Bool(b) => Ok(b),
        _ => Err("Expected true or false".into()),
    }
}

fn text(v: ChannelValue) -> Result<String> {
    match v {
        ChannelValue::Text(t) => Ok(t),
        _ => Err("Expected text".into()),
    }
}

fn colour(v: ChannelValue) -> Result<[f64; 3]> {
    match v {
        ChannelValue::Colour(c) => Ok(c),
        _ => Err("Expected r,g,b".into()),
    }
}

/// One channel per field: its name, type, field and how its value is
/// turned into and out of the field.
macro_rules! channel {
    ($name:literal, Float, $field:ident) => {
        Channel {
            name: $name,
            ty: ChannelType::Float,
            applies: is_splats,
            get: |s, t| splats(s, t).map(|v| ChannelValue::Float(v.$field)),
            set: |s, t, x| edit(s, t, |v| Ok(v.$field = float(x)?)),
        }
    };
    ($name:literal, Percent, $field:ident) => {
        Channel {
            name: $name,
            ty: ChannelType::Percent,
            applies: is_splats,
            get: |s, t| splats(s, t).map(|v| ChannelValue::Float(v.$field)),
            set: |s, t, x| edit(s, t, |v| Ok(v.$field = float(x)?)),
        }
    };
    ($name:literal, Int, $field:ident) => {
        Channel {
            name: $name,
            ty: ChannelType::Int,
            applies: is_splats,
            get: |s, t| splats(s, t).map(|v| ChannelValue::Int(i64::from(v.$field))),
            set: |s, t, x| edit(s, t, |v| Ok(v.$field = int(x)?)),
        }
    };
    ($name:literal, Bool, $field:ident) => {
        Channel {
            name: $name,
            ty: ChannelType::Bool,
            applies: is_splats,
            get: |s, t| splats(s, t).map(|v| ChannelValue::Bool(v.$field)),
            set: |s, t, x| edit(s, t, |v| Ok(v.$field = boolean(x)?)),
        }
    };
    ($name:literal, Text, $field:ident) => {
        Channel {
            name: $name,
            ty: ChannelType::Text,
            applies: is_splats,
            get: |s, t| splats(s, t).map(|v| ChannelValue::Text(v.$field.clone())),
            set: |s, t, x| edit(s, t, |v| Ok(v.$field = text(x)?.trim().to_owned())),
        }
    };
    ($name:literal, Colour, $field:ident) => {
        Channel {
            name: $name,
            ty: ChannelType::Colour,
            applies: is_splats,
            get: |s, t| splats(s, t).map(|v| ChannelValue::Colour(v.$field)),
            set: |s, t, x| edit(s, t, |v| Ok(v.$field = colour(x)?)),
        }
    };
}

/// One component of a crop corner.
macro_rules! crop_axis {
    ($name:literal, $field:ident, $k:literal) => {
        Channel {
            name: $name,
            ty: ChannelType::Float,
            applies: is_splats,
            get: |s, t| splats(s, t).map(|v| ChannelValue::Float(v.$field[$k])),
            set: |s, t, x| {
                edit(s, t, |v| {
                    v.$field[$k] = float(x)?;
                    Ok(())
                })
            },
        }
    };
}

/// A Gaussian Splats item's channels, in panel order.
pub(crate) static ITEM: &[Channel] = &[
    channel!("gsFile", Text, file),
    channel!("gsMaxPoints", Int, max_points),
    channel!("gsFlipAxes", Bool, flip_axes),
    channel!("gsSizeScale", Float, size),
    channel!("gsSoftness", Float, softness),
    channel!("gsOpacity", Percent, opacity),
    channel!("gsUseSH", Bool, use_sh),
    channel!("gsExposure", Float, exposure),
    channel!("gsGamma", Float, gamma),
    channel!("gsSaturation", Float, saturation),
    channel!("gsTint", Colour, tint),
    channel!("gsFrustumCull", Bool, frustum_cull),
    channel!("gsMinPixels", Float, min_pixels),
    channel!("gsSmoothPixels", Float, smooth_pixels),
    channel!("gsAlphaMin", Float, alpha_min),
    channel!("gsScaleMax", Float, scale_max),
    channel!("gsColorKey", Bool, key),
    channel!("gsKeyColor", Colour, key_color),
    channel!("gsKeyTolerance", Float, key_tolerance),
    channel!("gsKeyKeepOnly", Bool, key_keep_only),
    channel!("gsLumaMin", Float, luma_min),
    channel!("gsLumaMax", Float, luma_max),
    channel!("gsSatMin", Float, sat_min),
    channel!("gsSatMax", Float, sat_max),
    channel!("gsOutlierMax", Float, outlier_max),
    channel!("gsCrop", Bool, crop),
    channel!("gsCropSphere", Bool, crop_sphere),
    crop_axis!("gsCropMinX", crop_min, 0),
    crop_axis!("gsCropMinY", crop_min, 1),
    crop_axis!("gsCropMinZ", crop_min, 2),
    crop_axis!("gsCropMaxX", crop_max, 0),
    crop_axis!("gsCropMaxY", crop_max, 1),
    crop_axis!("gsCropMaxZ", crop_max, 2),
    channel!("gsCropInvert", Bool, crop_invert),
];
