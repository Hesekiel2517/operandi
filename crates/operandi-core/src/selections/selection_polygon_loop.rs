//! Polygon Loop (L) from any number of selected polygons (behaviour spec
//! from the maintainer's planner thread, 2026-11-28).
//!
//! - A quad has two directions: across its edges 0/2 and across 1/3 (in
//!   winding order). Two selected quads sharing an edge are linked in the
//!   direction of that edge, for each of them.
//! - A run is a maximal straight line of two or more selected quads, each
//!   entered by edge k and left by edge k + 2. A polygon can be in two runs,
//!   one per direction (where a row crosses a column).
//! - Every run extends to its full loop from both ends, passing through
//!   polygons that are already selected or reached by other runs. A walk
//!   stops at a non-quad (which it adds), at an open border or an edge
//!   shared by more than two polygons, or where it wraps back into its own
//!   walk.
//! - A selected quad in no run gets the one-polygon loop (SEL-LP-01, across
//!   its first and third edges); next to a selected non-quad it walks
//!   across the edge they share, as the two-seed walk always did.
//! - Solid blocks (polygons sitting in 2 x 2 squares of selected quads)
//!   would flood in both directions, so each block keeps one: the direction
//!   of the first consecutive pair of picks inside it, else the direction
//!   with the longer runs, else the 1/3 direction of its lowest-numbered
//!   polygon. A run in the other direction is dropped only when all its
//!   polygons lie in that block.
//!
//! Apart from blocks the result doesn't depend on pick order. The picks come
//! first in their order, then the polygons reached, in index order (Close
//! Loop and Next / Previous Loop read the seeds first).

use crate::Result;
use crate::selection::LoopIncidence;
use std::collections::{BTreeSet, HashMap, HashSet};

/// One selected polygon in a run: the polygon and its local direction
/// (0: across edges 0/2, 1: across edges 1/3).
type Cell = (usize, usize);

struct Run {
    cells: Vec<Cell>,
    /// Where the walk carries on at each end: the end polygon and the edge
    /// it leaves by. `None` when the run closes on itself.
    ends: Option<[(usize, usize); 2]>,
}

/// The loops through the selected polygons `picks` (in pick order).
pub(crate) fn polygon_loops(incidence: &LoopIncidence, picks: &[usize]) -> Result<Vec<usize>> {
    let faces = &incidence.faces;
    let mut seen = HashSet::new();
    let picks: Vec<usize> = picks.iter().copied().filter(|f| seen.insert(*f)).collect();
    if picks.is_empty() {
        return Err("Polygon Loop needs a selected polygon".into());
    }
    if picks.len() == 1 && faces[picks[0]].len() != 4 {
        return Err("Polygon Loop from one polygon needs a quad".into());
    }
    let selected: HashSet<usize> = picks.iter().copied().collect();
    let is_quad = |f: usize| faces[f].len() == 4;
    let selected_quad = |f: usize| selected.contains(&f) && is_quad(f);
    let slot = |face: usize, edge: usize| faces[face].iter().position(|&e| e == edge);
    // Selected quads in index order, so nothing below depends on pick order.
    let quads: BTreeSet<usize> = picks.iter().copied().filter(|&f| is_quad(f)).collect();

    // Runs.
    let mut in_run: HashSet<Cell> = HashSet::new();
    let mut runs: Vec<Run> = Vec::new();
    for &f in &quads {
        for d in 0..2 {
            if in_run.contains(&(f, d)) {
                continue;
            }
            let linked = [d, d + 2].iter().any(|&s| {
                incidence
                    .across(faces[f][s], f)
                    .is_some_and(|n| n != f && selected_quad(n))
            });
            if !linked {
                continue;
            }
            // Walk the selected quads straight on from `f`, one way.
            let mut members = HashSet::from([f]);
            let mut walk = |exit: usize| -> (Vec<Cell>, (usize, usize), bool) {
                let (mut face, mut exit) = (f, exit);
                let mut cells = Vec::new();
                loop {
                    match incidence.across(exit, face) {
                        Some(n) if selected_quad(n) => {
                            let Some(j) = slot(n, exit) else {
                                return (cells, (face, exit), false);
                            };
                            if !members.insert(n) {
                                return (cells, (face, exit), true);
                            }
                            cells.push((n, j % 2));
                            face = n;
                            exit = faces[n][(j + 2) % 4];
                        }
                        _ => return (cells, (face, exit), false),
                    }
                }
            };
            let (ahead, end_ahead, closed) = walk(faces[f][d + 2]);
            let mut cells = Vec::new();
            let ends = if closed {
                None
            } else {
                let (behind, end_behind, _) = walk(faces[f][d]);
                cells.extend(behind.into_iter().rev());
                Some([end_behind, end_ahead])
            };
            cells.push((f, d));
            cells.extend(ahead);
            in_run.extend(cells.iter().copied());
            runs.push(Run { cells, ends });
        }
    }

    // Solid blocks: the polygons of 2 x 2 squares, joined where squares
    // share a polygon.
    let selected_neighbours = |f: usize| -> Vec<usize> {
        let mut out: Vec<usize> = faces[f]
            .iter()
            .filter_map(|&e| incidence.across(e, f))
            .filter(|&n| n != f && selected_quad(n))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    };
    let mut parent: HashMap<usize, usize> = HashMap::new();
    fn root(parent: &mut HashMap<usize, usize>, f: usize) -> usize {
        let mut r = f;
        while let Some(&p) = parent.get(&r) {
            if p == r {
                break;
            }
            r = p;
        }
        parent.insert(f, r);
        r
    }
    for &a in &quads {
        for k in 0..4 {
            let b = incidence.across(faces[a][k], a);
            let c = incidence.across(faces[a][(k + 1) % 4], a);
            let (Some(b), Some(c)) = (b, c) else { continue };
            if b == c || b == a || c == a || !selected_quad(b) || !selected_quad(c) {
                continue;
            }
            let of_c = selected_neighbours(c);
            let Some(d) = selected_neighbours(b)
                .into_iter()
                .find(|&d| d != a && d != c && of_c.contains(&d))
            else {
                continue;
            };
            for f in [a, b, c, d] {
                parent.entry(f).or_insert(f);
            }
            let ra = root(&mut parent, a);
            for f in [b, c, d] {
                let rf = root(&mut parent, f);
                parent.insert(rf, ra);
            }
        }
    }
    let in_block: Vec<usize> = parent.keys().copied().collect();
    let block_of: HashMap<usize, usize> = in_block
        .iter()
        .map(|&f| (f, root(&mut parent, f)))
        .collect();
    let mut blocks: HashMap<usize, BTreeSet<usize>> = HashMap::new();
    for (&f, &b) in &block_of {
        blocks.entry(b).or_default().insert(f);
    }

    // Each block's kept direction, as a local direction per polygon.
    let mut kept: HashMap<usize, usize> = HashMap::new();
    for members in blocks.values() {
        let shared = |a: usize, b: usize| {
            faces[a]
                .iter()
                .position(|&e| incidence.across(e, a) == Some(b))
        };
        let from_picks = picks.windows(2).find_map(|w| {
            let (a, b) = (w[0], w[1]);
            (members.contains(&a) && members.contains(&b))
                .then(|| shared(a, b).map(|k| (a, k % 2)))
                .flatten()
        });
        let (reference, dir) = from_picks.unwrap_or((*members.first().unwrap(), 0));
        // Spread the reference direction over the block: straight across a
        // linking edge keeps the run's family, across a side edge the
        // parallel family.
        let mut local: HashMap<usize, usize> = HashMap::from([(reference, dir)]);
        let mut pending = vec![reference];
        while let Some(face) = pending.pop() {
            let d = local[&face];
            for (k, &e) in faces[face].iter().enumerate() {
                let Some(n) = incidence.across(e, face) else {
                    continue;
                };
                if !members.contains(&n) || local.contains_key(&n) {
                    continue;
                }
                let Some(j) = slot(n, e) else { continue };
                local.insert(n, if k % 2 == d { j % 2 } else { (j + 1) % 2 });
                pending.push(n);
            }
        }
        let flip = if from_picks.is_some() {
            0
        } else {
            // The family with the longer runs inside the block; a tie keeps
            // the reference polygon's 1/3 direction.
            let mut longest = [0usize; 2];
            for run in &runs {
                if run.cells.iter().all(|(f, _)| members.contains(f)) {
                    let (f, d) = run.cells[0];
                    let family = usize::from(local.get(&f) != Some(&d));
                    longest[family] = longest[family].max(run.cells.len());
                }
            }
            match longest[0].cmp(&longest[1]) {
                std::cmp::Ordering::Greater => 0,
                _ => 1,
            }
        };
        for (f, d) in local {
            kept.insert(f, d ^ flip);
        }
    }
    runs.retain(|run| {
        let (first, d) = run.cells[0];
        let Some(&block) = block_of.get(&first) else {
            return true;
        };
        let inside = run
            .cells
            .iter()
            .all(|(f, _)| block_of.get(f) == Some(&block));
        !inside || kept.get(&first) == Some(&d)
    });

    // Lone quads: a run of one.
    for &f in &quads {
        if in_run.contains(&(f, 0)) || in_run.contains(&(f, 1)) {
            continue;
        }
        let toward_ngon = (0..4).find(|&k| {
            incidence
                .across(faces[f][k], f)
                .is_some_and(|n| n != f && selected.contains(&n))
        });
        let d = toward_ngon.map_or(0, |k| k % 2);
        runs.push(Run {
            cells: vec![(f, d)],
            ends: Some([(f, faces[f][d]), (f, faces[f][d + 2])]),
        });
    }

    // Extend every run to its full loop.
    let mut reached: BTreeSet<usize> = BTreeSet::new();
    for run in &runs {
        let Some(ends) = run.ends else { continue };
        let mut visited: HashSet<usize> = run.cells.iter().map(|&(f, _)| f).collect();
        for (start, start_exit) in ends {
            let (mut face, mut exit) = (start, start_exit);
            while let Some(next) = incidence.across(exit, face) {
                if !visited.insert(next) {
                    break;
                }
                reached.insert(next);
                if !is_quad(next) {
                    break;
                }
                let Some(j) = slot(next, exit) else { break };
                face = next;
                exit = faces[next][(j + 2) % 4];
            }
        }
    }
    let mut result = picks;
    result.extend(reached.into_iter().filter(|f| !selected.contains(f)));
    Ok(result)
}
