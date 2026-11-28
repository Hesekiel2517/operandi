//! Which Render Outputs a kit renderer can make (renderer kits slice A,
//! docs/guide/src/kits/ors.md "Outputs").
//!
//! A kit renderer hands back the raw pictures Render Outputs are made
//! from, under the published names (`render_snapshot::OUTPUT_NAMES`). Each
//! name is one Cycles pass here, so the outputs are then made, processed
//! and saved exactly as for a Cycles render. An output that needs a
//! picture the renderer doesn't declare, or one no kit can give yet
//! (material values, Cryptomatte, Material Group coverage, unshadowed
//! light, light groups), is left out with a note.
use super::{Pass, output_passes, output_values};
use operandi_core::light_path_expressions::{self as lpe, Term};
use operandi_core::render_outputs::RenderOutput;
use operandi_core::shader_tree::OutputEffect;

/// The pass each published output name stands for (`combined` is the
/// picture itself, not a pass).
pub const PASS_NAMES: [(Pass, &str); 21] = [
    (Pass::Depth, "depth"),
    (Pass::Normal, "normal"),
    (Pass::Uv, "uv"),
    (Pass::DiffuseColor, "albedo"),
    (Pass::DiffuseDirect, "diffuse_direct"),
    (Pass::DiffuseIndirect, "diffuse_indirect"),
    (Pass::GlossyDirect, "glossy_direct"),
    (Pass::GlossyIndirect, "glossy_indirect"),
    (Pass::GlossyColor, "glossy_color"),
    (Pass::TransmissionDirect, "transmission_direct"),
    (Pass::TransmissionIndirect, "transmission_indirect"),
    (Pass::TransmissionColor, "transmission_color"),
    (Pass::Emission, "emission"),
    (Pass::Ao, "ao"),
    (Pass::Incidence, "incidence"),
    (Pass::ObjectCoordinates, "object_position"),
    (Pass::Segment, "segment"),
    (Pass::VolumeDirect, "volume_direct"),
    (Pass::VolumeIndirect, "volume_indirect"),
    (Pass::Background, "background"),
    (Pass::SampleCount, "sample_count"),
];

/// The published name of a pass.
pub fn pass_name(pass: Pass) -> Option<&'static str> {
    PASS_NAMES.iter().find(|(p, _)| *p == pass).map(|(_, n)| *n)
}

/// The pass a published name stands for.
pub fn name_pass(name: &str) -> Option<Pass> {
    PASS_NAMES.iter().find(|(_, n)| *n == name).map(|(p, _)| *p)
}

/// What a kit render makes of the scene's Render Outputs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// The outputs it renders, in the scene's order.
    pub outputs: Vec<RenderOutput>,
    /// The pictures to ask the helper for (`render.outputs`), `combined`
    /// first.
    pub names: Vec<String>,
    /// "<label> doesn't make: ..." when outputs were left out.
    pub notes: Vec<String>,
}

/// The passes `output` needs, if a kit renderer declaring `declared` can
/// give them all.
fn needs(output: &RenderOutput, declared: &[String]) -> Option<Vec<&'static str>> {
    let one = std::slice::from_ref(output);
    if !output_values(one).is_empty() || super::needs_unshadowed(one) {
        return None;
    }
    if output.effect == OutputEffect::Cryptomatte {
        return None;
    }
    if output.effect == OutputEffect::LightPathExpressions
        && lpe::recipe(&output.settings.lpe)
            .terms
            .iter()
            .any(|t| matches!(t, Term::Group(_)))
    {
        return None;
    }
    let mut names = Vec::new();
    for pass in output_passes(one) {
        let name = pass_name(pass)?;
        if !declared.iter().any(|d| d == name) {
            return None;
        }
        names.push(name);
    }
    Some(names)
}

/// The plan for `outputs` (the scene's enabled ones) with a renderer
/// named `label` that makes `declared`.
pub fn plan(outputs: &[RenderOutput], declared: &[String], label: &str) -> Plan {
    let mut plan = Plan {
        names: vec!["combined".into()],
        ..Default::default()
    };
    let mut skipped = Vec::new();
    for o in outputs {
        match needs(o, declared) {
            Some(names) => {
                for n in names {
                    if !plan.names.iter().any(|m| m == n) {
                        plan.names.push(n.into());
                    }
                }
                plan.outputs.push(o.clone());
            }
            None => skipped.push(o.effect.label().to_owned()),
        }
    }
    skipped.dedup();
    if !skipped.is_empty() {
        plan.notes
            .push(format!("{label} doesn't make: {}", skipped.join(", ")));
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use operandi_core::render_snapshot::OUTPUT_NAMES;

    #[test]
    fn every_published_name_but_combined_is_one_pass() {
        let mut names: Vec<&str> = PASS_NAMES.iter().map(|(_, n)| *n).collect();
        names.insert(0, "combined");
        assert_eq!(names, OUTPUT_NAMES);
        for (p, n) in PASS_NAMES {
            assert_eq!(name_pass(n), Some(p));
        }
    }

    fn output(effect: OutputEffect) -> RenderOutput {
        RenderOutput {
            id: 1,
            name: effect.layer_name().into(),
            effect,
            settings: Default::default(),
            in_group: false,
        }
    }

    #[test]
    fn outputs_the_renderer_cant_make_are_left_out_with_one_note() {
        let outputs = [
            output(OutputEffect::FinalColor),
            output(OutputEffect::Depth),
            output(OutputEffect::Cryptomatte),
            output(OutputEffect::DiffuseShadingTotal),
            output(OutputEffect::Alpha),
        ];
        let declared = vec!["combined".into(), "depth".into(), "normal".into()];
        let plan = plan(&outputs, &declared, "MoonRay");
        let kept: Vec<OutputEffect> = plan.outputs.iter().map(|o| o.effect).collect();
        assert_eq!(
            kept,
            [
                OutputEffect::FinalColor,
                OutputEffect::Depth,
                OutputEffect::Alpha
            ]
        );
        assert_eq!(plan.names, ["combined", "depth"]);
        assert_eq!(
            plan.notes,
            ["MoonRay doesn't make: Cryptomatte, Diffuse Shading (Total)"]
        );
    }
}
