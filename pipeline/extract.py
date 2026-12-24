"""Extract Z-Anatomy geometry from Startup.blend into a flat binary the Rust baker reads.

    python -I extract.py <Startup.blend> <Z-Biomechanics Startup.blend> <outdir>

Coordinates are converted from Blender (x left, -y anterior, z up) to the
engine's frame (x left, y up, z anterior), in metres.
"""
import bpy, sys, re, json, struct
import numpy as np

SRC, RIG, OUT = sys.argv[1], sys.argv[2], sys.argv[3]

# Parts the upstream attribution lists as adapted from non-commercial models
# (inner ear: CC BY-NC-SA, kidney: CC BY-NC). They are never read.
NON_COMMERCIAL = {
    'Cochlea', 'Vestibule', 'Cochlear nerve', 'Tympanic membrane', 'Malleus', 'Incus', 'Stapes',
    'Kidney', 'Renal pelvis', 'Intrarenal arteries of left kidney', 'Intrarenal arteries of right kidney',
    'Intrarenal veins of left kidney', 'Intrarenal veins of right kidney',
}
# Duplicates of other structures, helper geometry, or detail far below visible scale.
SKIP = {
    'Zonular fibres', 'Pubic hairs', 'Hairs of head', '????????', '?x',
    'Anterior lateral segment of liver (VI)', 'Anterior medial segment of liver (V)',
    'Left anterior lateral segment of liver (III)', 'Left medial segment of liver (IV)',
    'Left posterior lateral segment of liver (II)', 'Posterior lateral segment of liver (VII)',
    'Posterior medial segment of liver (VIII)', 'Posterior segment of liver (I)',
    'Lateral femoral intermuscular septum',
}
SIDE = re.compile(r'\.(l|r)$')
LABEL = re.compile(r'\.(j|t|g|i|s)$')
PATCH = re.compile(r'^(.*)\.(o|e)(\d*)([lr]?)$')

bpy.ops.wm.open_mainfile(filepath=SRC, load_ui=False, use_scripts=False)
scene = bpy.context.scene
systems = {c.name[0]: c for c in scene.collection.children if c.name[0].isdigit()}

objs = []
for key, col in systems.items():
    for o in col.all_objects:
        if o.type not in ('MESH', 'CURVE') or LABEL.search(o.name) or o.name.endswith('.g'):
            continue
        base = SIDE.sub('', o.name).strip()
        if base in NON_COMMERCIAL or base in SKIP:
            continue
        # Sheet thickness doubles triangles for no visual gain on skin, viscera and patches.
        for m in o.modifiers:
            if m.type == 'SOLIDIFY' and key in '289':
                m.show_viewport = False
            if m.type == 'SUBSURF' and key == '2':
                m.show_viewport = False
        objs.append((key, o, base))
bpy.context.view_layer.update()
dg = bpy.context.evaluated_depsgraph_get()

def to_engine(p):
    return np.stack([p[:, 0], p[:, 2], -p[:, 1]], 1)

def group_path(o):
    path, p = [], o.parent
    while p is not None:
        path.append(re.sub(r'\.(g|l|r)$', '', p.name))
        p = p.parent
    return path

verts, tris, tmat, pts = [], [], [], []
nv = nt = npt = 0
meta = []

def bezier(p0, h0, h1, p1, r0, r1, n):
    t = np.linspace(0, 1, n + 1)[:-1, None]
    s = 1 - t
    c = s**3 * p0 + 3 * s * s * t * h0 + 3 * s * t * t * h1 + t**3 * p1
    # Blender eases radius with a cardinal/linear mix; smoothstep is indistinguishable here.
    e = t[:, 0]
    e = e * e * (3 - 2 * e)
    return np.concatenate([c, (r0 + (r1 - r0) * e)[:, None]], 1)

for key, o, base in objs:
    side = o.name[-1] if SIDE.search(o.name) else ''
    d = dict(name=base, side=side, sys=key, path=group_path(o), parent=o.parent.name if o.parent else None,
             mats=[(m.name if m else '') for m in o.data.materials])
    pm = PATCH.match(o.name) if key == '2' else None
    if key == '2':
        if not pm:
            continue
        d.update(name=pm.group(1), patch=pm.group(2) + pm.group(3), side=pm.group(4))
    if o.type == 'CURVE' and not o.data.bevel_object and o.data.bevel_depth > 0:
        cu = o.data
        M = np.array(o.matrix_world)
        scale = abs(np.linalg.det(M[:3, :3])) ** (1 / 3)
        sp_out = []
        for sp in cu.splines:
            if sp.type != 'BEZIER' or len(sp.bezier_points) < 2:
                continue
            bp = sp.bezier_points
            seq = list(range(len(bp))) + ([0] if sp.use_cyclic_u else [])
            segs = []
            for a, b in zip(seq[:-1], seq[1:]):
                p0, h0, h1, p1 = (np.array(x) for x in (bp[a].co, bp[a].handle_right, bp[b].handle_left, bp[b].co))
                chord = np.linalg.norm(p1 - p0)
                ctrl = np.linalg.norm(h0 - p0) + np.linalg.norm(h1 - h0) + np.linalg.norm(p1 - h1)
                n = int(np.clip(np.ceil(ctrl * scale / 0.004) + round(6 * max(0, ctrl / max(chord, 1e-9) - 1)), 2, 24))
                segs.append(bezier(p0, h0, h1, p1, bp[a].radius, bp[b].radius, n))
            last = bp[seq[-1]]
            segs.append(np.array([[*last.co, last.radius]]))
            P = np.concatenate(segs)
            xyz = to_engine(P[:, :3] @ M[:3, :3].T + M[:3, 3])
            r = P[:, 3:] * cu.bevel_depth * scale
            sp_out.append([npt, len(P)])
            pts.append(np.concatenate([xyz, r], 1).astype(np.float32))
            npt += len(P)
        if not sp_out:
            continue
        d.update(kind='curve', splines=sp_out)
    else:
        e = o.evaluated_get(dg)
        m = e.to_mesh()
        if m is None or len(m.vertices) == 0:
            continue
        m.calc_loop_triangles()
        T = len(m.loop_triangles)
        if T == 0:
            e.to_mesh_clear(); continue
        co = np.empty(len(m.vertices) * 3, np.float32); m.vertices.foreach_get('co', co)
        ix = np.empty(T * 3, np.int32); m.loop_triangles.foreach_get('vertices', ix)
        mi = np.empty(T, np.int32); m.loop_triangles.foreach_get('material_index', mi)
        M = np.array(e.matrix_world)
        co = to_engine(co.reshape(-1, 3) @ M[:3, :3].T + M[:3, 3]).astype(np.float32)
        ix = ix.reshape(-1, 3)
        if np.linalg.det(M[:3, :3]) < 0:
            ix = ix[:, ::-1]
        e.to_mesh_clear()
        d.update(kind='mesh', v=[nv, len(co)], t=[nt, T])
        verts.append(co); tris.append(ix.astype(np.uint32)); tmat.append(mi.astype(np.uint8))
        nv += len(co); nt += T
    meta.append(d)

np.concatenate(verts).tofile(f'{OUT}/verts.f32')
np.concatenate(tris).tofile(f'{OUT}/tris.u32')
np.concatenate(tmat).tofile(f'{OUT}/tmat.u8')
np.concatenate(pts).tofile(f'{OUT}/curves.f32')

# Longest-suffix cleanup of the Wikipedia definitions happens in content.py.
json.dump({t.name: t.as_string() for t in bpy.data.texts}, open(f'{OUT}/texts.json', 'w'))

bpy.ops.wm.open_mainfile(filepath=RIG, load_ui=False, use_scripts=False)
arm = bpy.data.objects['Armature']
M = arm.matrix_world
conv = lambda p: [round(p.x, 5), round(p.z, 5), round(-p.y, 5)]
rig = {b.name: dict(parent=b.parent.name if b.parent else None, head=conv(M @ b.head_local), tail=conv(M @ b.tail_local))
       for b in arm.data.bones}
json.dump(dict(structures=meta, rig=rig), open(f'{OUT}/raw.json', 'w'))
print('structures', len(meta), 'verts', nv, 'tris', nt, 'curve points', npt)
