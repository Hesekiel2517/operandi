//! Geodesic distance by the heat method (Crane, Weischedel and Wardetzky,
//! "Geodesics in Heat", ACM TOG 32(5), 2013), written from the paper.
//! Taz' heat_weight kit (https://github.com/tazee/heat_weight) brought the
//! idea and the tool's options; its CGAL code is not used.
//!
//! 1. Polygons are fanned into triangles; the cotangent Laplacian `L` and
//!    the lumped mass `M` (a third of each triangle's area per corner) are
//!    built from them.
//! 2. Heat flows from the sources for one step `t = h²` (`h` the mean edge
//!    length): `(M + t·L) u = δ`.
//! 3. Each triangle's heat gradient, normalised and turned round, is the
//!    direction distance grows in; its divergence is solved back into a
//!    distance: `L φ = −∇·X`.
//! 4. Each connected piece is shifted so its nearest point is 0.
//!
//! Only pieces that hold a source get distances; other points get none,
//! like the edge-path distance. Polylines and points without polygons are
//! not part of the surface.
use crate::{Mesh, Result};
use faer::linalg::solvers::Solve;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Side};
use glam::DVec3;

/// Heat-method distance from `sources` to every point on a polygon piece
/// that holds a source.
pub fn heat_distances(mesh: &Mesh, sources: &[u32]) -> Result<Vec<Option<f64>>> {
    let n = mesh.vertices.len();
    let mut out = vec![None; n];
    if sources.iter().any(|&s| s as usize >= n) {
        return Err("A start point no longer exists".into());
    }
    // Triangles (fans) of every polygon with area.
    let mut triangles: Vec<[usize; 3]> = Vec::new();
    for (f, face) in mesh.faces.iter().enumerate() {
        let ring = &face.vertices;
        if ring.len() < 3 || mesh.is_polyline(f) {
            continue;
        }
        for k in 1..ring.len() - 1 {
            let t = [ring[0] as usize, ring[k] as usize, ring[k + 1] as usize];
            let (a, b, c) = (
                mesh.vertices[t[0]],
                mesh.vertices[t[1]],
                mesh.vertices[t[2]],
            );
            if (b - a).cross(c - a).length() > 1e-14 {
                triangles.push(t);
            }
        }
    }
    // Pieces (union-find over triangle corners) that hold a source.
    let mut parent: Vec<usize> = (0..n).collect();
    fn root(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    let mut on_surface = vec![false; n];
    for t in &triangles {
        for &v in t {
            on_surface[v] = true;
        }
        let r0 = root(&mut parent, t[0]);
        for &v in &t[1..] {
            let r = root(&mut parent, v);
            parent[r] = r0;
        }
    }
    let mut lit = vec![false; n];
    for &s in sources {
        if on_surface[s as usize] {
            let r = root(&mut parent, s as usize);
            lit[r] = true;
        }
    }
    // Unknowns: the points of lit pieces.
    let mut index = vec![usize::MAX; n];
    let mut points = Vec::new();
    for v in 0..n {
        if on_surface[v] && lit[root(&mut parent, v)] {
            index[v] = points.len();
            points.push(v);
        }
    }
    if points.is_empty() {
        return Ok(out);
    }
    let triangles: Vec<[usize; 3]> = triangles
        .into_iter()
        .filter(|t| index[t[0]] != usize::MAX)
        .map(|t| t.map(|v| index[v]))
        .collect();
    let m = points.len();
    let p = |i: usize| mesh.vertices[points[i]];
    // Cotangent weights, lumped mass and mean edge length.
    let mut laplace: Vec<Triplet<usize, usize, f64>> = Vec::with_capacity(triangles.len() * 12);
    let mut mass = vec![0.0; m];
    let (mut edge_sum, mut edge_count) = (0.0, 0usize);
    let cot = |a: DVec3, b: DVec3| {
        let s = a.cross(b).length();
        if s < 1e-300 { 0.0 } else { a.dot(b) / s }
    };
    for t in &triangles {
        let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
        let area = 0.5 * (b - a).cross(c - a).length();
        for &v in t {
            mass[v] += area / 3.0;
        }
        // The angle at each corner weights the opposite edge.
        for k in 0..3 {
            let (i, j, o) = (t[(k + 1) % 3], t[(k + 2) % 3], t[k]);
            let w = 0.5 * cot(p(i) - p(o), p(j) - p(o));
            laplace.push(Triplet::new(i, j, -w));
            laplace.push(Triplet::new(j, i, -w));
            laplace.push(Triplet::new(i, i, w));
            laplace.push(Triplet::new(j, j, w));
            edge_sum += (p(i) - p(j)).length();
            edge_count += 1;
        }
    }
    let h = edge_sum / edge_count.max(1) as f64;
    let step = h * h;
    let build = |extra: &dyn Fn(usize) -> f64, scale: f64| {
        let mut entries: Vec<Triplet<usize, usize, f64>> = laplace
            .iter()
            .map(|e| Triplet::new(e.row, e.col, e.val * scale))
            .collect();
        entries.extend((0..m).map(|i| Triplet::new(i, i, extra(i))));
        SparseColMat::<usize, f64>::try_new_from_triplets(m, m, &entries)
            .map_err(|_| "Heat method: couldn't build its matrix".to_string())
    };
    let solve = |matrix: &SparseColMat<usize, f64>, rhs: Vec<f64>| -> Result<Vec<f64>> {
        let mut b = Mat::<f64>::zeros(m, 1);
        for (i, v) in rhs.into_iter().enumerate() {
            b[(i, 0)] = v;
        }
        let llt = matrix
            .sp_cholesky(Side::Lower)
            .map_err(|_| "Heat method: the surface is too degenerate to solve")?;
        llt.solve_in_place(b.as_mut());
        let x: Vec<f64> = (0..m).map(|i| b[(i, 0)]).collect();
        if x.iter().all(|v| v.is_finite()) {
            Ok(x)
        } else {
            Err("Heat method: the solve didn't converge".into())
        }
    };
    // 1. Heat flow.
    let mut delta = vec![0.0; m];
    for &s in sources {
        let i = index[s as usize];
        if i != usize::MAX {
            delta[i] = 1.0;
        }
    }
    let heat = solve(&build(&|i| mass[i], step)?, delta)?;
    // 2. Normalised gradient field and its divergence.
    let mut divergence = vec![0.0; m];
    for t in &triangles {
        let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
        let normal = (b - a).cross(c - a);
        let double_area = normal.length();
        let normal = normal / double_area;
        let corner = [a, b, c];
        let mut grad = DVec3::ZERO;
        for k in 0..3 {
            let opposite = corner[(k + 2) % 3] - corner[(k + 1) % 3];
            grad += normal.cross(opposite) * heat[t[k]];
        }
        let grad = grad / double_area;
        let Some(x) = (-grad).try_normalize() else {
            continue;
        };
        for k in 0..3 {
            let (pi, pj, pk) = (corner[k], corner[(k + 1) % 3], corner[(k + 2) % 3]);
            let (e1, e2) = (pj - pi, pk - pi);
            // cot of the angle opposite each edge.
            let cot1 = cot(pi - pk, pj - pk);
            let cot2 = cot(pi - pj, pk - pj);
            divergence[t[k]] += 0.5 * (cot1 * e1.dot(x) + cot2 * e2.dot(x));
        }
    }
    // 3. Poisson solve; a whisper of mass pins the free constant.
    let total_mass: f64 = mass.iter().sum();
    let pin = 1e-9 * total_mass.max(1e-300) / m as f64 / step.max(1e-300);
    let rhs: Vec<f64> = divergence.iter().map(|d| -d).collect();
    let phi = solve(&build(&|i| pin * mass[i].max(1e-300), 1.0)?, rhs)?;
    // 4. Each piece starts at 0.
    let mut low: std::collections::HashMap<usize, f64> = std::collections::HashMap::new();
    for (i, &v) in points.iter().enumerate() {
        let r = root(&mut parent, v);
        let e = low.entry(r).or_insert(f64::INFINITY);
        *e = e.min(phi[i]);
    }
    for (i, &v) in points.iter().enumerate() {
        let r = root(&mut parent, v);
        out[v] = Some((phi[i] - low[&r]).max(0.0));
    }
    Ok(out)
}
