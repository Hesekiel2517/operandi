// SPDX-FileCopyrightText: 2025-2026 Yoshiaki Tazaki
// SPDX-FileCopyrightText: 2026 Operandi contributors
//
// SPDX-License-Identifier: MPL-2.0
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.
//
// After Yoshiaki Tazaki's RandomFalloff kit
// (https://github.com/tazee/RandomFalloff, 25cc815): its sources, seed and
// bipolar range. Written fresh in Rust; none of the kit's Modo SDK code is
// used.

//! Random falloff (`falloff.random`, beyond Modo): a random weight per
//! element, per connected piece or per Part tag, drawn from Seed.
//!
//! * **Element**: each selected element of the selection's mode (all when
//!   none are selected) draws its own weight; a point shared by several
//!   edges or polygons takes the weight of the first one, in index order.
//!   Points mode, or Items mode, gives every point its own.
//! * **Island**: the selected polygons' connected pieces (every polygon's
//!   pieces when none are selected) each draw one weight.
//! * **Part**: polygons with the same Part tag share one weight.
//!
//! Weights run 0 to 1, or −1 to 1 with Bipolar. Points the source doesn't
//! cover weigh 0.
use crate::{Mesh, Mode, Selection};
use serde::{Deserialize, Serialize};

/// Where the random weights come from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RandomSource {
    #[default]
    Element,
    Island,
    Part,
}

impl RandomSource {
    pub const ALL: [Self; 3] = [Self::Element, Self::Island, Self::Part];
    pub fn label(self) -> &'static str {
        match self {
            Self::Element => "Element",
            Self::Island => "Selection Island",
            Self::Part => "Part Tag",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Element => "element",
            Self::Island => "island",
            Self::Part => "part",
        }
    }
    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|k| k.name().eq_ignore_ascii_case(s) || k.label().eq_ignore_ascii_case(s))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RandomFalloff {
    pub source: RandomSource,
    pub seed: u32,
    pub bipolar: bool,
}

impl Default for RandomFalloff {
    fn default() -> Self {
        // The kit's starting seed.
        Self {
            source: RandomSource::Element,
            seed: 1074,
            bipolar: false,
        }
    }
}

impl RandomFalloff {
    fn draw(self, salt: u64) -> f64 {
        let r = crate::vertex_map_texture::random01(((self.seed as u64) << 32) ^ salt);
        if self.bipolar { r * 2.0 - 1.0 } else { r }
    }
}

fn hash_text(s: &str) -> u64 {
    // FNV-1a: stable across runs and platforms.
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Every point's weight on `mesh` with its own `selection`.
pub fn random_weights(mesh: &Mesh, selection: &Selection, f: RandomFalloff) -> Vec<f64> {
    let n = mesh.vertices.len();
    let mut weights = vec![0.0; n];
    let mut set = vec![false; n];
    let mut put = |v: u32, w: f64, weights: &mut Vec<f64>| {
        if let Some(s) = set.get_mut(v as usize)
            && !*s
        {
            *s = true;
            weights[v as usize] = w;
        }
    };
    let chosen_faces: Vec<usize> = if selection.mode == Mode::Polygon && !selection.faces.is_empty()
    {
        let mut f: Vec<usize> = selection.faces.iter().map(|&f| f as usize).collect();
        f.sort_unstable();
        f.dedup();
        f.retain(|&i| i < mesh.faces.len());
        f
    } else {
        (0..mesh.faces.len()).collect()
    };
    match f.source {
        RandomSource::Element => match selection.mode {
            Mode::Edge => {
                let mut edges = if selection.edges.is_empty() {
                    mesh.edges()
                } else {
                    selection
                        .edges
                        .iter()
                        .map(|&(a, b)| (a.min(b), a.max(b)))
                        .collect()
                };
                edges.sort_unstable();
                edges.dedup();
                for (a, b) in edges {
                    let w = f.draw(((a as u64) << 32) | b as u64);
                    put(a, w, &mut weights);
                    put(b, w, &mut weights);
                }
            }
            Mode::Polygon => {
                for &face in &chosen_faces {
                    let w = f.draw(face as u64);
                    for &v in &mesh.faces[face].vertices {
                        put(v, w, &mut weights);
                    }
                }
            }
            Mode::Vertex if !selection.vertices.is_empty() => {
                for &v in &selection.vertices {
                    put(v, f.draw(v as u64), &mut weights);
                }
            }
            _ => {
                for v in 0..n as u32 {
                    put(v, f.draw(v as u64), &mut weights);
                }
            }
        },
        RandomSource::Island => {
            // Pieces of the chosen polygons, joined through shared points.
            let mut parent: Vec<usize> = (0..chosen_faces.len()).collect();
            fn root(p: &mut [usize], mut x: usize) -> usize {
                while p[x] != x {
                    p[x] = p[p[x]];
                    x = p[x];
                }
                x
            }
            let mut owner = vec![usize::MAX; n];
            for (i, &face) in chosen_faces.iter().enumerate() {
                for &v in &mesh.faces[face].vertices {
                    match owner.get(v as usize).copied() {
                        Some(usize::MAX) => owner[v as usize] = i,
                        Some(o) => {
                            let (a, b) = (root(&mut parent, o), root(&mut parent, i));
                            parent[b] = a;
                        }
                        None => {}
                    }
                }
            }
            for (i, &face) in chosen_faces.iter().enumerate() {
                let r = root(&mut parent, i);
                // Salted by the piece's first polygon, so it's stable.
                let w = f.draw(chosen_faces[r] as u64);
                for &v in &mesh.faces[face].vertices {
                    put(v, w, &mut weights);
                }
            }
        }
        RandomSource::Part => {
            for &face in &chosen_faces {
                let part = mesh.faces[face].part.as_deref().unwrap_or("");
                let w = f.draw(hash_text(part));
                for &v in &mesh.faces[face].vertices {
                    put(v, w, &mut weights);
                }
            }
        }
    }
    weights
}
