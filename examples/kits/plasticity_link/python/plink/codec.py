#!/usr/bin/python
# ================================
# plasticity_link — binary protocol codec
# --------------------------------
# modo python
# Decodes the Plasticity websocket binary protocol.
# NOTE: numpy is NOT available in stock Modo Python, therefore
#       everything here uses struct / array from the stdlib.
# ================================

import sys
from array import array
from enum import Enum

_LITTLE = (sys.byteorder == "little")


class MessageType(Enum):
    TRANSACTION_1 = 0
    ADD_1 = 1
    UPDATE_1 = 2
    DELETE_1 = 3
    MOVE_1 = 4
    ATTRIBUTE_1 = 5

    NEW_VERSION_1 = 10
    NEW_FILE_1 = 11

    LIST_ALL_1 = 20
    LIST_SOME_1 = 21
    LIST_VISIBLE_1 = 22
    SUBSCRIBE_ALL_1 = 23
    SUBSCRIBE_SOME_1 = 24
    UNSUBSCRIBE_ALL_1 = 25
    REFACET_SOME_1 = 26

    PUT_SOME_1 = 31

    HANDSHAKE_1 = 100


class ObjectType(Enum):
    SOLID = 0
    SHEET = 1
    WIRE = 2
    GROUP = 5
    EMPTY = 6


class FacetShapeType(Enum):
    ANY = 20500
    CUT = 20501
    CONVEX = 20502


# ------------------------------------------------------------------
# low level readers
# ------------------------------------------------------------------

def read_u32(view, offset):
    return int.from_bytes(view[offset:offset + 4], "little"), offset + 4


def read_i32(view, offset):
    return int.from_bytes(view[offset:offset + 4], "little", signed=True), offset + 4


def read_string(view, offset):
    """Length-prefixed UTF-8 string, padded to 4-byte alignment."""
    length, offset = read_u32(view, offset)
    text = view[offset:offset + length].tobytes().decode("utf-8")
    offset += length
    offset += (4 - (length % 4)) % 4
    return text, offset


def read_f32_array(view, offset, count):
    a = array("f")
    a.frombytes(view[offset:offset + count * 4].tobytes())
    if not _LITTLE:
        a.byteswap()
    return a, offset + count * 4


def read_i32_array(view, offset, count):
    a = array("i")
    a.frombytes(view[offset:offset + count * 4].tobytes())
    if not _LITTLE:
        a.byteswap()
    return a, offset + count * 4


# ------------------------------------------------------------------
# object decoding (ADD / UPDATE payloads)
# ------------------------------------------------------------------

def decode_objects(view, offset):
    num_objects, offset = read_u32(view, offset)
    objects = []
    for _ in range(num_objects):
        obj, offset = decode_object_data(view, offset)
        objects.append(obj)
    return objects


def decode_object_data(view, offset):
    object_type, offset = read_u32(view, offset)
    object_id, offset = read_u32(view, offset)
    version_id, offset = read_u32(view, offset)
    parent_id, offset = read_i32(view, offset)
    material_id, offset = read_i32(view, offset)
    flags, offset = read_u32(view, offset)
    name, offset = read_string(view, offset)

    vertices = None
    faces = None
    normals = None
    groups = None
    face_ids = None

    if object_type in (ObjectType.SOLID.value, ObjectType.SHEET.value):
        num_vertices, offset = read_u32(view, offset)
        vertices, offset = read_f32_array(view, offset, num_vertices * 3)

        num_faces, offset = read_u32(view, offset)
        faces, offset = read_i32_array(view, offset, num_faces * 3)

        num_normals, offset = read_u32(view, offset)
        normals, offset = read_f32_array(view, offset, num_normals * 3)

        num_groups, offset = read_u32(view, offset)
        groups, offset = read_i32_array(view, offset, num_groups)
        groups = groups.tolist()

        num_face_ids, offset = read_u32(view, offset)
        face_ids, offset = read_i32_array(view, offset, num_face_ids)
        face_ids = face_ids.tolist()

    return {
        "type": object_type,
        "id": object_id,
        "version": version_id,
        "parent_id": parent_id,
        "material_id": material_id,
        "flags": flags,
        "name": name,
        "vertices": vertices,
        "faces": faces,
        "normals": normals,
        "groups": groups,
        "face_ids": face_ids,
    }, offset


# ------------------------------------------------------------------
# refacet item decoding
# ------------------------------------------------------------------

def decode_refacet_item(view, offset):
    plasticity_id, offset = read_u32(view, offset)
    version, offset = read_u32(view, offset)

    num_face_facets, offset = read_u32(view, offset)
    face, offset = read_i32_array(view, offset, num_face_facets)

    num_positions, offset = read_u32(view, offset)
    position, offset = read_f32_array(view, offset, num_positions)

    num_index, offset = read_u32(view, offset)
    index, offset = read_i32_array(view, offset, num_index)

    num_normals, offset = read_u32(view, offset)
    normal, offset = read_f32_array(view, offset, num_normals)

    num_groups, offset = read_u32(view, offset)
    group, offset = read_i32_array(view, offset, num_groups)

    num_face_ids, offset = read_u32(view, offset)
    face_id, offset = read_i32_array(view, offset, num_face_ids)

    return {
        "plasticity_id": plasticity_id,
        "version": version,
        "faces": face,          # per-loop face index (marks ngon boundaries)
        "positions": position,  # flat float list (may contain duplicates)
        "indices": index,       # per-loop vertex index
        "normals": normal,
        "groups": group.tolist(),
        "face_ids": face_id.tolist(),
    }, offset


# ------------------------------------------------------------------
# ngon reconstruction (port of sanitize_deduped_polygons, numpy-free)
# ------------------------------------------------------------------

def build_ngon_polygons(positions, indices, faces):
    """Deduplicate vertex positions and rebuild polygon loops.

    Plasticity sends duplicated vertex positions per face; Modo (like
    Blender) wants shared vertices. Returns:
        unique_positions : list[(x, y, z)]
        polygons         : list[list[int]]  (indices into unique_positions)
        poly_loop_starts : list[int]        (original loop_start per kept poly,
                                             needed for face-group mapping)
        poly_orig_loops  : list[list[int]]  (original loop index per kept
                                             corner — needed to look up
                                             per-corner vertex normals)
    Degenerate corners (duplicate vertex within one polygon) are removed;
    polygons with fewer than 3 remaining corners are dropped.
    """
    # --- loop_start / loop_total from the faces array -------------
    n_loops = len(indices)
    if len(faces) == 0:
        loop_starts = list(range(0, n_loops, 3))
        loop_totals = [3] * (n_loops // 3)
    else:
        loop_starts = [0]
        for i in range(1, len(faces)):
            if faces[i] != faces[i - 1]:
                loop_starts.append(i)
        loop_totals = []
        for i, start in enumerate(loop_starts):
            end = loop_starts[i + 1] if i + 1 < len(loop_starts) else len(faces)
            loop_totals.append(end - start)

    # --- position dedup --------------------------------------------
    unique_positions = []
    seen_pos = {}
    remap = [0] * (len(positions) // 3)
    for v in range(len(positions) // 3):
        key = (positions[v * 3], positions[v * 3 + 1], positions[v * 3 + 2])
        idx = seen_pos.get(key)
        if idx is None:
            idx = len(unique_positions)
            seen_pos[key] = idx
            unique_positions.append(key)
        remap[v] = idx

    # --- rebuild polygons, drop degenerate corners ------------------
    polygons = []
    poly_loop_starts = []
    poly_orig_loops = []
    for start, total in zip(loop_starts, loop_totals):
        corner_ids = []
        corner_loops = []
        seen = set()
        for li in range(start, start + total):
            new_idx = remap[indices[li]]
            if new_idx in seen:
                continue
            seen.add(new_idx)
            corner_ids.append(new_idx)
            corner_loops.append(li)
        if len(corner_ids) < 3:
            continue
        polygons.append(corner_ids)
        poly_loop_starts.append(start)
        poly_orig_loops.append(corner_loops)

    return unique_positions, polygons, poly_loop_starts, poly_orig_loops


def face_group_ranges(groups, face_ids, poly_loop_starts, loops_per_poly=None):
    """Map Plasticity face groups (loop ranges) onto polygon index ranges.

    groups   : flat list [loop_start0, loop_count0, loop_start1, ...]
    face_ids : one Plasticity face id per group
    poly_loop_starts : original loop_start of each imported polygon, in order

    Returns list of [first_poly_index, poly_count, face_id].
    """
    if not groups or not face_ids:
        return []

    ranges = []
    group_idx = 0
    group_start = groups[0]
    group_count = groups[1]
    current_first = 0
    current_count = 0

    for poly_index, loop_start in enumerate(poly_loop_starts):
        while (group_idx + 1 < len(face_ids)
               and loop_start >= group_start + group_count):
            if current_count:
                ranges.append([current_first, current_count,
                               int(face_ids[group_idx])])
            group_idx += 1
            group_start = groups[group_idx * 2]
            group_count = groups[group_idx * 2 + 1]
            current_first = poly_index
            current_count = 0
        current_count += 1

    if current_count:
        ranges.append([current_first, current_count, int(face_ids[group_idx])])
    return ranges

# ------------------------------------------------------------------
# hard edge detection (normal comparison at shared edge endpoints)
# ------------------------------------------------------------------

def build_edge_adjacency(polygons):
    """ONE pass over all polygons: edge_key -> list of
    (poly_index, corner_index). Shared by both hard-edge criteria —
    previously each built its own adjacency (2x the cost)."""
    adjacency = {}
    for pi, poly in enumerate(polygons):
        n = len(poly)
        for c in range(n):
            a = poly[c]
            b = poly[(c + 1) % n]
            key = (a, b) if a < b else (b, a)
            adjacency.setdefault(key, []).append((pi, c))
    return adjacency


def compute_hard_edges(polygons, corner_normals, adjacency=None):
    """Determine hard edges of a WELDED mesh from per-corner normals.

    polygons       : list of welded vertex-index lists
    corner_normals : parallel to polygons; per polygon a list of raw
                     (nx, ny, nz) tuples per corner

    An edge is hard iff two adjacent polygons disagree on the normal at
    either shared endpoint. Identical source normals travel bit-exact
    through the protocol, so exact comparison is correct and needs no
    angle threshold — and unlike an "original vertex index" criterion
    this stays correct however aggressively Plasticity duplicates
    vertices (duplicated-but-equal normals compare equal -> soft).

    Returns a sorted list of (a, b) welded vertex index pairs.
    """
    if not corner_normals:
        return []
    if adjacency is None:
        adjacency = build_edge_adjacency(polygons)

    hard = []
    for key, entries in adjacency.items():
        if len(entries) < 2:
            continue  # boundary edge — nothing to split against
        first = None
        is_hard = False
        for pi, c in entries:
            poly = polygons[pi]
            n = len(poly)
            a = poly[c]
            na = corner_normals[pi][c]
            nb = corner_normals[pi][(c + 1) % n]
            pair = (na, nb) if a == key[0] else (nb, na)
            if first is None:
                first = pair
            elif pair != first:
                is_hard = True
                break
        if is_hard:
            hard.append(key)
    hard.sort()
    return hard


def poly_group_indices(groups, face_ids, poly_loop_starts):
    """Per polygon: which face group it belongs to (walk identical to
    face_group_ranges)."""
    if not groups or not face_ids:
        return [0] * len(poly_loop_starts)
    result = []
    group_idx = 0
    group_start = groups[0]
    group_count = groups[1]
    for loop_start in poly_loop_starts:
        while (group_idx + 1 < len(face_ids)
               and loop_start >= group_start + group_count):
            group_idx += 1
            group_start = groups[group_idx * 2]
            group_count = groups[group_idx * 2 + 1]
        result.append(group_idx)
    return result


def _poly_normal(poly, positions):
    """Newell's method on welded positions (list of (x,y,z))."""
    nx = ny = nz = 0.0
    n = len(poly)
    for i in range(n):
        x1, y1, z1 = positions[poly[i]]
        x2, y2, z2 = positions[poly[(i + 1) % n]]
        nx += (y1 - y2) * (z1 + z2)
        ny += (z1 - z2) * (x1 + x2)
        nz += (x1 - x2) * (y1 + y2)
    length = (nx * nx + ny * ny + nz * nz) ** 0.5
    if length == 0.0:
        return (0.0, 0.0, 0.0)
    return (nx / length, ny / length, nz / length)


def compute_hard_edges_geometric(polygons, positions, poly_groups,
                                 angle_deg=25.0, adjacency=None):
    """Geometric fallback needing NO vertex normals: an edge is hard iff
    (a) its two adjacent polygons belong to DIFFERENT face groups, and
    (b) the dihedral angle between them exceeds angle_deg.

    Condition (a) keeps coarse tessellation inside a single curved CAD
    face soft even when its dihedral exceeds the threshold; condition
    (b) keeps tangent transitions (fillets) between CAD faces soft.
    """
    import math
    cos_limit = math.cos(math.radians(angle_deg))

    normals = [_poly_normal(p, positions) for p in polygons]

    if adjacency is None:
        adjacency = build_edge_adjacency(polygons)

    hard = []
    for key, entries in adjacency.items():
        if len(entries) < 2:
            continue
        polys = [pi for pi, _ in entries]
        p0 = polys[0]
        for p1 in polys[1:]:
            if poly_groups[p0] == poly_groups[p1]:
                continue
            n0 = normals[p0]
            n1 = normals[p1]
            dot = n0[0] * n1[0] + n0[1] * n1[1] + n0[2] * n1[2]
            if dot < cos_limit:
                hard.append(key)
                break
    hard.sort()
    return hard


# ------------------------------------------------------------------
# instance detection (rigid-duplicate meshes -> prototype + transforms)
# ------------------------------------------------------------------

def _centroid(positions):
    n = len(positions) // 3
    cx = cy = cz = 0.0
    for i in range(n):
        cx += positions[i * 3]
        cy += positions[i * 3 + 1]
        cz += positions[i * 3 + 2]
    return (cx / n, cy / n, cz / n)


def mesh_signature(positions, n_polys, samples=256):
    """Rigid- and mirror-invariant signature: vertex/poly counts, max
    centroid distance, and a sampled sorted histogram of relative
    centroid distances."""
    n = len(positions) // 3
    c = _centroid(positions)
    dists = []
    for i in range(n):
        dx = positions[i * 3] - c[0]
        dy = positions[i * 3 + 1] - c[1]
        dz = positions[i * 3 + 2] - c[2]
        dists.append((dx * dx + dy * dy + dz * dz) ** 0.5)
    dists.sort()
    dmax = dists[-1] if dists and dists[-1] > 0 else 1.0
    step = max(1, len(dists) // samples)
    hist = tuple(round(d / dmax, 4) for d in dists[::step])
    # NOTE: no absolute size in the key — uniformly scaled duplicates
    # (Plasticity instances can carry scale) must land in one bucket;
    # the transform estimation validates and rejects false positives.
    return (n, n_polys, hist)


def _sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def _dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0])


def _norm(a):
    length = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]) ** 0.5
    if length == 0.0:
        return None
    return (a[0] / length, a[1] / length, a[2] / length)


def _vert(positions, i):
    return (positions[i * 3], positions[i * 3 + 1], positions[i * 3 + 2])


def estimate_rigid_transform(pos_a, pos_b, tol_rel=1e-3):
    """Recover the linear transform M (3x3 — rotation, optional mirror
    and optional UNIFORM scale) and translation t such that
    M . (v_a - c_a) + c_b == v_b for all vertices — assuming identical
    vertex ORDER (Plasticity tessellates duplicated/instanced solids
    deterministically). Returns (M_rows, t, dmax) or None."""
    n = len(pos_a) // 3
    if n < 3 or len(pos_b) != len(pos_a):
        return None
    ca = _centroid(pos_a)
    cb = _centroid(pos_b)

    # uniform scale via RMS centroid-distance ratio
    def _rms(positions, c):
        acc = 0.0
        for i in range(len(positions) // 3):
            v = _sub(_vert(positions, i), c)
            acc += _dot(v, v)
        return (acc / (len(positions) // 3)) ** 0.5

    rms_a = _rms(pos_a, ca)
    rms_b = _rms(pos_b, cb)
    if rms_a < 1e-12 or rms_b < 1e-12:
        return None
    scale = rms_b / rms_a

    # pick two well-spread reference vertices in A
    best_i1, best_d = 0, -1.0
    for i in range(n):
        d = _dot(_sub(_vert(pos_a, i), ca), _sub(_vert(pos_a, i), ca))
        if d > best_d:
            best_d, best_i1 = d, i
    dmax = best_d ** 0.5
    e1 = _norm(_sub(_vert(pos_a, best_i1), ca))
    if e1 is None:
        return None
    best_i2, best_d2 = -1, -1.0
    for i in range(n):
        v = _sub(_vert(pos_a, i), ca)
        proj = _dot(v, e1)
        perp = (v[0] - proj * e1[0], v[1] - proj * e1[1],
                v[2] - proj * e1[2])
        d = _dot(perp, perp)
        if d > best_d2:
            best_d2, best_i2 = d, i
    if best_d2 <= (tol_rel * dmax) ** 2:
        return None  # degenerate (collinear) — cannot build a frame

    def frame(positions, c):
        f1 = _norm(_sub(_vert(positions, best_i1), c))
        v2 = _sub(_vert(positions, best_i2), c)
        proj = _dot(v2, f1)
        f2 = _norm((v2[0] - proj * f1[0], v2[1] - proj * f1[1],
                    v2[2] - proj * f1[2]))
        if f1 is None or f2 is None:
            return None
        return f1, f2, _cross(f1, f2)

    fa = frame(pos_a, ca)
    fb = frame(pos_b, cb)
    if fa is None or fb is None:
        return None

    def build_m(fb3):
        # M = scale * (Fb . Fa^T)  (columns = frame vectors)
        m = []
        for r in range(3):
            row = []
            for c_ in range(3):
                row.append(scale * (fb[0][r] * fa[0][c_]
                                    + fb[1][r] * fa[1][c_]
                                    + fb3[r] * fa[2][c_]))
            m.append(tuple(row))
        return tuple(m)

    def validate(m):
        step = max(1, n // 32)
        limit = tol_rel * dmax * scale
        for i in range(0, n, step):
            va = _sub(_vert(pos_a, i), ca)
            vb = _vert(pos_b, i)
            for r in range(3):
                mapped = (m[r][0] * va[0] + m[r][1] * va[1]
                          + m[r][2] * va[2] + cb[r])
                if abs(mapped - vb[r]) > limit:
                    return False
        return True

    m_proper = build_m(fb[2])
    if validate(m_proper):
        pass
    else:
        m_mirror = build_m((-fb[2][0], -fb[2][1], -fb[2][2]))
        if validate(m_mirror):
            m_proper = m_mirror
        else:
            return None

    # t such that v_b = M . v_a + t
    t = tuple(cb[r] - (m_proper[r][0] * ca[0] + m_proper[r][1] * ca[1]
                       + m_proper[r][2] * ca[2]) for r in range(3))
    return m_proper, t, dmax


def is_identity_rotation(m, tol=1e-4):
    for r in range(3):
        for c in range(3):
            expected = 1.0 if r == c else 0.0
            if abs(m[r][c] - expected) > tol:
                return False
    return True


def matrix_determinant(m):
    return (m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]))


# ------------------------------------------------------------------
# fillet-aware group expansion (port of the gamedev fork's
# is_fillet_group / compute_group_stats)
# ------------------------------------------------------------------

def _poly_normal_area(poly, positions):
    """Newell vector: direction = normal, |v|/2 = area (planar polys)."""
    nx = ny = nz = 0.0
    n = len(poly)
    for i in range(n):
        x1, y1, z1 = positions[poly[i]]
        x2, y2, z2 = positions[poly[(i + 1) % n]]
        nx += (y1 - y2) * (z1 + z2)
        ny += (z1 - z2) * (x1 + x2)
        nz += (x1 - x2) * (y1 + y2)
    length = (nx * nx + ny * ny + nz * nz) ** 0.5
    if length == 0.0:
        return (0.0, 0.0, 0.0), 0.0
    return (nx / length, ny / length, nz / length), length * 0.5


def group_stats(polygons, positions, poly_groups, n_groups):
    """Per group: summed area and max deviation angle (degrees) of the
    polygon normals from the group's mean normal — the fork's
    compute_group_stats verbatim (chamfers -> 0 deg)."""
    import math
    areas = [0.0] * n_groups
    normal_sums = [[0.0, 0.0, 0.0] for _ in range(n_groups)]
    poly_normals = []
    for poly, gid in zip(polygons, poly_groups):
        normal, area = _poly_normal_area(poly, positions)
        poly_normals.append(normal)
        areas[gid] += area
        s = normal_sums[gid]
        s[0] += normal[0]
        s[1] += normal[1]
        s[2] += normal[2]

    max_angles = [0.0] * n_groups
    avg = []
    for s in normal_sums:
        n = _norm((s[0], s[1], s[2]))
        avg.append(n if n is not None else (0.0, 0.0, 0.0))
    for normal, gid in zip(poly_normals, poly_groups):
        a = avg[gid]
        dot = max(-1.0, min(1.0, normal[0] * a[0] + normal[1] * a[1]
                            + normal[2] * a[2]))
        angle = math.degrees(math.acos(dot))
        if angle > max_angles[gid]:
            max_angles[gid] = angle
    return areas, max_angles


def group_adjacency(polygons, poly_groups, n_groups):
    """Neighbor group indices per group, via shared edges."""
    edge_groups = {}
    for poly, gid in zip(polygons, poly_groups):
        n = len(poly)
        for c in range(n):
            a = poly[c]
            b = poly[(c + 1) % n]
            key = (a, b) if a < b else (b, a)
            edge_groups.setdefault(key, set()).add(gid)
    adjacency = [set() for _ in range(n_groups)]
    for gids in edge_groups.values():
        if len(gids) > 1:
            for g in gids:
                adjacency[g].update(gids - {g})
    return adjacency


def is_fillet_group(group_id, group_areas, group_max_angles, adjacency,
                    min_curvature_angle, max_area_ratio,
                    min_adjacent_groups):
    """Verbatim port of the gamedev fork's is_fillet_group."""
    if group_max_angles[group_id] < min_curvature_angle:
        return False
    neighbors = adjacency[group_id]
    if len(neighbors) < min_adjacent_groups:
        return False
    max_neighbor_area = 0.0
    for neighbor_id in neighbors:
        area = group_areas[neighbor_id]
        if area > max_neighbor_area:
            max_neighbor_area = area
    if max_neighbor_area <= 0.0:
        return False
    return group_areas[group_id] <= max_neighbor_area * max_area_ratio


def expand_fillets(selected_groups, group_areas, group_max_angles,
                   adjacency, min_curvature_angle=5.0,
                   max_area_ratio=0.06, min_adjacent_groups=2):
    """Iteratively add adjacent fillet groups until stable."""
    result = set(selected_groups)
    changed = True
    while changed:
        changed = False
        for gid in list(result):
            for neighbor in adjacency[gid]:
                if neighbor in result:
                    continue
                if is_fillet_group(neighbor, group_areas,
                                   group_max_angles, adjacency,
                                   min_curvature_angle, max_area_ratio,
                                   min_adjacent_groups):
                    result.add(neighbor)
                    changed = True
    return result


# ------------------------------------------------------------------
# UV seams with a per-island curvature budget
# ------------------------------------------------------------------

def uv_seams(polygons, positions, poly_groups, n_groups,
             seam_angle_deg=45.0, max_spread_deg=100.0,
             sliver_ratio=0.05, return_partition=False):
    """Seam edges for unwrapping. Three rules:

    1. Sharp borders are seams — classified by length-weighted MAJORITY
       vote per border (a border is sharp iff more than half its length
       exceeds seam_angle_deg). Robust against the single spiky
       trim-corner triangles CAD tessellations produce, which the
       previous max-dihedral rule let flip whole tangent borders.
    2. Curvature budget: tangent-merged islands whose normal spread
       exceeds max_spread_deg get split — preferring BRIDGE borders
       (whose removal actually disconnects) with the most balanced
       resulting halves, so a slightly-over-budget panel splits once
       instead of cascading into three.
    3. Sliver absorption: islands smaller than sliver_ratio x their
       largest neighboring island are attached to that neighbor, even
       across sharp borders (thin rim strips distort only across their
       narrow width — the trade-off artists make by hand). 0 disables.
    """
    import math

    normals = []
    areas = []
    for poly in polygons:
        n, a = _poly_normal_area(poly, positions)
        normals.append(n)
        areas.append(a)

    # border pairs: edges, length-weighted sharpness, max dihedral
    adjacency = build_edge_adjacency(polygons)
    pair_edges = {}
    pair_total = {}
    pair_sharp = {}
    pair_maxdih = {}
    for key, entries in adjacency.items():
        if len(entries) < 2:
            continue
        epolys = [pi for pi, _ in entries]
        p0 = epolys[0]
        for p1 in epolys[1:]:
            g0, g1 = poly_groups[p0], poly_groups[p1]
            if g0 == g1:
                continue
            pair = (g0, g1) if g0 < g1 else (g1, g0)
            ax, ay, az = positions[key[0]]
            bx, by, bz = positions[key[1]]
            elen = ((ax - bx) ** 2 + (ay - by) ** 2
                    + (az - bz) ** 2) ** 0.5
            n0, n1 = normals[p0], normals[p1]
            dot = max(-1.0, min(1.0, n0[0] * n1[0] + n0[1] * n1[1]
                                + n0[2] * n1[2]))
            dih = math.degrees(math.acos(dot))
            pair_edges.setdefault(pair, set()).add(key)
            pair_total[pair] = pair_total.get(pair, 0.0) + elen
            if dih > seam_angle_deg:
                pair_sharp[pair] = pair_sharp.get(pair, 0.0) + elen
            if dih > pair_maxdih.get(pair, -1.0):
                pair_maxdih[pair] = dih

    soft_pairs = {p for p in pair_edges
                  if pair_sharp.get(p, 0.0) <= 0.5 * pair_total[p]}

    # per-group stats (areas, weighted normal sums, poly lists)
    group_area = [0.0] * n_groups
    group_nsum = [[0.0, 0.0, 0.0] for _ in range(n_groups)]
    group_polys = [[] for _ in range(n_groups)]
    for pi, gid in enumerate(poly_groups):
        if 0 <= gid < n_groups:
            group_polys[gid].append(pi)
            group_area[gid] += areas[pi]
            s = group_nsum[gid]
            n = normals[pi]
            a = areas[pi]
            s[0] += n[0] * a
            s[1] += n[1] * a
            s[2] += n[2] * a

    def build_find(joins):
        parent = list(range(n_groups))

        def find(x):
            while parent[x] != x:
                parent[x] = parent[parent[x]]
                x = parent[x]
            return x

        for g0, g1 in joins:
            r0, r1 = find(g0), find(g1)
            if r0 != r1:
                parent[r1] = r0
        return find

    def comp_lists(find):
        comps = {}
        for g in range(n_groups):
            comps.setdefault(find(g), []).append(g)
        return list(comps.values())

    def _mean_of(sums):
        length = (sums[0] ** 2 + sums[1] ** 2 + sums[2] ** 2) ** 0.5
        if length == 0.0:
            return None
        return (sums[0] / length, sums[1] / length, sums[2] / length)

    def exact_spread(comp):
        sx = sy = sz = 0.0
        for g in comp:
            s = group_nsum[g]
            sx += s[0]
            sy += s[1]
            sz += s[2]
        mean = _mean_of([sx, sy, sz])
        if mean is None:
            return 180.0
        worst = 0.0
        for g in comp:
            for pi in group_polys[g]:
                if areas[pi] == 0.0:
                    continue
                n = normals[pi]
                dot = max(-1.0, min(1.0, n[0] * mean[0] + n[1] * mean[1]
                                    + n[2] * mean[2]))
                angle = math.degrees(math.acos(dot))
                if angle > worst:
                    worst = angle
        return worst

    def approx_spread(comp):
        """Group-granular spread (cheap) — used only to score
        candidate splits; the budget gate stays per-polygon exact."""
        sx = sy = sz = 0.0
        for g in comp:
            s = group_nsum[g]
            sx += s[0]
            sy += s[1]
            sz += s[2]
        mean = _mean_of([sx, sy, sz])
        if mean is None:
            return 180.0
        worst = 0.0
        for g in comp:
            gm = _mean_of(group_nsum[g])
            if gm is None:
                continue
            dot = max(-1.0, min(1.0, gm[0] * mean[0] + gm[1] * mean[1]
                                + gm[2] * mean[2]))
            angle = math.degrees(math.acos(dot))
            if angle > worst:
                worst = angle
        return worst

    # --- curvature budget with balanced-bridge splitting -------------
    for _ in range(len(soft_pairs) + 1):
        find = build_find(soft_pairs)
        target = None
        for comp in comp_lists(find):
            if len(comp) >= 2 and exact_spread(comp) > max_spread_deg:
                target = set(comp)
                break
        if target is None:
            break
        internal = [p for p in soft_pairs
                    if p[0] in target and p[1] in target]
        if not internal:
            break

        def side_of(start, without):
            adj = {}
            for p in internal:
                if p == without:
                    continue
                adj.setdefault(p[0], []).append(p[1])
                adj.setdefault(p[1], []).append(p[0])
            seen = {start}
            stack = [start]
            while stack:
                x = stack.pop()
                for y in adj.get(x, []):
                    if y not in seen:
                        seen.add(y)
                        stack.append(y)
            return seen

        bridges = []
        for p in internal:
            side = side_of(p[0], p)
            if p[1] not in side:
                bridges.append((p, side))
        if bridges:
            def score(entry):
                p, side = entry
                other = target - side
                return max(approx_spread(side), approx_spread(other))
            promote = min(bridges, key=score)[0]
        else:
            promote = max(internal, key=lambda p: pair_maxdih[p])
        soft_pairs.discard(promote)

    # --- sliver absorption -------------------------------------------
    if sliver_ratio > 0:
        for _ in range(len(pair_edges) + 1):
            find = build_find(soft_pairs)
            island_area = {}
            for g in range(n_groups):
                root = find(g)
                island_area[root] = island_area.get(root, 0.0) \
                    + group_area[g]
            neighbors = {}
            for p in pair_edges:
                i0, i1 = find(p[0]), find(p[1])
                if i0 != i1:
                    neighbors.setdefault(i0, set()).add(i1)
                    neighbors.setdefault(i1, set()).add(i0)
            merged = False
            for isl in sorted(island_area,
                              key=lambda i: island_area[i]):
                nbrs = neighbors.get(isl)
                if not nbrs:
                    continue
                big = max(nbrs, key=lambda i: island_area[i])
                if island_area[isl] <= sliver_ratio * island_area[big]:
                    for p in pair_edges:
                        roots = {find(p[0]), find(p[1])}
                        if roots == {isl, big}:
                            soft_pairs.add(p)
                    merged = True
                    break
            if not merged:
                break

    # --- seams = borders crossing the final partition ----------------
    find = build_find(soft_pairs)
    seams = set()
    for pair, edges in pair_edges.items():
        if find(pair[0]) != find(pair[1]):
            seams.update(edges)
    if return_partition:
        comps = {}
        for g in range(n_groups):
            comps.setdefault(find(g), []).append(g)
        return sorted(seams), list(comps.values())
    return sorted(seams)


# ------------------------------------------------------------------
# hidden-surface detection (voxel flood fill from outside air)
# ------------------------------------------------------------------

def hidden_polygons(meshes, resolution=64, progress=None,
                    candidates=None):
    """Occlusion detection across an assembly — LINE-OF-SIGHT
    semantics. `meshes` is a list of (polygons, positions) in a COMMON
    space; returns one set of hidden polygon indices per mesh.

    Per polygon, ray fans (surface normal + 8 directions at 45 deg)
    are marched from several surface samples through a voxel occupancy
    grid. If ANY ray escapes the grid, the polygon is visible. If all
    rays are blocked, the polygon is hidden iff the blocking involved
    ANOTHER mesh (contact with / enclosure by a neighboring part).
    Blocking caused purely by the polygon's OWN mesh means a groove,
    corner or self-enclosed shell — those stay visible. Shell-level
    voxels cannot tell a solid's interior from a real cavity, so
    single-item internal shells are deliberately kept; in the bridge
    every Plasticity solid is its own item, and enclosure ACROSS items
    is exactly what the other-mesh attribution detects.

    This matches "can a camera outside see it": air sneaking through a
    hairline seam no longer rescues a seat face that no view ray can
    reach, and glancing-visible groove bands no longer get selected."""
    import math

    xs = []
    ys = []
    zs = []
    for polygons, positions in meshes:
        for x, y, z in positions:
            xs.append(x)
            ys.append(y)
            zs.append(z)
    if not xs:
        return [set() for _ in meshes]

    min_c = (min(xs), min(ys), min(zs))
    max_c = (max(xs), max(ys), max(zs))
    extent = max(max_c[i] - min_c[i] for i in range(3))
    if extent <= 0.0:
        return [set() for _ in meshes]
    cell = extent / float(max(resolution, 8) - 2)
    origin = tuple(min_c[i] - cell for i in range(3))
    dims = tuple(
        min(int(math.ceil((max_c[i] - min_c[i]) / cell)) + 3,
            max(resolution, 8) + 2)
        for i in range(3))
    nx, ny, nz = dims

    def cell_index(px, py, pz):
        i = int((px - origin[0]) / cell)
        j = int((py - origin[1]) / cell)
        k = int((pz - origin[2]) / cell)
        if i < 0 or i >= nx or j < 0 or j >= ny or k < 0 or k >= nz:
            return None  # escaped the grid
        return (i * ny + j) * nz + k

    # occupancy with per-mesh bitmasks + per-poly sample data
    occupied = {}
    per_mesh_polydata = []  # (cells, samples, normal) per poly
    for mesh_index, (polygons, positions) in enumerate(meshes):
        bit = 1 << mesh_index
        polydata = []
        for poly in polygons:
            cells = set()
            samples = []
            normal = (0.0, 0.0, 1.0)
            if len(poly) >= 3:
                normal, _area = _poly_normal_area(poly, positions)
                a = positions[poly[0]]
                # representative surface samples: centroid + corner mixes
                cx = sum(positions[v][0] for v in poly) / len(poly)
                cy = sum(positions[v][1] for v in poly) / len(poly)
                cz = sum(positions[v][2] for v in poly) / len(poly)
                samples.append((cx, cy, cz))
                for v in poly[:4]:
                    p = positions[v]
                    samples.append((p[0] * 0.7 + cx * 0.3,
                                    p[1] * 0.7 + cy * 0.3,
                                    p[2] * 0.7 + cz * 0.3))
                for t in range(1, len(poly) - 1):
                    b = positions[poly[t]]
                    c = positions[poly[t + 1]]
                    longest = max(
                        sum((a[i] - b[i]) ** 2 for i in range(3)),
                        sum((b[i] - c[i]) ** 2 for i in range(3)),
                        sum((a[i] - c[i]) ** 2 for i in range(3))) ** 0.5
                    # sample spacing <= one cell or the wall leaks
                    k = int(math.ceil(longest / cell)) + 1
                    k = 2 if k < 2 else (128 if k > 128 else k)
                    for u in range(k + 1):
                        for v in range(k + 1 - u):
                            w = k - u - v
                            px = (a[0] * u + b[0] * v + c[0] * w) / k
                            py = (a[1] * u + b[1] * v + c[1] * w) / k
                            pz = (a[2] * u + b[2] * v + c[2] * w) / k
                            idx = cell_index(px, py, pz)
                            if idx is not None:
                                cells.add(idx)
                                occupied[idx] = occupied.get(idx, 0) | bit
            polydata.append((cells, samples, normal))
        per_mesh_polydata.append(polydata)

    def neighbors_of(idx):
        k = idx % nz
        j = (idx // nz) % ny
        i = idx // (ny * nz)
        result = []
        if i + 1 < nx:
            result.append(idx + ny * nz)
        if i > 0:
            result.append(idx - ny * nz)
        if j + 1 < ny:
            result.append(idx + nz)
        if j > 0:
            result.append(idx - nz)
        if k + 1 < nz:
            result.append(idx + 1)
        if k > 0:
            result.append(idx - 1)
        return result

    # air distance field (multi-source BFS from occupied cells, capped)
    # — enables sphere tracing: in open air the ray leaps by the known
    # clearance instead of crawling half-cell steps. Verdicts are
    # EXACTLY those of the naive march (jumps stay strictly inside the
    # proven-clear radius), unlike a boundary-connectivity early-out,
    # which would confuse "air reaches here" with "a straight ray
    # escapes" and mis-clear e.g. housing floors under an opening.
    DIST_CAP = 15
    air_dist = {}
    frontier = []
    for idx in occupied:
        for idx2 in neighbors_of(idx):
            if idx2 not in occupied and idx2 not in air_dist:
                air_dist[idx2] = 1
                frontier.append(idx2)
    depth = 1
    while frontier and depth < DIST_CAP:
        depth += 1
        nxt = []
        for idx in frontier:
            for idx2 in neighbors_of(idx):
                if idx2 not in occupied and idx2 not in air_dist:
                    air_dist[idx2] = depth
                    nxt.append(idx2)
        frontier = nxt

    # ray phase — fast path first: for the visible majority ONE
    # centroid ray along the normal (or its flip) escapes within a few
    # sphere-trace leaps; the full fan + extra samples only run for
    # polygons that fail it. Inlined cell math (a function call per
    # step dominated the old profile).
    inv = 1.0 / cell
    ox, oy, oz = origin
    occ_get = occupied.get
    dist_get = air_dist.get

    def march(px, py, pz, dx, dy, dz, bit):
        """-> 'escape' | 'own' | 'other'"""
        other = False
        si = 0
        while si < max_steps:
            px += dx
            py += dy
            pz += dz
            si += 1
            i = int((px - ox) * inv)
            if i < 0 or i >= nx:
                return "escape"
            j = int((py - oy) * inv)
            if j < 0 or j >= ny:
                return "escape"
            k = int((pz - oz) * inv)
            if k < 0 or k >= nz:
                return "escape"
            idx = (i * ny + j) * nz + k
            mask = occ_get(idx, 0)
            if mask:
                if si <= 2 and not (mask & ~bit):
                    continue  # own surface thickness
                return "other" if (mask & ~bit) else "own"
            if si > 2:
                r = dist_get(idx, DIST_CAP)
                if r > 2:
                    leap = r - 1
                    px += dx * leap
                    py += dy * leap
                    pz += dz * leap
                    si += leap
        return "own"  # step budget: treat as blocked

    def basis(n):
        ax = (1.0, 0.0, 0.0) if abs(n[0]) < 0.9 else (0.0, 1.0, 0.0)
        ux = n[1] * ax[2] - n[2] * ax[1]
        uy = n[2] * ax[0] - n[0] * ax[2]
        uz = n[0] * ax[1] - n[1] * ax[0]
        ul = (ux * ux + uy * uy + uz * uz) ** 0.5 or 1.0
        u = (ux / ul, uy / ul, uz / ul)
        v = (n[1] * u[2] - n[2] * u[1],
             n[2] * u[0] - n[0] * u[2],
             n[0] * u[1] - n[1] * u[0])
        return u, v

    RINGS = []
    for elevation in (45.0, 72.0):  # two cones: broad + grazing-steep
        ce = math.cos(math.radians(elevation))
        se = math.sin(math.radians(elevation))
        RINGS.append((ce, se,
                      [(math.cos(math.radians(a)),
                        math.sin(math.radians(a)))
                       for a in range(0, 360, 45)]))
    step = cell * 0.5
    max_steps = 3 * max(nx, ny, nz)

    n_candidates = len(per_mesh_polydata) if candidates is None \
        else min(candidates, len(per_mesh_polydata))
    result = []
    for mesh_index in range(n_candidates):
        polydata = per_mesh_polydata[mesh_index]
        if progress is not None:
            progress(mesh_index, n_candidates)
        bit = 1 << mesh_index
        hidden = set()
        for pi, (cells, samples, normal) in enumerate(polydata):
            if not cells or not samples:
                continue
            sp = samples[0]
            other_block = False

            # fast path: centroid ray along +n, then -n
            nx0, ny0, nz0 = normal
            verdict = march(sp[0] + nx0 * cell * 0.6,
                            sp[1] + ny0 * cell * 0.6,
                            sp[2] + nz0 * cell * 0.6,
                            nx0 * step, ny0 * step, nz0 * step, bit)
            if verdict == "escape":
                continue
            other_block |= verdict == "other"
            verdict = march(sp[0] - nx0 * cell * 0.6,
                            sp[1] - ny0 * cell * 0.6,
                            sp[2] - nz0 * cell * 0.6,
                            -nx0 * step, -ny0 * step, -nz0 * step, bit)
            if verdict == "escape":
                continue
            other_block |= verdict == "other"

            # full fan + all samples for the undecided minority
            u, v = basis(normal)
            dirs = []
            for side in (1.0, -1.0):
                n = (nx0 * side, ny0 * side, nz0 * side)
                for ce, se, ring in RINGS:
                    for cu, su in ring:
                        dirs.append((
                            n[0] * ce + (u[0] * cu + v[0] * su) * se,
                            n[1] * ce + (u[1] * cu + v[1] * su) * se,
                            n[2] * ce + (u[2] * cu + v[2] * su) * se))
            escaped = False
            for sp in samples:
                for d in dirs:
                    verdict = march(sp[0] + d[0] * cell * 0.6,
                                    sp[1] + d[1] * cell * 0.6,
                                    sp[2] + d[2] * cell * 0.6,
                                    d[0] * step, d[1] * step,
                                    d[2] * step, bit)
                    if verdict == "escape":
                        escaped = True
                        break
                    other_block |= verdict == "other"
                if escaped:
                    break
            if not escaped and other_block:
                hidden.add(pi)
        result.append(hidden)
    for _ in range(len(per_mesh_polydata) - n_candidates):
        result.append(set())
    return result


# ------------------------------------------------------------------
# defeaturing: small embedded feature clusters (holes, engravings)
# ------------------------------------------------------------------

def detect_small_features(polygons, positions, poly_groups, n_groups,
                          feature_ratio=0.02):
    """InstaLOD-style small-feature removal, CAD-informed: find
    connected clusters of face groups whose area is below
    feature_ratio x total mesh area AND which are embedded in (adjacent
    to) at least one big group — bore walls, engravings, tiny pockets.
    Standalone small parts (no big neighbor) are never features.

    Returns a list of clusters: {"groups": set, "polys": set,
    "loops": [ordered vertex loops of the rim, or None if a rim piece
    is non-manifold]} — the loops are what remains open after deleting
    the cluster polys, ready for capping (vertex indices survive
    polygon deletion)."""
    areas = [0.0] * n_groups
    group_polys = [[] for _ in range(n_groups)]
    for pi, (poly, gid) in enumerate(zip(polygons, poly_groups)):
        _n, a = _poly_normal_area(poly, positions)
        if 0 <= gid < n_groups:
            areas[gid] += a
            group_polys[gid].append(pi)
    total_area = sum(areas)
    if total_area <= 0.0:
        return []
    limit = feature_ratio * total_area
    small = {g for g in range(n_groups) if 0.0 < areas[g] <= limit}
    if not small:
        return []

    adjacency = group_adjacency(polygons, poly_groups, n_groups)

    clusters = []
    seen = set()
    for start in small:
        if start in seen:
            continue
        comp = {start}
        seen.add(start)
        stack = [start]
        while stack:
            g = stack.pop()
            for g2 in adjacency[g]:
                if g2 in small and g2 not in seen:
                    seen.add(g2)
                    comp.add(g2)
                    stack.append(g2)
        # embedded features only: must border at least one big group
        touches_big = any(g2 not in small
                          for g in comp for g2 in adjacency[g])
        if not touches_big:
            continue
        cluster_polys = set()
        for g in comp:
            cluster_polys.update(group_polys[g])
        clusters.append({"groups": comp, "polys": cluster_polys,
                         "loops": _rim_loops(polygons, cluster_polys,
                                             positions)})
    return clusters


def _rim_loops(polygons, cluster_polys, positions=None):
    """Ordered vertex loops of the rim between cluster polygons and the
    rest of the mesh. None entries mark non-manifold rim pieces.
    When `positions` is given, each loop is ORIENTED so that a polygon
    built in this vertex order faces the same way as the surrounding
    (outside) surface — the cap winding is then deterministic instead
    of whatever poly.make guesses from an edge selection."""
    rim = set()
    adjacency = build_edge_adjacency(polygons)
    for key, entries in adjacency.items():
        inside = [pi for pi, _ in entries if pi in cluster_polys]
        outside = [pi for pi, _ in entries if pi not in cluster_polys]
        if inside and outside:
            rim.add(key)
    if not rim:
        return []

    neighbors = {}
    for a, b in rim:
        neighbors.setdefault(a, []).append(b)
        neighbors.setdefault(b, []).append(a)

    loops = []
    unused = set(rim)
    while unused:
        a, b = next(iter(unused))
        if len(neighbors[a]) != 2 or len(neighbors[b]) != 2:
            # non-manifold rim: consume its edges, flag with None
            bad = {(a, b)} if (a, b) in unused else set()
            for e in list(unused):
                if len(neighbors[e[0]]) != 2 or len(neighbors[e[1]]) != 2:
                    bad.add(e)
            unused -= bad
            loops.append(None)
            continue
        loop = [a, b]
        unused.discard((a, b) if a < b else (b, a))
        broken = False
        while True:
            prev, cur = loop[-2], loop[-1]
            nxts = [v for v in neighbors.get(cur, []) if v != prev]
            if len(nxts) != 1:
                broken = True
                break
            nxt = nxts[0]
            edge = (cur, nxt) if cur < nxt else (nxt, cur)
            if nxt == loop[0]:
                unused.discard(edge)
                break
            if edge not in unused:
                broken = True
                break
            unused.discard(edge)
            loop.append(nxt)
        if broken or positions is None:
            loops.append(None if broken else loop)
            continue
        # orientation: average normal of OUTSIDE polys touching this
        # loop, then flip the loop if its Newell normal disagrees
        loop_verts = set(loop)
        ax = ay = az = 0.0
        for pi, poly in enumerate(polygons):
            if pi in cluster_polys:
                continue
            if loop_verts & set(poly):
                n, a = _poly_normal_area(poly, positions)
                ax += n[0] * a
                ay += n[1] * a
                az += n[2] * a
        cap_n, _cap_a = _poly_normal_area(loop, positions)
        if cap_n[0] * ax + cap_n[1] * ay + cap_n[2] * az < 0.0:
            loop = list(reversed(loop))
        loops.append(loop)
    return loops


# ------------------------------------------------------------------
# UV island packing on an occupancy grid (overlap-free by
# construction; small islands nest into ring interiors)
# ------------------------------------------------------------------

def islands_from_seams(polygons, seams):
    """Connected polygon components over shared edges, with seam edges
    cut. Returns a list of sets of polygon indices — exactly the UV
    islands the unwrap produces from those seams."""
    seam_set = set(seams)
    adjacency = build_edge_adjacency(polygons)
    parent = list(range(len(polygons)))

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    for key, entries in adjacency.items():
        if key in seam_set or len(entries) < 2:
            continue
        first = entries[0][0]
        r0 = find(first)
        for pi, _ in entries[1:]:
            r1 = find(pi)
            if r0 != r1:
                parent[r1] = r0
    comps = {}
    for pi in range(len(polygons)):
        comps.setdefault(find(pi), set()).add(pi)
    return list(comps.values())


def pack_islands(island_loops, resolution=256, gap_cells=1,
                 fill=0.78, max_tries=6):
    """Grid packer. `island_loops` is a list per island of polygon UV
    loops (each a list of (u, v) corners). Returns per island a
    placement (rot90, du, dv, scale) mapping original UVs via
        uv' = R(uv - bbox_min) * scale + (du, dv)
    or None if no scale fit within max_tries. Islands are rasterized
    into an occupancy grid (footprint + gap dilation) and placed
    first-fit largest-first with 0/90 rotation — occupancy is per
    CELL, so small islands drop into the interiors of rings and other
    concave pockets, which outline packers leave empty."""
    n = len(island_loops)
    if n == 0:
        return []

    boxes = []
    for loops in island_loops:
        us = [p[0] for loop in loops for p in loop]
        vs = [p[1] for loop in loops for p in loop]
        if not us:
            boxes.append((0.0, 0.0, 0.0, 0.0))
            continue
        boxes.append((min(us), min(vs), max(us), max(vs)))

    total = sum((b[2] - b[0]) * (b[3] - b[1]) for b in boxes)
    if total <= 0.0:
        return [None] * n
    import math
    scale = math.sqrt(fill / total)

    def rasterize(loops, box, s, rot):
        """cells of the island footprint at scale s (island-local)."""
        cells = set()
        for loop in loops:
            pts = []
            for u, v in loop:
                x = (u - box[0]) * s
                y = (v - box[1]) * s
                if rot:
                    x, y = y, (box[2] - box[0]) * s - x
                pts.append((x * resolution, y * resolution))
            if len(pts) < 3:
                for x, y in pts:
                    cells.add((int(x), int(y)))
                continue
            a = pts[0]
            for t in range(1, len(pts) - 1):
                b = pts[t]
                c = pts[t + 1]
                longest = max(abs(a[0] - b[0]), abs(a[1] - b[1]),
                              abs(b[0] - c[0]), abs(b[1] - c[1]),
                              abs(a[0] - c[0]), abs(a[1] - c[1]))
                k = int(longest) + 1
                k = 1 if k < 1 else (256 if k > 256 else k)
                for uu in range(k + 1):
                    for vv in range(k + 1 - uu):
                        ww = k - uu - vv
                        x = (a[0] * uu + b[0] * vv + c[0] * ww) / k
                        y = (a[1] * uu + b[1] * vv + c[1] * ww) / k
                        cells.add((int(x), int(y)))
        if gap_cells:
            grown = set(cells)
            for x, y in cells:
                for dx in range(-gap_cells, gap_cells + 1):
                    for dy in range(-gap_cells, gap_cells + 1):
                        grown.add((x + dx, y + dy))
            cells = grown
        return cells

    order = sorted(range(n), key=lambda i: -((boxes[i][2] - boxes[i][0])
                                             * (boxes[i][3] - boxes[i][1])))
    for _ in range(max_tries):
        occupancy = set()
        placements = [None] * n
        ok = True
        for i in order:
            loops = island_loops[i]
            box = boxes[i]
            placed = False
            variants = []
            for rot in (False, True):
                cells = rasterize(loops, box, scale, rot)
                if not cells:
                    continue
                w = max(c[0] for c in cells) - min(c[0] for c in cells)
                variants.append((rot, cells,
                                 min(c[0] for c in cells),
                                 min(c[1] for c in cells)))
            if not variants:
                placements[i] = (False, 0.0, 0.0, scale)
                continue
            for oy in range(resolution):
                for ox in range(resolution):
                    for rot, cells, cx0, cy0 in variants:
                        fits = True
                        for x, y in cells:
                            gx = x - cx0 + ox
                            gy = y - cy0 + oy
                            if (gx < 0 or gx >= resolution
                                    or gy < 0 or gy >= resolution
                                    or (gx, gy) in occupancy):
                                fits = False
                                break
                        if fits:
                            for x, y in cells:
                                occupancy.add((x - cx0 + ox,
                                               y - cy0 + oy))
                            du = (ox - cx0 + 0.0) / resolution
                            dv = (oy - cy0 + 0.0) / resolution
                            placements[i] = (rot, du, dv, scale)
                            placed = True
                            break
                    if placed:
                        break
                if placed:
                    break
            if not placed:
                ok = False
                break
        if ok:
            return placements
        scale *= 0.85
    return None


def apply_uv_placement(u, v, box, placement):
    """Map one (u, v) through a pack_islands placement."""
    rot, du, dv, scale = placement
    x = (u - box[0]) * scale
    y = (v - box[1]) * scale
    if rot:
        x, y = y, (box[2] - box[0]) * scale - x
    return x + du, y + dv


def island_bbox(loops):
    us = [p[0] for loop in loops for p in loop]
    vs = [p[1] for loop in loops for p in loop]
    if not us:
        return (0.0, 0.0, 0.0, 0.0)
    return (min(us), min(vs), max(us), max(vs))


# ------------------------------------------------------------------
# quad-layout diagnostic: are the CAD regions usable as SubD patches?
# ------------------------------------------------------------------

def _region_boundary_loops(polygons, region_polys):
    """Ordered boundary loops of a polygon region — edges against other
    regions AND open mesh boundary. None entries mark non-manifold
    pieces."""
    boundary = set()
    adjacency = build_edge_adjacency(polygons)
    for key, entries in adjacency.items():
        inside = [pi for pi, _ in entries if pi in region_polys]
        if not inside:
            continue
        outside = [pi for pi, _ in entries if pi not in region_polys]
        if outside or len(entries) == 1:
            boundary.add(key)
    if not boundary:
        return []

    neighbors = {}
    for a, b in boundary:
        neighbors.setdefault(a, []).append(b)
        neighbors.setdefault(b, []).append(a)

    loops = []
    unused = set(boundary)
    while unused:
        a, b = next(iter(unused))
        if len(neighbors[a]) != 2 or len(neighbors[b]) != 2:
            bad = set()
            for e in list(unused):
                if (len(neighbors[e[0]]) != 2
                        or len(neighbors[e[1]]) != 2):
                    bad.add(e)
            unused -= bad or {(a, b)}
            loops.append(None)
            continue
        loop = [a, b]
        unused.discard((a, b) if a < b else (b, a))
        broken = False
        while True:
            prev, cur = loop[-2], loop[-1]
            nxts = [x for x in neighbors.get(cur, []) if x != prev]
            if len(nxts) != 1:
                broken = True
                break
            nxt = nxts[0]
            edge = (cur, nxt) if cur < nxt else (nxt, cur)
            if nxt == loop[0]:
                unused.discard(edge)
                break
            if edge not in unused:
                broken = True
                break
            unused.discard(edge)
            loop.append(nxt)
        loops.append(None if broken else loop)
    return loops


def analyze_quad_layout(polygons, positions, poly_groups, n_groups,
                        seam_angle_deg=45.0, max_spread_deg=100.0,
                        corner_angle_deg=40.0):
    """Gate-check for the patch-based quad pipeline: merge tangent CAD
    faces into regions (identical machinery to the UV seams, sliver
    absorption off) and classify each region's patch quality.

      clean_quad     1 boundary loop, exactly 4 corners  -> ideal patch
      n_sided        1 loop, 3 or 5+ corners             -> template land
      cap_like       1 loop, < 3 corners (smooth rim)    -> pole needed
      with_holes     2+ loops (annulus, perforated)      -> preprocessing
      non_manifold   boundary chaining failed            -> broken input

    Corners are boundary vertices whose edge direction turns by more
    than corner_angle_deg in 3D. Returns a report dict incl. the
    area-weighted share of clean patches — the go/no-go number."""
    import math

    _seams, regions = uv_seams(polygons, positions, poly_groups,
                               n_groups, seam_angle_deg,
                               max_spread_deg, sliver_ratio=0.0,
                               return_partition=True)

    group_polys = [[] for _ in range(n_groups)]
    areas = [0.0] * n_groups
    for pi, (poly, gid) in enumerate(zip(polygons, poly_groups)):
        if 0 <= gid < n_groups:
            group_polys[gid].append(pi)
            _n, a = _poly_normal_area(poly, positions)
            areas[gid] += a
    total_area = sum(areas) or 1.0

    def corner_count(loop):
        corners = 0
        n = len(loop)
        for i in range(n):
            p0 = positions[loop[i - 1]]
            p1 = positions[loop[i]]
            p2 = positions[loop[(i + 1) % n]]
            d1 = tuple(p1[k] - p0[k] for k in range(3))
            d2 = tuple(p2[k] - p1[k] for k in range(3))
            l1 = sum(c * c for c in d1) ** 0.5
            l2 = sum(c * c for c in d2) ** 0.5
            if l1 == 0.0 or l2 == 0.0:
                continue
            dot = sum(d1[k] * d2[k] for k in range(3)) / (l1 * l2)
            dot = max(-1.0, min(1.0, dot))
            if math.degrees(math.acos(dot)) > corner_angle_deg:
                corners += 1
        return corners

    report = {"regions": len(regions), "clean_quad": 0, "n_sided": {},
              "cap_like": 0, "with_holes": 0, "non_manifold": 0,
              "clean_area": 0.0, "total_area": total_area,
              "per_region": []}
    for groups_in in regions:
        region_polys = set()
        region_area = 0.0
        for g in groups_in:
            region_polys.update(group_polys[g])
            region_area += areas[g]
        if not region_polys:
            continue
        loops = _region_boundary_loops(polygons, region_polys)
        good = [l for l in loops if l is not None]
        kind = None
        corners = None
        if len(good) != len(loops):
            kind = "non_manifold"
            report["non_manifold"] += 1
        elif len(good) == 0:
            kind = "with_holes"  # closed surface, no boundary at all
            report["with_holes"] += 1
        elif len(good) >= 2:
            kind = "with_holes"
            report["with_holes"] += 1
        else:
            corners = corner_count(good[0])
            if corners == 4:
                kind = "clean_quad"
                report["clean_quad"] += 1
                report["clean_area"] += region_area
            elif corners < 3:
                kind = "cap_like"
                report["cap_like"] += 1
            else:
                kind = "n_sided"
                report["n_sided"][corners] = \
                    report["n_sided"].get(corners, 0) + 1
        report["per_region"].append(
            {"groups": sorted(groups_in), "kind": kind,
             "corners": corners, "loops": len(loops),
             "area": region_area})
    report["clean_area_pct"] = 100.0 * report["clean_area"] / total_area
    return report


def folded_polys(per_poly_uvs, islands):
    """LSCM fold detection in UV space. per_poly_uvs: per polygon a
    list of (u, v) corners; islands: sets of polygon indices. A
    polygon is folded when its UV winding sign disagrees with the
    area-majority sign of its island — exactly the flipped patches
    Modo shows in red. Returns one set of folded polygon indices per
    island."""
    def signed_area(loop):
        s = 0.0
        for i in range(len(loop)):
            u0, v0 = loop[i]
            u1, v1 = loop[(i + 1) % len(loop)]
            s += u0 * v1 - u1 * v0
        return s / 2.0

    result = []
    for island in islands:
        pos_area = 0.0
        neg_area = 0.0
        signs = {}
        for pi in island:
            loop = per_poly_uvs[pi] if pi < len(per_poly_uvs) else []
            if len(loop) < 3:
                continue
            a = signed_area(loop)
            signs[pi] = a
            if a >= 0.0:
                pos_area += a
            else:
                neg_area += -a
        majority_positive = pos_area >= neg_area
        folded = {pi for pi, a in signs.items()
                  if (a < 0.0) == majority_positive and a != 0.0}
        result.append(folded)
    return result


def match_indices_by_position(positions_a, positions_b, decimals=7):
    """Index translation between two orderings of the SAME point set
    via rounded position keys. Returns a dict a_index -> b_index, or
    None if the sets don't match up (counts differ, duplicates
    collide, or a point has no counterpart)."""
    if len(positions_a) != len(positions_b):
        return None

    def key(p):
        return (round(p[0], decimals), round(p[1], decimals),
                round(p[2], decimals))

    b_by_key = {}
    for i, p in enumerate(positions_b):
        k = key(p)
        if k in b_by_key:
            return None  # duplicate position: mapping ambiguous
        b_by_key[k] = i
    mapping = {}
    for i, p in enumerate(positions_a):
        j = b_by_key.get(key(p))
        if j is None:
            return None
        mapping[i] = j
    return mapping


# ------------------------------------------------------------------
# guide materials for external quad remeshers
# ------------------------------------------------------------------

def color_regions(region_neighbors, n_regions):
    """Greedy graph coloring (largest-degree first). Adjacent regions
    get different colors, non-adjacent ones may share — so N regions
    need only a handful of guide materials instead of N, and every
    region boundary still shows up as a material boundary (which is
    what QuadRemesher reads as an edge-loop guide).

    region_neighbors: dict region index -> set of neighbor indices.
    Returns a list of color indices, one per region."""
    colors = [-1] * n_regions
    order = sorted(range(n_regions),
                   key=lambda r: -len(region_neighbors.get(r, ())))
    for r in order:
        taken = {colors[n] for n in region_neighbors.get(r, ())
                 if colors[n] >= 0}
        c = 0
        while c in taken:
            c += 1
        colors[r] = c
    return colors


def region_partition_maps(regions, poly_groups, polygons, n_groups):
    """From a uv_seams partition (list of group-index lists) build
    (region_of_poly, region_neighbors, n_regions)."""
    region_of_group = {}
    for ri, groups_in in enumerate(regions):
        for g in groups_in:
            region_of_group[g] = ri
    region_of_poly = [region_of_group.get(g, 0) for g in poly_groups]

    neighbors = {}
    adjacency = build_edge_adjacency(polygons)
    for _key, entries in adjacency.items():
        if len(entries) < 2:
            continue
        rs = {region_of_poly[pi] for pi, _ in entries
              if pi < len(region_of_poly)}
        if len(rs) < 2:
            continue
        for r in rs:
            neighbors.setdefault(r, set()).update(rs - {r})
    return region_of_poly, neighbors, len(regions)
