# Step 8. The skin between the legs, where the man has parts of his own: a piece of skin made for her. It and
# the skin around it are laid onto her form as one sheet that bends little, so that nothing shows where they meet.
# Step 6 does so too, for step 7 to know where the skin will be.
from paths import HIS
from surface import *
import collections
from scipy.spatial import Delaunay, cKDTree
import scipy.sparse as sp, scipy.sparse.linalg as sla

# how far around the piece the skin gives way to it, and how far apart the corners of the piece are
REACH = 0.045
STEP = 0.0026
AROUND = T[~GEN[T].any(1)]


def loop(t):
    "neighbours along the border of a mesh"
    e = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1)
    u, c = np.unique(e, axis=0, return_counts=True)
    nb = collections.defaultdict(list)
    for a, d in u[c == 1]:
        nb[a].append(d)
        nb[d].append(a)
    return nb


def border():
    "corners along the side of the man's parts, from their upper end on the middle to their lower end"
    nb = loop(T[GEN[T].all(1)])
    side = [a for a in nb if V[a, 0] > 1e-4 or any(V[x, 0] > 1e-4 for x in nb[a])]
    ends = sorted((a for a in side if V[a, 0] <= 1e-4), key=lambda a: -V[a, 1])
    path = [ends[0]]
    prev = None
    while path[-1] not in ends[1:]:
        n = [x for x in nb[path[-1]] if x != prev and (V[x, 0] > 1e-4 or x in ends[1:]) and x not in path]
        if not n:
            break
        prev = path[-1]
        path.append(n[0])
    return np.array(path)


def border_ids():
    q = np.array(list(loop(T[GEN[T].all(1)])))
    return q[V[q, 0] > 1e-4]


def cot(A, t):
    "how the corners of a mesh pull on each other, and how much of its area each has"
    n = len(A)
    I, K, W_ = [], [], []
    for k in range(3):
        i, j, o = t[:, (k + 1) % 3], t[:, (k + 2) % 3], t[:, k]
        u, v = A[i] - A[o], A[j] - A[o]
        I.append(i)
        K.append(j)
        W_.append(np.clip(np.einsum("ij,ij->i", u, v) / np.maximum(np.linalg.norm(np.cross(u, v), axis=1), 1e-12), 0.05, 4) / 2)
    I, K, W_ = map(np.concatenate, (I, K, W_))
    G = sp.coo_matrix((np.r_[W_, W_], (np.r_[I, K], np.r_[K, I])), (n, n)).tocsr()
    L = sp.diags(np.asarray(G.sum(1)).ravel()) - G
    ar = np.zeros(n)
    f = np.linalg.norm(np.cross(A[t[:, 1]] - A[t[:, 0]], A[t[:, 2]] - A[t[:, 0]]), axis=1) / 6
    for k in range(3):
        np.add.at(ar, t[:, k], f)
    return L, np.maximum(ar, 1e-10)


def welded(v, t, tol=3e-5):
    "normals added up over all corners that share a place"
    _, i = np.unique(np.round(v / tol).astype(int), axis=0, return_inverse=True)
    i = i.ravel()
    f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    a = np.zeros((i.max() + 1, 3))
    for k in range(3):
        np.add.at(a, i[t[:, k]], f)
    return a[i] / (np.linalg.norm(a[i], axis=1, keepdims=True) + 1e-12)


def both(v, t):
    return np.concatenate([v, v * mx]), np.concatenate([t, t[:, ::-1] + len(v)])


class Surface:
    def __init__(s, v, t):
        s.v, s.t = v, t
        s.tree = cKDTree(v[t].mean(1))
        n = welded(v, t)[t].mean(1)
        s.n = n / np.linalg.norm(n, axis=1, keepdims=True)

    def near(s, P, n, k=24):
        "the nearest place on it that faces the same way, and how far that is"
        _, i = s.tree.query(P, k=k)
        best, out = np.full(len(P), 9.0), P.copy()
        for m in range(k):
            q = trimesh.triangles.closest_point(s.v[s.t[i[:, m]]], P)
            d = np.linalg.norm(q - P, axis=1) + np.where((s.n[i[:, m]] * n).sum(1) > 0.3, 0, 0.05)
            b = d < best
            best[b], out[b] = d[b], q[b]
        return out, best


class Form(Surface):
    "the hips of the woman's form, fine and round"

    def __init__(s):
        Y, a, b = limits()
        F = seat(F0, Y, a, b)
        t = TR[(armsF < 0.5)[TR].all(1)]
        t = t[(F[t][:, :, 1].max(1) > 0.55) & (F[t][:, :, 1].min(1) < 1.0)]
        u, i = np.unique(t, return_inverse=True)
        m = trimesh.Trimesh(F[u], i.reshape(-1, 3), process=False).subdivide_loop(iterations=2)
        super().__init__(np.asarray(m.vertices), np.asarray(m.faces))

    def middle(s, a, b, n):
        "n places along its middle line, from beside a in front, below the hips, to beside b"
        e = np.unique(np.sort(np.concatenate([s.t[:, [0, 1]], s.t[:, [1, 2]], s.t[:, [2, 0]]]), 1), axis=0)
        q = s.v[e]
        x = q[:, :, 0] - 1e-5
        q = q[x[:, 0] * x[:, 1] < 0]
        f = (1e-5 - q[:, 0, 0]) / (q[:, 1, 0] - q[:, 0, 0])
        p = np.unique(np.round(q[:, 0] + f[:, None] * (q[:, 1] - q[:, 0]), 5) * np.array([0, 1, 1]), axis=0)
        i, k = (p[np.linalg.norm(p - q, axis=1).argmin(), 2] for q in (a, b))
        # it runs steadily from front to back
        p = p[(p[:, 2] <= i) & (p[:, 2] >= k) & (p[:, 1] < a[1] + 0.02)]
        p = p[np.argsort(-p[:, 2])]
        d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
        return np.stack([np.interp(np.linspace(0, d[-1], n), d, p[:, k]) for k in range(3)], 1)


def meshed(b, side, middle):
    """An even mesh for the piece. It is spread out flat: along the middle line, and to the side as far as the border is
    from it. Gives where each corner is on the way from the border to the middle, its place on both, and the triangles."""
    wide = np.linalg.norm(side - middle, axis=1)
    s = np.r_[0, np.cumsum(np.maximum(np.linalg.norm(np.diff(middle, axis=0), axis=1), 0.35 * np.linalg.norm(np.diff(side, axis=0), axis=1)))]
    edge = np.c_[wide, s]
    edge[[0, -1], 0] = 0
    at = lambda y: np.interp(y, s, edge[:, 0])
    n = int(round(s[-1] / STEP))
    mid = np.c_[np.zeros(n - 1), np.linspace(0, s[-1], n + 1)[1:-1]]
    gx, gy = np.meshgrid(np.arange(1, int(wide.max() / STEP) + 2) * STEP, np.arange(1, int(s[-1] / STEP / 0.866) + 1))
    gx = gx - (gy % 2) * STEP / 2
    q = np.c_[gx.ravel(), gy.ravel() * STEP * 0.866]
    # not too close to the border
    u, w = edge[:-1], edge[1:] - edge[:-1]
    f = np.clip(((q[:, None] - u) * w).sum(2) / np.maximum((w * w).sum(1), 1e-12), 0, 1)
    d = np.linalg.norm(q[:, None] - u - f[..., None] * w, axis=2).min(1)
    q = q[(q[:, 0] < at(q[:, 1])) & (d > 0.55 * STEP) & (q[:, 0] > 0.55 * STEP)]
    P = np.concatenate([edge, mid, q])
    t = Delaunay(P).simplices
    c = P[t].mean(1)
    t = t[(c[:, 0] < at(c[:, 1])) & (c[:, 0] > 1e-7)]
    a = P[t]
    turn = np.cross(np.c_[a[:, 1] - a[:, 0], np.zeros(len(t))], np.c_[a[:, 2] - a[:, 0], np.zeros(len(t))])[:, 2]
    t = np.where((turn > 0)[:, None], t, t[:, ::-1])[np.abs(turn) > 1e-12]
    has = {tuple(sorted(e)) for k in t for e in ((k[0], k[1]), (k[1], k[2]), (k[2], k[0]))}
    lost = [i for i in range(len(b) - 1) if (i, i + 1) not in has]
    assert not lost, f"the piece lost its border at {lost}"
    col = np.interp(P[:, 1], s, np.arange(len(b)))
    col[: len(b)] = np.arange(len(b))
    # facing out, as the parts did that it takes the place of
    if not any((r[k], r[(k + 1) % 3]) == (1, 0) for r in t for k in range(3)):
        t = t[:, ::-1]
    way = 1 - P[:, 0] / np.maximum(at(P[:, 1]), 1e-9)
    way[: len(b)] = 0
    way[len(b) : len(b) + len(mid)] = 1
    return np.clip(way, 0, 1), col, t


def spread(way, col, side, middle):
    "a first shape of the piece: straight from the border to the middle"
    f = lambda p: np.stack([np.interp(col, np.arange(len(p)), p[:, k]) for k in range(3)], 1)
    return f(side) * (1 - way[:, None]) + f(middle) * way[:, None]


class Sheet:
    "both halves of the piece and of the skin around it, as one surface"

    def __init__(s, X, b, v, t, reach):
        "reach: how far from the border the skin around may move"
        s.X, s.nb = X, len(b)
        d = cKDTree(V[b]).query(V)[0]
        d = np.minimum(d, cKDTree(X[b]).query(X)[0])
        a = AROUND[((d < reach + 0.02) & ~GEN)[AROUND].all(1)]
        s.ids = np.unique(a)
        rm = np.full(len(X), -1)
        rm[s.ids] = np.arange(len(s.ids))
        A, k = both(np.concatenate([X[s.ids], v]), np.concatenate([rm[a], t + len(s.ids)]))
        A[len(s.ids) : len(s.ids) + s.nb] = X[b]
        A[len(A) // 2 + len(s.ids) :][: s.nb] = X[b] * mx
        _, first, s.inv = np.unique(np.round(A / 3e-5).astype(int), axis=0, return_index=True, return_inverse=True)
        s.inv = s.inv.ravel()
        k = s.inv[k]
        s.t = k[(k[:, 0] != k[:, 1]) & (k[:, 1] != k[:, 2]) & (k[:, 0] != k[:, 2])]
        s.P = A[first].copy()
        e = np.r_[d[s.ids], np.zeros(len(v))]
        s.free = np.r_[e, e][first] < reach
        s.own = np.zeros(len(s.P), bool)
        inner = np.arange(len(s.ids) + s.nb, len(s.ids) + len(v))
        s.own[s.inv[np.r_[inner, inner + len(A) // 2]]] = True

    def bend(s, free, goal, c, scale):
        "nearest to its goals, each as strong as c, with every bend spread over a length"
        L, ar = cot(s.P, s.t)
        ar = np.maximum(ar, np.median(ar) * 0.15)
        K = (L @ sp.diags(1 / ar) @ L * scale**4 + sp.diags(ar * c)).tocsc()
        q = sla.splu(K[free][:, free].tocsc())
        r = (ar * c)[free, None] * goal[free] - K[free][:, ~free] @ s.P[~free]
        s.P[free] = np.stack([q.solve(r[:, k]) for k in range(3)], 1)

    def lay(s, form, middle, goal, scales):
        "drawn onto the form, more and more closely"
        mid = s.inv[len(s.ids) + middle]
        for k, scale in enumerate(scales):
            g, e = form.near(s.P, welded(s.P, s.t))
            c = np.where(e > 0.03, 0, 1 / (1 + (e / 0.004) ** 2))
            if k < 6:
                g[mid], c[mid] = goal, 4
            s.bend(s.free, g, c, scale)
        _, e = form.near(s.P, welded(s.P, s.t))
        print("sheet off the form mm: middle", round(np.median(e[s.free]) * 1000, 2), "95%", round(np.quantile(e[s.free], 0.95) * 1000, 2))

    def parts(s):
        "the skin of the whole body with its new places, and the piece"
        A = s.P[s.inv]
        X = s.X.copy()
        X[s.ids] = A[: len(s.ids)]
        X[np.abs(V[:, 0]) < 1e-5, 0] = 0
        v = A[len(s.ids) : len(s.inv) // 2].copy()
        v[np.maximum(v[:, 0], 0) < 1e-4, 0] = 0
        return X, v

    def normals(s):
        return welded(s.P, s.t)[s.inv][len(s.ids) : len(s.inv) // 2]


def piece(X):
    """The skin X of the whole body laid onto the form around the piece, and the piece: its border, its triangles, its
    corners in her and where the field is to find them in the man; and all of it as one surface"""
    form = Form()
    b = border()
    side = X[b]
    goal = form.middle(side[0], side[-1], len(b))
    way, col, t = meshed(b, side, goal)
    print("piece", len(way), "corners", len(t), "triangles")
    middle = np.where(way >= 1)[0]
    first = spread(way, col, side, goal)
    s = Sheet(X, b, first, t, REACH)
    s.bend(s.own & ~np.isin(np.arange(len(s.P)), s.inv[len(s.ids) + middle]), s.P, np.zeros(len(s.P)), 0.02)
    s.lay(form, middle, first[middle], (0.02, 0.014, 0.010) + (0.008,) * 12 + (0.006,) * 12)
    Y, v = s.parts()
    # In the man it spans the gap that his parts leave, just as smoothly
    side = V[b]
    line = np.stack([np.interp(np.linspace(0, 1, len(b)), [0, 1], side[[0, -1], k]) for k in range(3)], 1)
    h = Sheet(V, b, spread(way, col, side, line), t, 0)
    h.bend(h.own, h.P, np.zeros(len(h.P)), 0.02)
    return Y, dict(b=b, v=v, t=t, h=h.parts()[1], n=s.normals()), Surface(s.P, s.t)


def settled(g, P, Q, c, zone, Y, p, sheet):
    "the field g, which takes P to Q, changed so that the skin of this zone lies on the sheet; places may glide along it"
    own = np.arange(len(p["b"]), len(p["v"]))
    at, to = np.r_[V[zone], p["h"][own]], np.r_[Y[zone], p["v"][own]]
    # close together as they are, they count for more
    c = np.r_[c, np.full(len(at), 8.0)]
    for k in range(4):
        g = field.solve(np.r_[P, at], np.r_[Q, to], c, lam=0.015, steps=(0.008,), start=g, verbose=False, its=160, tol=5e-4)
        n = np.r_[welded(*both(g(V), AROUND))[zone], p["n"][own]]
        to, e = sheet.near(g(at), n)
        print("between the legs: off the sheet mm", round(np.median(e) * 1000, 2), "95%", round(np.quantile(e, 0.95) * 1000, 2), flush=True)
    return g


def along(v, t, border, off):
    "every corner of the piece moved as the border around it is"
    L, _ = cot(v, t)
    free = np.arange(len(v)) >= border
    q = sla.splu(L.tocsc()[free][:, free].tocsc())
    more = np.r_[off, np.stack([q.solve(-(L.tocsr()[free][:, ~free] @ off[:, k])) for k in range(3)], 1)]
    more[v[:, 0] == 0, 0] = 0
    return v + more


def fitted(g, P, Q, c):
    """The field g, which takes P to Q, with the skin between the legs laid onto the form, and the piece that goes there.
    The skin around ends up on the sheet, or a hair's breadth off it, but not each corner at its own place there: the
    piece glides along."""
    zone = near_border()
    Y, p, sheet = piece(g(V))
    g = settled(g, P, Q, c, zone, Y, p, sheet)
    X = g(V)
    X[np.abs(V[:, 0]) < 1e-5, 0] = 0
    v, b, t = p["v"], p["b"], p["t"]
    e, inner = len(b), np.arange(len(v)) >= len(b)
    v = along(v, t, e, X[b] - v[:e])
    for k in range(3):
        on, _ = sheet.near(v, p["n"])
        on[v[:, 0] == 0, 0] = 0
        v = np.where(inner[:, None], on, v)
    on, d = sheet.near(X[b], p["n"][:e])
    v[:e] = on
    v = along(v, t, e, X[b] - on)
    v[:e] = X[b]
    v[inner, 0] = np.maximum(v[inner, 0], 0)
    # what has shrunk to a line on the middle is none
    p["t"] = t = t[(v[t][:, :, 0] > 0).any(1)]
    p["v"], p["n"] = v, welded(*both(v, t))[: len(v)]
    f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    print("edge off the sheet by up to mm", round(d.max() * 1000, 2), "turned over:", int(((f * p["n"][t[:, 0]]).sum(1) < 0).sum()), "piece from", v.min(0).round(3), "to", v.max(0).round(3))
    return g, p


def near_border():
    "corners of the skin that give way to the piece"
    return np.where((cKDTree(V[border_ids()]).query(V)[0] < REACH) & ~GEN)[0]


if __name__ == "__main__":
    # Room was made in the skin since; here it settles once more
    g = field.load(f"{HIS}/OUT.npz")
    X = g(V)
    rest = np.ones(len(V), bool)
    rest[near_border()] = False
    idx = np.where(rest & ~GEN)[0]
    g, p = fitted(g, V[idx], X[idx], np.ones(len(idx)))
    e = np.linalg.norm(g(V[rest & ~GEN]) - X[rest & ~GEN], axis=1)
    print("elsewhere moved by mm: 95%", round(np.quantile(e, 0.95) * 1000, 3), "worst", round(e.max() * 1000, 2))
    field.save(g, f"{HIS}/OUT.npz")
    np.save(f"{HIS}/skin_f.npy", g(V))
    np.savez(f"{HIS}/patch.npz", **p)
