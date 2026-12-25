"""Rebuild the skin as one smooth surface.

The source cuts the skin into regions and stores it as a coarse control mesh. Here the regions of the
left half are joined, the ear is set into the head, lids and nostrils get their inner walls, small gaps
are closed, the whole is subdivided, and every face goes back to the region it came from.

    python skin.py <raw dir>      writes skin.json, skin_v.f32 (position, normal, hair, lip), skin_t.u32
"""
import collections
import json
import sys

import bpy
import bmesh  # only exists once bpy is loaded
import numpy as np
from mathutils import Vector
from scipy.spatial import cKDTree

R = sys.argv[-1].rstrip('/') + '/'
LEVELS = 2

raw = json.load(open(R + 'raw.json'))['structures']
V = np.fromfile(R + 'verts.f32', np.float32).reshape(-1, 3)
T = np.fromfile(R + 'tris.u32', np.uint32).reshape(-1, 3)
regions = [s for s in raw if s['sys'] == '9' and s['kind'] == 'mesh' and any('Skin' in m for m in s['mats']) and s['side'] != 'r']
names = [s['name'] for s in regions]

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
    return out, f[ok], own[ok], lab


def rim(faces):
    """Edges with a face on one side only"""
    e = np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), axis=1)
    u, inv, c = np.unique(e, axis=0, return_inverse=True, return_counts=True)
    return u[c == 1], np.where(c[inv.ravel()] == 1)[0] % len(faces)


def loops(edges):
    near = collections.defaultdict(list)
    for a, b in edges:
        near[a].append(b)
        near[b].append(a)
    seen, out = set(), []
    for s in near:
        if s in seen:
            continue
        stack, c = [s], []
        seen.add(s)
        while stack:
            x = stack.pop()
            c.append(x)
            for y in near[x]:
                if y not in seen:
                    seen.add(y)
                    stack.append(y)
        out.append(np.array(c))
    return sorted(out, key=lambda c: -len(c))


pos[np.abs(pos[:, 0]) < 4e-4, 0] = 0
pos, faces, own, _ = merge(pos, faces, own, cKDTree(pos).query_pairs(1e-4))

# The openings that are meant to be there, and the ear, which floats beside its hole in the head
EYE, NOSTRIL, EAR = (0.030, 1.590, 0.077), (0.006, 1.550, 0.103), (0.067, 1.578, -0.002)
special = {}
for c in loops(rim(faces)[0]):
    m = pos[c].mean(0)
    for key, at in (('eye', EYE), ('nostril', NOSTRIL), ('ear', EAR)):
        if np.linalg.norm(m - at) < 0.006 and len(c) > 9:
            special.setdefault(key, []).append(pos[c])
    # The midline runs straight
    if len(c) > 100:
        i = c[(pos[c, 0] < 0.003) & (pos[c, 0] > 0)]
        print(f'{len(i)} midline vertices set straight')
        pos[i, 0] = 0
print({k: [len(x) for x in v] for k, v in special.items()})
keep_open = np.concatenate([x for v in special.values() for x in v])

# Neighbouring regions that stop just short of each other
mended = []
for reach in (0.0012, 0.0025, 0.0035):
    e, f = rim(faces)
    of = {}
    for i in f:
        for v in faces[i]:
            of.setdefault(v, set()).add(own[i])
    b = np.unique(e)
    b = b[(pos[b, 0] > 1e-6) & (cKDTree(keep_open).query(pos[b])[0] > 1e-6)]
    tree = cKDTree(pos[b])
    best = {}
    for i, v in enumerate(b):
        d, j = tree.query(pos[v], k=min(8, len(b)), distance_upper_bound=reach)
        for x, y in zip(d, j):
            if np.isfinite(x) and y != i and not of[v] & of[b[y]]:
                best[v] = b[y]
                break
    pairs = [(a, c) for a, c in best.items() if best.get(c) == a]
    mended += [(pos[a] + pos[c]) / 2 for a, c in pairs]
    pos, faces, own, _ = merge(pos, faces, own, pairs)

me = bpy.data.meshes.new('skin')
me.from_pydata(pos.tolist(), [], faces.tolist())
me.polygons.foreach_set('material_index', own.astype(np.int32))
bm = bmesh.new()
bm.from_mesh(me)


def inherit(new):
    """New faces take the region beside them and its winding"""
    for f in new:
        near = [g for e in f.edges for g in e.link_faces if g not in new]
        if near:
            f.material_index = near[0].material_index
        two = [e for e in f.edges if len(e.link_faces) == 2]
        if sum(e.is_contiguous for e in two) * 2 < len(two):
            f.normal_flip()


def opening(points):
    t = cKDTree(points)
    return [e for e in bm.edges if e.is_boundary and all(t.query(v.co)[0] < 1e-5 for v in e.verts)]


# Set the ear into the head
new = set(bmesh.ops.bridge_loops(bm, edges=[e for p in special['ear'] for e in opening(p)])['faces'])
inherit(new)
groove = names.index('Posterior auricular groove')
for f in new:
    f.material_index = groove
print(len(new), 'faces join the ear')


def wall(edges, moves):
    """Extend a rim inwards, ring after ring"""
    for move in moves:
        g = bmesh.ops.extrude_edge_only(bm, edges=edges)['geom']
        vs = [x for x in g if isinstance(x, bmesh.types.BMVert)]
        inherit({x for x in g if isinstance(x, bmesh.types.BMFace)})
        mid = sum((v.co for v in vs), Vector()) / len(vs)
        for v in vs:
            v.co = move(v.co, mid)
        edges = [x for x in g if isinstance(x, bmesh.types.BMEdge) and x.is_boundary]
    return edges


# Lids reach the eyeball and turn under
ball, radius = Vector((0.0305, 1.5907, 0.0639)), 0.0131
on = lambda p, k: ball + (p - ball).normalized() * (radius + k)
tuck = lambda p, m: on(p + (p - m).normalized() * 0.0030, -0.0004)
lids = wall(opening(special['eye'][0]), [lambda p, m: p + (on(p, 0.0002) - p) * 0.5, lambda p, m: on(p, 0.0001), tuck])
# Nostrils lead up into the dark
up = Vector((0.0004, 0.0045, -0.0022))
nose = wall(opening(special['nostril'][0]), [lambda p, m: m + (p - m) * 0.96 + up * 0.3, lambda p, m: m + (p - m) * 0.9 + up, lambda p, m: m + (p - m) * 0.5 + up])
inherit(set(bmesh.ops.holes_fill(bm, edges=nose, sides=99)['faces']))
lid_rim = np.array([v.co for e in lids for v in e.verts])

# The other half, so the midline is as smooth as everywhere else
bmesh.ops.join_triangles(bm, faces=bm.faces, angle_face_threshold=0.7, angle_shape_threshold=0.7, cmp_materials=True)
both = bmesh.ops.duplicate(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:])['geom']
for v in both:
    if isinstance(v, bmesh.types.BMVert):
        v.co.x = -v.co.x
bmesh.ops.reverse_faces(bm, faces=[f for f in both if isinstance(f, bmesh.types.BMFace)])
bmesh.ops.remove_doubles(bm, verts=[v for v in bm.verts if abs(v.co.x) < 1e-6], dist=1e-6)

# Close every other gap
t = cKDTree(lid_rim)
gaps = [e for e in bm.edges if e.is_boundary and any(t.query((abs(v.co.x), v.co.y, v.co.z))[0] > 1e-5 for v in e.verts)]
filled = bmesh.ops.holes_fill(bm, edges=gaps, sides=99)['faces']
inherit(set(filled))
for f in filled:
    mended += [(abs(v.co.x), v.co.y, v.co.z) for v in f.verts]
bmesh.ops.triangulate(bm, faces=[f for f in filled if len(f.verts) > 4])
left = [e for e in bm.edges if e.is_boundary]
stray = [e for e in left if any(t.query((abs(v.co.x), v.co.y, v.co.z))[0] > 1e-5 for v in e.verts)]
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
P = P.reshape(-1, 3).astype(np.float64)
F = np.empty(len(ev.loop_triangles) * 3, np.int32)
ev.loop_triangles.foreach_get('vertices', F)
F = F.reshape(-1, 3)
K = np.empty(len(ev.loop_triangles), np.int32)
ev.loop_triangles.foreach_get('material_index', K)
edge = np.unique(np.sort(np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]), axis=1), axis=0)


def spread(x, weight, rounds):
    """Even out a value over the surface"""
    deg = np.maximum(np.bincount(edge.ravel(), minlength=len(P)), 1).astype(float)
    weight = weight.reshape((-1,) + (1,) * (x.ndim - 1))
    deg = deg.reshape(weight.shape)
    for _ in range(rounds):
        s = np.zeros_like(x)
        np.add.at(s, edge[:, 0], x[edge[:, 1]])
        np.add.at(s, edge[:, 1], x[edge[:, 0]])
        x = x + (s / deg - x) * weight
    return x


# Relax the surface where it was mended, away from the lids and the nose
A = np.c_[np.abs(P[:, 0]), P[:, 1:]]
d = cKDTree(np.array(mended)).query(A)[0]
w = 0.6 * np.exp(-(d / 0.005) ** 2)
w[np.linalg.norm(A - EYE, axis=1) < 0.022] = 0
w[np.linalg.norm(A - NOSTRIL, axis=1) < 0.012] = 0
P = spread(P, w, 14)
P[np.abs(P[:, 0]) < 1e-5, 0] = 0

# Normals of the finished surface
c = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]])
N = np.zeros_like(P)
for k in range(3):
    np.add.at(N, F[:, k], c)
N[P[:, 0] == 0, 0] = 0
N /= np.maximum(np.linalg.norm(N, axis=1), 1e-12)[:, None]

# The outer genitals rest against the thighs in a sharp fold, where each side keeps its own normals. In the woman
# another surface goes on from there, so that a mean of both would light the skin around it wrongly.
folds = names.index('Urogenital region')
sides = {}
for own in (True, False):
    n = np.zeros_like(P)
    for k in range(3):
        np.add.at(n, F[(K == folds) == own, k], c[(K == folds) == own])
    n[P[:, 0] == 0, 0] = 0
    sides[own] = n / np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]
sharp = np.clip((np.degrees(np.arccos(np.clip((sides[True] * sides[False]).sum(1), -1, 1))) - 8) / 14, 0, 1)
sharp *= (np.linalg.norm(sides[True], axis=1) > 0.5) & (np.linalg.norm(sides[False], axis=1) > 0.5)
print(f'fold beside the outer genitals: {(sharp > 0.99).sum()} corners with two normals, {((sharp > 0) & (sharp < 0.99)).sum()} between')
for own, n in sides.items():
    n = N + (n - N) * sharp[:, None]
    sides[own] = n / np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]

# Eyebrows are painted where the source has its block of hair
block = next(x for x in raw if x['name'] == 'Hairs of eyebrow' and x['side'] == 'l')
block = V[block['v'][0]:sum(block['v'])]
d = cKDTree(block).query(A)[0]
brow = spread(np.clip(1.25 - (d - 0.0012) / 0.0024, 0, 1), np.full(len(P), 0.7), 2)
# Lips, measured from the line between them: how far the red reaches up and down at each distance from the middle
at = [0, 0.004, 0.008, 0.012, 0.016, 0.020, 0.024, 0.0272]
line = np.interp(A[:, 0], at, np.array([290, 291, 293, 295, 296, 296, 295, 293]) * 1e-4 + 1.5)
above = np.interp(A[:, 0], at, [0.0068, 0.0080, 0.0077, 0.0067, 0.0054, 0.0038, 0.0020, 0.0002])
below = np.interp(A[:, 0], at, [0.0098, 0.0097, 0.0092, 0.0083, 0.0069, 0.0049, 0.0025, 0.0002])
h = A[:, 1] - line
out = np.where(h > 0, h - above, -h - below)
lip = np.clip(0.5 - out / 0.0016, 0, 1)
lip = lip * lip * (3 - 2 * lip) * (A[:, 0] < 0.0285) * (P[:, 2] > 0.07)

keep = P[F].mean(1)[:, 0] > 0
F, K = F[keep], K[keep]
x = P[F]
volume = np.einsum('ij,ij->i', x[:, 0], np.cross(x[:, 1], x[:, 2])).sum() / 6
assert volume > 0.03, f'skin is inside out ({volume:.3f} m3)'
print(f'{volume * 2000:.0f} litres enclosed, {twisted} twisted edges, {len(stray)} stray open edges, {len(left)} around the eyes, {len(filled)} gaps filled')

meta, vs, ts = [], [], []
nv = nt = 0
for k, name in enumerate(names):
    t = F[K == k]
    if not len(t):
        continue
    ids, t = np.unique(t, return_inverse=True)
    t = t.reshape(-1, 3)
    meta.append({'name': name, 'v': [nv, len(ids)], 't': [nt, len(t)]})
    vs.append(np.c_[P[ids], sides[k == folds][ids], brow[ids], lip[ids]].astype(np.float32))
    ts.append(t.astype(np.uint32))
    nv += len(ids)
    nt += len(t)


def strands(name, roots, flow, length, width, lift, drift):
    """Hairs as slim three-sided spikes that follow the skin: root, two joints and a tip"""
    global nv, nt
    v, t = [], []
    skin = cKDTree(P[P[:, 0] > -0.002])
    PP, NN = P[P[:, 0] > -0.002], N[P[:, 0] > -0.002]
    for r, f, l in zip(roots, flow, length):
        base = len(v)
        i = skin.query(r)[1]
        nrm = NN[i]
        side = np.cross(f, nrm)
        side /= np.linalg.norm(side)
        for j, k in enumerate((0, 0.4, 0.75, 1)):
            q = r + f * l * k + drift * l * k * k
            if lift is not None:
                i = skin.query(q)[1]
                nrm = NN[i]
                q = q - nrm * ((q - PP[i]) @ nrm) + nrm * lift[j]
            else:
                nrm = np.cross(side, f) * (1 if np.cross(side, f) @ nrm > 0 else -1)
            w = width * (1, 0.9, 0.6, 0)[j] / 2
            for u in ((side * w - nrm * w * 0.5, -side * w - nrm * w * 0.5, nrm * w) if j < 3 else (side * 0,)):
                m = nrm + (u / w * 0.45 if w else 0)
                v.append((*(q + u), *(m / np.linalg.norm(m)), 1, 0))
        for j in range(2):
            for a in range(3):
                p, q = base + j * 3 + a, base + j * 3 + (a + 1) % 3
                t += [(p, q, q + 3), (p, q + 3, p + 3)]
        for a in range(3):
            t.append((base + 6 + a, base + 6 + (a + 1) % 3, base + 9))
    v, t = np.array(v, np.float32), np.array(t)
    # Outward winding, hair by hair (15 faces each)
    x = v[t][:, :, :3].reshape(-1, 15, 3, 3)
    c = x.mean((1, 2))[:, None]
    out = np.einsum('hij,hij->hi', np.cross(x[:, :, 1] - x[:, :, 0], x[:, :, 2] - x[:, :, 0]), x.mean(2) - c)[:, :12].sum(1)
    t = t.reshape(-1, 15, 3)
    t[out < 0] = t[out < 0][:, :, ::-1]
    t = t.reshape(-1, 3)
    meta.append({'name': name, 'v': [nv, len(v)], 't': [nt, len(t)]})
    vs.append(v)
    ts.append(t.astype(np.uint32))
    nv += len(v)
    nt += len(t)


rng = np.random.default_rng(4)
# Eyebrow: hairs rise near the nose and lie flatter and lower towards the temple
f = F[(brow[F].mean(1) > 0.45)]
area = np.linalg.norm(np.cross(P[f[:, 1]] - P[f[:, 0]], P[f[:, 2]] - P[f[:, 0]]), axis=1) * brow[f].mean(1)
pick = f[rng.choice(len(f), 420, p=area / area.sum())]
u = np.sort(rng.random((len(pick), 2)), axis=1)
root = P[pick[:, 0]] * u[:, :1] + P[pick[:, 1]] * (u[:, 1:] - u[:, :1]) + P[pick[:, 2]] * (1 - u[:, 1:])
x = (root[:, 0] - root[:, 0].min()) / np.ptp(root[:, 0])
middle = np.polyval(np.polyfit(x, root[:, 1], 3), x)
turn = np.interp(x, [0, 0.15, 0.4, 0.7, 1], [12, 38, 72, 92, 104]) + np.clip((root[:, 1] - middle) / 0.004, -1, 1) * 22 + rng.normal(0, 7, len(x))
turn = np.radians(turn)
way = np.c_[np.sin(turn), np.cos(turn), -0.45 * np.sin(turn)]
way /= np.linalg.norm(way, axis=1)[:, None]
strands('Hairs of eyebrow', root, way, (0.0082 - 0.0022 * x) * rng.uniform(0.75, 1.1, len(x)), 0.00026, (0.0001, 0.0007, 0.0008, 0.0004), np.array([0, -0.12, 0]))
# Lashes along the rim of the lids, fanning out
rim_ = special['eye'][0]
mid = rim_.mean(0)
o = np.argsort(np.arctan2(rim_[:, 1] - mid[1], rim_[:, 0] - mid[0]))
ring = rim_[o]
for _ in range(3):
    ring = np.stack([ring * 0.75 + np.roll(ring, -1, 0) * 0.25, ring * 0.25 + np.roll(ring, -1, 0) * 0.75], 1).reshape(-1, 3)
step = np.linalg.norm(np.roll(ring, -1, 0) - ring, axis=1)
along = np.concatenate([[0], np.cumsum(step)])
q = np.sort((np.arange(150) + rng.uniform(-0.35, 0.35, 150)) / 150 % 1) * along[-1]
root = np.stack([np.interp(q, along, np.r_[ring[:, k], ring[0, k]]) for k in range(3)], 1)
fan = (root[:, 0] - mid[0]) / 0.0139
upper = root[:, 1] > np.interp(root[:, 0], [mid[0] - 0.0139, mid[0] + 0.0139], [ring[ring[:, 0].argmin(), 1], ring[ring[:, 0].argmax(), 1]])
ok = (np.abs(fan) < 0.93) & (fan > -0.8) & (upper | (rng.random(len(q)) < 0.72))
root, fan, upper = root[ok], fan[ok], upper[ok]
root = root * 0.93 + (np.array(ball) + (root - ball) / np.linalg.norm(root - ball, axis=1)[:, None] * radius) * 0.07
way = np.c_[fan * 0.55 + rng.normal(0, 0.05, len(fan)), np.where(upper, 0.10, -0.55), np.full(len(fan), 0.9)]
way /= np.linalg.norm(way, axis=1)[:, None]
size = np.where(upper, 0.0070, 0.0040) * (1 - 0.38 * fan ** 2) * rng.uniform(0.85, 1.1, len(fan))
for name, sel, bend in (('Eyelashes', upper, 0.62), ('Eyelashes', ~upper, -0.10)):
    strands(name, root[sel], way[sel], size[sel], 0.00018, None, np.array([0, bend, 0]))
a, b = meta[-2:]
t = ts.pop() + a['v'][1]
ts[-1] = np.concatenate([ts[-1], t.astype(np.uint32)])
a['v'][1] += b['v'][1]
a['t'][1] += b['t'][1]
meta.pop()

json.dump(meta, open(R + 'skin.json', 'w'))
np.concatenate(vs).tofile(R + 'skin_v.f32')
np.concatenate(ts).tofile(R + 'skin_t.u32')
print(f'{len(meta)} regions, {nv} vertices, {nt} triangles')
