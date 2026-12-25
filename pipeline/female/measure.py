# Girths, breadths and volume of a closed-ish body surface
import numpy as np, trimesh
from scipy.spatial import ConvexHull


def section(v, t, y):
    m = trimesh.Trimesh(v, t, process=False)
    seg = trimesh.intersections.mesh_plane(m, [0, 1, 0], [0, y, 0])
    return seg[:, :, [0, 2]]


def loops(seg, eps=1e-4):  # join segments into connected groups
    P = seg.reshape(-1, 2)
    k = np.round(P / eps).astype(int)
    u, inv = np.unique(k, axis=0, return_inverse=True)
    inv = inv.reshape(-1)
    import scipy.sparse as sp
    from scipy.sparse.csgraph import connected_components

    n = len(u)
    a, b = inv[0::2], inv[1::2]
    c, l = connected_components(sp.coo_matrix((np.ones(len(a)), (a, b)), (n, n)), directed=False)
    lab = l[a]
    return [seg[lab == i] for i in np.unique(lab)]


def girth(pts):
    h = ConvexHull(pts)
    return h.area  # perimeter of the hull, as a tape measures


def trunk(v, t, y):  # hull girth, breadth, depth of the group around the midline
    L = loops(section(v, t, y))
    best = [s for s in L if s[:, :, 0].min() < 0.02 and s[:, :, 0].max() > -0.02 and np.ptp(s[:, :, 0]) > 0.05]
    if not best:
        return None
    p = np.concatenate([s.reshape(-1, 2) for s in best])
    return girth(p), np.ptp(p[:, 0]), np.ptp(p[:, 1])


def limb(v, t, y, x0, x1):  # hull girth of the group whose centre lies between x0 and x1
    r = []
    for s in loops(section(v, t, y)):
        c = s.reshape(-1, 2).mean(0)
        if x0 <= c[0] <= x1 and np.ptp(s[:, :, 0]) > 0.02:
            r.append((girth(s.reshape(-1, 2)), np.ptp(s[:, :, 0]), np.ptp(s[:, :, 1])))
    return max(r) if r else None


def volume(v, t):
    return abs(trimesh.Trimesh(v, t, process=False).volume)
