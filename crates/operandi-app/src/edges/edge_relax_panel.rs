//! Edge Relax's Tool Properties (ME-T06, AL2-04).
use crate::tool_form::ToolForm;
use crate::tools::live_fields::dist;
use crate::*;

/// Edge Relax's fields.
pub(crate) fn edge_relax_form(f: &mut ToolForm<Parameters>) {
    f.field(dist("shift", "Offset", |p| p.shift, |p, v| p.shift = v))
        .note("Select a bevel's edges and one edge on either side.");
}
