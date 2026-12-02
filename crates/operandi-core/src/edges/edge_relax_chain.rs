//! Edge Relax on a plain edge selection (spec add-loop-options v1.1,
//! AL2-04; provisional, ER-Q01).
//!
//! When the selected edges aren't a bevel strip, each selected open chain
//! p0..pn-1 (three or more edges) is relaxed into a smooth curve:
//! - p0 and pn-1 never move; Offset slides p1 and pn-2 outward along the
//!   end edges (p0→p1 and pn-2→pn-1), inward when negative.
//! - p2..pn-3 are always recomputed, onto a cubic Hermite curve from p1 to
//!   pn-2 whose end tangents follow the end edges, each the chord's length
//!   (times Tension, 100 % for now).
//! - Each point keeps its place along the chord: its projection onto
//!   p1→pn-2, as a fraction, is its curve parameter.
//!
//! A chain whose end edges both run along the chord goes back onto a
//! straight line; equal end angles give a near-circular bulge. Closed
//! loops are relaxed by `edge_relax_loop` (an approved deviation, ER-Q02);
//! branching selections are refused.
use crate::{Mesh, Result};
use glam::DVec3;
use std::collections::{BTreeMap, BTreeSet};

/// Tension until the tool has a Tension field (1.0 = 100 %, the default).
const TENSION: f64 = 1.0;
/// Shortest end edge or chord (mesh units) the relax can work with.
const MIN_LENGTH: f64 = 1e-12;

/// Relax every chain and closed loop in `chosen` (edge keys) by `offset`.
pub(crate) fn relax_chains(
    mesh: &Mesh,
    chosen: &BTreeSet<(u32, u32)>,
    offset: f64,
) -> Result<Mesh> {
    let mut out = mesh.clone();
    let (chains, loops) = chains_and_loops(chosen)?;
    for chain in chains {
        relax_chain(mesh, &mut out, &chain, offset)?;
    }
    for ring in loops {
        super::edge_relax_loop::relax_loop(mesh, &mut out, &ring)?;
    }
    out.validate()
        .map_err(|e| format!("Edge Relax produced an invalid mesh ({e}); nothing changed"))?;
    Ok(out)
}

/// Open chains and closed loops of points, each in order round it.
type ChainsAndLoops = (Vec<Vec<u32>>, Vec<Vec<u32>>);

/// The selected edges as open chains of points (end to end) and closed
/// loops (round once, the start not repeated).
fn chains_and_loops(chosen: &BTreeSet<(u32, u32)>) -> Result<ChainsAndLoops> {
    let mut next: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &(a, b) in chosen {
        next.entry(a).or_default().push(b);
        next.entry(b).or_default().push(a);
    }
    if next.values().any(|n| n.len() > 2) {
        return Err("Edge Relax needs chains of edges that don't branch".into());
    }
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    let mut chains = Vec::new();
    for (&start, around) in &next {
        if around.len() != 1 || seen.contains(&start) {
            continue;
        }
        let mut chain = vec![start];
        let mut prev = None;
        while let Some(&w) = next[chain.last().unwrap()]
            .iter()
            .find(|&&w| Some(w) != prev)
        {
            prev = chain.last().copied();
            chain.push(w);
        }
        seen.extend(chain.iter().copied());
        chains.push(chain);
    }
    if chains.iter().any(|c| c.len() < 4) {
        return Err("Edge Relax needs three or more connected edges".into());
    }
    // Every point left over is on a closed loop (two selected edges each).
    let mut loops = Vec::new();
    for &start in next.keys() {
        if seen.contains(&start) {
            continue;
        }
        let mut ring = vec![start];
        let mut prev = None;
        while let Some(&w) = next[ring.last().unwrap()]
            .iter()
            .find(|&&w| Some(w) != prev && w != start)
        {
            prev = ring.last().copied();
            ring.push(w);
        }
        seen.extend(ring.iter().copied());
        loops.push(ring);
    }
    if loops.iter().any(|r| r.len() < 4) {
        return Err("Edge Relax needs four or more edges in a closed loop".into());
    }
    Ok((chains, loops))
}

/// Cubic Hermite point at `t` from `a` (tangent `m0`) to `b` (tangent `m1`).
pub(super) fn hermite(a: DVec3, m0: DVec3, b: DVec3, m1: DVec3, t: f64) -> DVec3 {
    let (t2, t3) = (t * t, t * t * t);
    a * (2. * t3 - 3. * t2 + 1.)
        + m0 * (t3 - 2. * t2 + t)
        + b * (-2. * t3 + 3. * t2)
        + m1 * (t3 - t2)
}

/// Relax one open chain (four or more points) of `mesh` into `out`.
fn relax_chain(mesh: &Mesh, out: &mut Mesh, chain: &[u32], offset: f64) -> Result<()> {
    let n = chain.len();
    let p = |i: usize| mesh.vertices[chain[i] as usize];
    let (in_edge, out_edge) = (p(1) - p(0), p(n - 1) - p(n - 2));
    if in_edge.length() < MIN_LENGTH || out_edge.length() < MIN_LENGTH {
        return Err("Edge Relax: a chain ends in an edge with no length".into());
    }
    if offset >= in_edge.length() || offset >= out_edge.length() {
        return Err("Edge Relax Offset reaches the end of the chain".into());
    }
    let (d0, d1) = (in_edge.normalize(), out_edge.normalize());
    let axis = p(n - 2) - p(1);
    let span = axis.length_squared();
    if span < MIN_LENGTH * MIN_LENGTH {
        return Err("Edge Relax: the chain's inner ends meet".into());
    }
    let (a, b) = (p(1) - d0 * offset, p(n - 2) + d1 * offset);
    if (b - a).dot(axis) <= 0. {
        return Err("Edge Relax Offset closes the chain".into());
    }
    let chord = (b - a).length() * TENSION;
    let (m0, m1) = (d0 * chord, d1 * chord);
    out.vertices[chain[1] as usize] = a;
    out.vertices[chain[n - 2] as usize] = b;
    for (k, &v) in chain.iter().enumerate().take(n - 2).skip(2) {
        let t = (p(k) - p(1)).dot(axis) / span;
        out.vertices[v as usize] = hermite(a, m0, b, m1, t);
    }
    Ok(())
}
