//! Edge Relax's Tool Properties (ME-T06, AL2-04).
use crate::tool_form::ToolForm;
use crate::tools::live_fields::dist;
use crate::*;

/// Edge Relax's fields. `_p` is the live settings: the Tension and
/// Propagate fields (next change) grey out from them; passing it now keeps
/// that change out of `live_body`, a function on the size allowlist.
pub(crate) fn edge_relax_form(_p: &Parameters, f: &mut ToolForm<Parameters>) {
    f.field(dist("shift", "Offset", |p| p.shift, |p, v| p.shift = v))
        .note("Select a bevel's edges and one edge on either side.");
}
