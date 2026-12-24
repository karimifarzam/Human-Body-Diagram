"""Rebuild the skin as one smooth surface.

The source cuts the skin into regions and stores it as a coarse control mesh. Here the regions of the
left half are joined, small gaps between them closed, the whole is subdivided, and every face goes
back to the region it came from.

    python skin.py <raw dir>      writes skin.json, skin_v.f32 (position, normal, eyebrow), skin_t.u32
"""
import json
import sys

import bpy
import bmesh  # only exists once bpy is loaded
import numpy as np
from scipy.spatial import cKDTree

R = sys.argv[-1].rstrip('/') + '/'
LEVELS = 2

raw = json.load(open(R + 'raw.json'))['structures']
V = np.fromfile(R + 'verts.f32', np.float32).reshape(-1, 3)
T = np.fromfile(R + 'tris.u32', np.uint32).reshape(-1, 3)
regions = [s for s in raw if s['sys'] == '9' and s['kind'] == 'mesh' and any('Skin' in m for m in s['mats']) and s['side'] != 'r']

pos, faces, own = [], [], []
n = 0
for k, s in enumerate(regions):
    a, c = s['v']
    b, d = s['t']
    v, t = V[a:a + c], T[b:b + d].astype(np.int64)
    # Regions on the midline span both sides; keep their left half
    t = t[v[t].mean(1)[:, 0] > 1e-5]
    pos.append(v)
    faces.append(t + n)
    own += [k] * len(t)
    n += c
pos, faces, own = np.concatenate(pos).astype(np.float64), np.concatenate(faces), np.array(own)


def merge(pos, faces, own, pairs):
    root = np.arange(len(pos))

    def find(i):
        while root[i] != i:
            root[i] = root[root[i]]
            i = root[i]
        return i

    for a, b in pairs:
        root[find(a)] = find(b)
    lab = np.array([find(i) for i in range(len(pos))])
    ids, lab = np.unique(lab, return_inverse=True)
    out = np.zeros((len(ids), 3))
    np.add.at(out, lab, pos)
    out /= np.bincount(lab)[:, None]
    f = lab[faces]
    ok = (f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2])
    return out, f[ok], own[ok]


def rim(faces):
    """Edges with a face on one side only"""
    e = np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), axis=1)
    u, inv, c = np.unique(e, axis=0, return_inverse=True, return_counts=True)
    return u[c == 1], np.where(c[inv.ravel()] == 1)[0] % len(faces)


pos[np.abs(pos[:, 0]) < 4e-4, 0] = 0
pos, faces, own = merge(pos, faces, own, cKDTree(pos).query_pairs(1e-4))
# Neighbouring regions that stop just short of each other
for reach in (0.0012, 0.0025, 0.0035):
    e, f = rim(faces)
    of = {}
    for i in f:
        for v in faces[i]:
            of.setdefault(v, set()).add(own[i])
    b = np.unique(e)
    b = b[pos[b, 0] > 1e-6]
    tree = cKDTree(pos[b])
    best = {}
    for i, v in enumerate(b):
        d, j = tree.query(pos[v], k=min(8, len(b)), distance_upper_bound=reach)
        for x, y in zip(d, j):
            if np.isfinite(x) and y != i and not of[v] & of[b[y]]:
                best[v] = b[y]
                break
    pairs = [(a, c) for a, c in best.items() if best.get(c) == a]
    pos, faces, own = merge(pos, faces, own, pairs)

me = bpy.data.meshes.new('skin')
me.from_pydata(pos.tolist(), [], faces.tolist())
me.polygons.foreach_set('material_index', own.astype(np.int32))
bm = bmesh.new()
bm.from_mesh(me)
filled = bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary and not all(v.co.x < 1e-6 for v in e.verts)], sides=9)['faces']
for f in filled:
    near = [g for e in f.edges for g in e.link_faces if g is not f]
    f.material_index = near[0].material_index if near else 0
    if sum(e.is_contiguous for e in f.edges if len(e.link_faces) == 2) * 2 < sum(len(e.link_faces) == 2 for e in f.edges):
        f.normal_flip()
bmesh.ops.join_triangles(bm, faces=bm.faces, angle_face_threshold=0.7, angle_shape_threshold=0.7, cmp_materials=True)
# The other half, so the midline is as smooth as everywhere else
both = bmesh.ops.duplicate(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:])['geom']
for v in both:
    if isinstance(v, bmesh.types.BMVert):
        v.co.x = -v.co.x
bmesh.ops.reverse_faces(bm, faces=[f for f in both if isinstance(f, bmesh.types.BMFace)])
bmesh.ops.remove_doubles(bm, verts=[v for v in bm.verts if abs(v.co.x) < 1e-6], dist=1e-6)
left = sum(e.is_boundary for e in bm.edges)
twisted = sum(len(e.link_faces) == 2 and not e.is_contiguous for e in bm.edges)
bm.to_mesh(me)
bm.free()
o = bpy.data.objects.new('skin', me)
bpy.context.scene.collection.objects.link(o)
for _ in regions:
    me.materials.append(None)
m = o.modifiers.new('smooth', 'SUBSURF')
m.levels = LEVELS
m.boundary_smooth = 'ALL'
ev = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
ev.calc_loop_triangles()
P = np.empty(len(ev.vertices) * 3, np.float32)
ev.vertices.foreach_get('co', P)
P = P.reshape(-1, 3)
N = np.empty(len(ev.vertices) * 3, np.float32)
ev.vertices.foreach_get('normal', N)
N = N.reshape(-1, 3)
F = np.empty(len(ev.loop_triangles) * 3, np.int32)
ev.loop_triangles.foreach_get('vertices', F)
F = F.reshape(-1, 3)
K = np.empty(len(ev.loop_triangles), np.int32)
ev.loop_triangles.foreach_get('material_index', K)
P[np.abs(P[:, 0]) < 1e-6, 0] = 0
keep = P[F].mean(1)[:, 0] > 0
F, K = F[keep], K[keep]

# Eyebrows fade out at their edges
brow = np.zeros(len(P))
names = [s['name'] for s in regions]
brow[np.unique(F[np.isin(K, [i for i, x in enumerate(names) if x == 'Eyebrow'])])] = 1
edge = np.unique(np.sort(np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]), axis=1), axis=0)
for _ in range(3):
    s, c = brow.copy(), np.ones(len(P))
    np.add.at(s, edge[:, 0], brow[edge[:, 1]])
    np.add.at(s, edge[:, 1], brow[edge[:, 0]])
    np.add.at(c, edge[:, 0], 1)
    np.add.at(c, edge[:, 1], 1)
    brow = s / c

meta, vs, ts = [], [], []
nv = nt = 0
for k, name in enumerate(names):
    t = F[K == k]
    if not len(t):
        continue
    ids, t = np.unique(t, return_inverse=True)
    t = t.reshape(-1, 3)
    meta.append({'name': name, 'v': [nv, len(ids)], 't': [nt, len(t)]})
    vs.append(np.c_[P[ids], N[ids], brow[ids]].astype(np.float32))
    ts.append(t.astype(np.uint32))
    nv += len(ids)
    nt += len(t)
json.dump(meta, open(R + 'skin.json', 'w'))
np.concatenate(vs).tofile(R + 'skin_v.f32')
np.concatenate(ts).tofile(R + 'skin_t.u32')
# Normals must point away from the body
x = P[F]
volume = np.einsum('ij,ij->i', x[:, 0], np.cross(x[:, 1], x[:, 2])).sum() / 6
assert volume > 0.03, f'skin is inside out ({volume:.3f} m3)'
print(f'{volume * 2000:.0f} litres enclosed, {twisted} twisted edges')
print(f'{len(meta)} regions, {nv} vertices, {nt} triangles; {left} open edges on the control mesh (eyes, nostrils), {len(filled)} gaps filled')
