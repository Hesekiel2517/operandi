//! Edge Slide's own rows in the tool panel (slide fixes spec SL-04/SL-05):
//! Mode with Linear's Direction and Use Handle Vector, and Duplicate with
//! its Segments. The rows Edge Slide shares with Vertex Slide are in
//! `live_fields::slide_extras`.
use crate::form::Unit;
use crate::tool_form::{self as tf, ToolForm};
use crate::tools::live_fields::{check, pick, whole};
use crate::*;

type Form = ToolForm<Parameters>;

/// Mode, Direction X/Y/Z and Use Handle Vector.
pub(crate) fn edge_slide_mode_rows(p: &Parameters, f: &mut Form) {
    let linear = p.slide_extras.linear;
    f.field(
        pick(
            "slide_mode",
            "Mode",
            &[(false, "Radial"), (true, "Linear")],
            |p| p.slide_extras.linear,
            |p, on| p.slide_extras.linear = on,
        )
        .tip("Radial slides toward the side nearer the mesh's centre; Linear uses Direction to pick the side"),
    );
    let direction = tf::vector(
        "slide_direction",
        "Direction",
        Unit::Distance,
        |p: &Parameters| p.slide_extras.direction,
        |p, axis, v| {
            p.slide_extras.direction[axis] = v;
            Ok(())
        },
    );
    f.fields_from(
        direction
            .into_iter()
            .map(|x| x.enabled_if(linear, "Set Mode to Linear first"))
            .collect(),
    );
    f.field(
        check(
            "slide_use_handle_vector",
            "Use Handle Vector",
            |p| p.slide_extras.use_handle_vector,
            |p, on| p.slide_extras.use_handle_vector = on,
        )
        .enabled_if(linear, "Set Mode to Linear first")
        .tip("Kept with the tool's settings; it doesn't change the slide yet"),
    );
    if linear && p.slide_extras.direction == glam::DVec3::ZERO {
        f.note("Type a Direction: Linear slides nothing until it has one.");
    }
}

/// Duplicate and Segments.
pub(crate) fn edge_slide_duplicate_rows(p: &Parameters, f: &mut Form) {
    f.field(
        check(
            "slide_duplicate",
            "Duplicate",
            |p| p.slide_extras.duplicate,
            |p, on| p.slide_extras.duplicate = on,
        )
        .tip("Leave the edges where they are and slide a new copy, joined by new polygons"),
    )
    .field(
        whole(
            "slide_segments",
            "Segments",
            (0., f64::from(operandi_core::edge_slide::MAX_SEGMENTS)),
            "Segments must be a whole number from 0 to 256",
            |p| f64::from(p.slide_extras.segments),
            |p, n| p.slide_extras.segments = n,
        )
        .enabled_if(p.slide_extras.duplicate, "Turn on Duplicate first")
        .tip("Extra rows of polygons between the edges and the copy"),
    );
}
