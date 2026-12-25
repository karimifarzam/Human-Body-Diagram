# Step 7, and again after step 8. The skin between the legs, smooth, where the man has parts of his own.
from paths import HIS
from surface import *
import collections
from scipy.spatial import cKDTree
import scipy.sparse as sp, scipy.sparse.linalg as sla


def border():
    t = T[GEN[T].all(1)]
    e = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    s = np.sort(e, 1)
    u, c = np.unique(s, axis=0, return_counts=True)
    b = u[c == 1]
    nb = collections.defaultdict(list)
    for a, d in b:
        nb[a].append(d)
        nb[d].append(a)
    # walk along the side border, from its upper end on the middle to its lower end
    side = [a for a in nb if V[a, 0] > 1e-4 or any(V[x, 0] > 1e-4 for x in nb[a])]
    ends = [a for a in side if V[a, 0] <= 1e-4]
    ends.sort(key=lambda a: -V[a, 1])
    path = [ends[0]]
    prev = None
    while True:
        n = [x for x in nb[path[-1]] if x != prev and (V[x, 0] > 1e-4 or x in ends[1:]) and x not in path]
        if not n:
            break
        prev = path[-1]
        path.append(n[0])
        if path[-1] in ends[1:]:
            break
    return np.array(path)


# The area around the man's genitals, relaxed to a plain surface: where its skin lies in a woman


def relaxed(own, F=None, reach=0.034):
    b = border_ids()
    d, _ = cKDTree(V[b]).query(V)
    free = (d < reach) | GEN
    P = np.concatenate([own, own * mx])[FIRST]
    f = np.concatenate([free, free])[FIRST]
    # only the triangles around the free part
    keep = f.copy()
    for _ in range(3):
        keep[np.unique(TW[keep[TW].any(1)])] = True
    t = TW[keep[TW].all(1)]
    ids = np.unique(t)
    rm = np.full(len(P), -1)
    rm[ids] = np.arange(len(ids))
    t = rm[t]
    Q = P[ids].copy()
    fr = f[ids]
    L, ar = cot(np.concatenate([V, V * mx])[FIRST][ids], t, False)
    K = (L @ sp.diags(1 / np.maximum(ar, np.median(ar) * 0.2)) @ L).tocsc()
    a = K[fr][:, fr].tocsc()
    r = -K[fr][:, ~fr] @ Q[~fr]
    s = sla.splu(a)
    Q[fr] = np.stack([s.solve(r[:, k]) for k in range(3)], 1)
    R = P.copy()
    R[ids] = Q
    return R[INV], free, d


def border_ids():
    t = T[GEN[T].any(1) & ~GEN[T].all(1)]
    t2 = T[GEN[T].all(1)]
    e = np.concatenate([t2[:, [0, 1]], t2[:, [1, 2]], t2[:, [2, 0]]])
    s = np.sort(e, 1)
    u, c = np.unique(s, axis=0, return_counts=True)
    q = np.unique(u[c == 1])
    return q[V[q, 0] > 1e-4]


def cot(A, t, uniform):
    n = len(A)
    I = []
    K = []
    Wc = []
    for k in range(3):
        i, j, o = t[:, (k + 1) % 3], t[:, (k + 2) % 3], t[:, k]
        u, v = A[i] - A[o], A[j] - A[o]
        c = (
            np.ones(len(t))
            if uniform
            else np.clip(np.einsum("ij,ij->i", u, v) / np.maximum(np.linalg.norm(np.cross(u, v), axis=1), 1e-12), 0.05, 4) / 2
        )
        I.append(i)
        K.append(j)
        Wc.append(c)
    I, K, Wc = map(np.concatenate, (I, K, Wc))
    G = sp.coo_matrix((np.r_[Wc, Wc], (np.r_[I, K], np.r_[K, I])), (n, n)).tocsr()
    d = np.asarray(G.sum(1)).ravel()
    L = sp.diags(d) - G
    ar = np.zeros(n)
    f = np.linalg.norm(np.cross(A[t[:, 1]] - A[t[:, 0]], A[t[:, 2]] - A[t[:, 0]]), axis=1) / 6
    for k in range(3):
        np.add.at(ar, t[:, k], f)
    if uniform:
        ar[:] = 1
    return L, np.maximum(ar, 1e-10)


def closest2(P, v, t, k=24):
    import trimesh

    c = v[t].mean(1)
    _, i = cKDTree(c).query(P, k=k)
    best = np.full(len(P), 9.0)
    bi = np.zeros(len(P), int)
    bw = np.zeros((len(P), 3))
    for j in range(k):
        q = trimesh.triangles.closest_point(v[t[i[:, j]]], P)
        d = np.linalg.norm(q - P, axis=1)
        b = trimesh.triangles.points_to_barycentric(v[t[i[:, j]]], q)
        b = np.where(np.isfinite(b), b, 1 / 3)
        u = d < best
        best[u] = d[u]
        bi[u] = i[u, j]
        bw[u] = b[u]
    return bi, np.clip(bw, 0, 1)


def make(X, rows=12):
    R_, _, _ = relaxed(X)
    b = border()
    g = np.where(GEN)[0]
    rm = np.full(len(V), -1)
    rm[g] = np.arange(len(g))
    t = rm[T[GEN[T].all(1)]]
    ids = np.unique(t)
    m2 = np.full(len(g), -1)
    m2[ids] = np.arange(len(ids))
    t = m2[t]
    g = g[ids]
    Rg = R_[g].copy()
    Rg[np.isin(g, b)] = X[g[np.isin(g, b)]]
    pos = {int(a): i for i, a in enumerate(g)}
    # the other side of the half: the middle line, in order from top to bottom
    e = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    s = np.sort(e, 1)
    u, c = np.unique(s, axis=0, return_counts=True)
    B = u[c == 1]
    nb = collections.defaultdict(list)
    for a, d in B:
        nb[a].append(d)
        nb[d].append(a)
    side = [pos[int(a)] for a in b]
    path = [side[0]]
    prev = side[1]
    while path[-1] != side[-1]:
        n = [x for x in nb[path[-1]] if x != prev and x not in path[-3:]]
        if not n:
            break
        prev = path[-1]
        path.append(n[0])
        if len(path) > 3000:
            break
    f = lambda p: (lambda d: np.r_[0, np.cumsum(d)] / max(d.sum(), 1e-9))(np.linalg.norm(np.diff(Rg[p], axis=0), axis=1))
    us, um = f(side), f(path)
    print("border", len(side), "middle", len(path))
    L, _ = cot(Rg, t, False)
    n = len(Rg)
    fixed = np.zeros(n, bool)
    val = np.zeros((n, 2))
    val[side, 0] = us
    val[path, 0] = um
    val[path, 1] = 1
    val[side, 1] = 0
    val[side[0], 1] = 0.5
    val[side[-1], 1] = 0.5
    fixed[side] = True
    fixed[path] = True
    fr = ~fixed
    sol = sla.splu(L.tocsc()[fr][:, fr].tocsc())
    r = -L.tocsr()[fr][:, fixed] @ val[fixed]
    val[fr] = np.stack([sol.solve(r[:, k]) for k in range(2)], 1)
    q = np.c_[val, np.zeros(n)]
    S_, Rr = np.meshgrid(us, np.linspace(0, 1, rows))
    S_ = S_.copy()
    P = np.c_[S_.ravel(), Rr.ravel(), np.zeros(S_.size)]
    bi, bw = closest2(P, q, t)
    v = np.einsum("nk,nkj->nj", bw, Rg[t[bi]])
    N_ = len(b)
    v[:N_] = X[b]
    v[0::N_] = X[b[0]]
    v[N_ - 1 :: N_] = X[b[-1]]
    v[-N_:, 0] = 0
    v[:, 0] = np.maximum(v[:, 0], 0)
    tt = []
    for i in range(rows - 1):
        for j in range(N_ - 1):
            a = i * N_ + j
            tt += [[a, a + 1, a + N_], [a + 1, a + N_ + 1, a + N_]]
    tt = np.array(tt)
    return b, v, tt, (Rg, t)


def finish(X, b, v, t, its=6):
    "a last smoothing together with the skin around it"
    nb = len(b)
    S = T[~GEN[T].any(1)]
    nw = np.zeros(INV.max() + 1, bool)
    nw[INV[b]] = True
    for _ in range(4):
        nw[INV[np.unique(S[nw[INV[S]].any(1)])]] = True
    near = nw[INV] & ~GEN
    ring = S[near[S].all(1)]
    ids = np.unique(ring)
    rm = np.full(len(X), -1)
    rm[ids] = np.arange(len(ids))
    o = len(v)
    A_ = np.concatenate([v, X[ids]])
    t1 = np.concatenate([t, rm[ring] + o])
    full = np.concatenate([A_, A_ * mx])
    tt = np.concatenate([t1, t1[:, ::-1] + len(A_)])
    key = np.round(full / 3e-5).astype(int)
    _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
    inv = inv.ravel()
    P = full[first].copy()
    tt = inv[tt]
    tt = tt[(tt[:, 0] != tt[:, 1]) & (tt[:, 1] != tt[:, 2]) & (tt[:, 0] != tt[:, 2])]
    fixed = np.ones(len(P), bool)
    fixed[inv[np.arange(nb, o)]] = False
    fixed[inv[len(A_) + np.arange(nb, o)]] = False
    fixed[inv[np.arange(nb)]] = True
    fixed[inv[np.arange(o, len(A_))]] = True
    free = ~fixed
    for it in range(its):
        L, ar = cot(P, tt, False)
        K = (L @ sp.diags(1 / np.maximum(ar, np.median(ar) * 0.3)) @ L).tocsc()
        s = sla.splu(K[free][:, free].tocsc())
        r = -K[free][:, fixed] @ P[fixed]
        Q = P.copy()
        Q[free] = np.stack([s.solve(r[:, k]) for k in range(3)], 1)
        P = 0.5 * P + 0.5 * Q
    nn = vnormals(P, tt)
    i = inv[np.arange(o)]
    w = P[i].copy()
    w[:, 0] = np.maximum(w[:, 0], 0)
    a = np.linalg.norm(np.cross(w[t[:, 1]] - w[t[:, 0]], w[t[:, 2]] - w[t[:, 0]]), axis=1)
    return w, t[a > 1e-10], nn[i]


if __name__ == "__main__":
    X = np.load(f"{HIS}/skin_f.npy")
    b, v, t, _ = make(X)
    v, t, n = finish(X, b, v, t)
    # a groove between the thighs, so that what ends there does so at its right depth
    N_ = len(b)
    G = v.reshape(-1, N_, 3)
    r = np.linspace(0, 1, len(G))
    bump = r**2 * (3 - 2 * r)
    z = G[-1, :, 2]
    sm_ = lambda x, a, b_: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b_ - a), 0, 1))
    along = sm_(z, -0.0045, 0.004) * (1 - sm_(z, 0.022, 0.043))
    lift = np.maximum(0.7300 - G[-1, :, 1], 0) * along
    from scipy.ndimage import gaussian_filter1d as gf

    lift = gf(lift, 2.5, mode="nearest")
    G = G.copy()
    G[..., 1] += bump[:, None] * lift[None]
    v = G.reshape(-1, 3)
    mir = np.concatenate([v, v * mx])
    tt = np.concatenate([t, t[:, ::-1] + len(v)])
    key = np.round(mir / 2e-6).astype(int)
    _, inv = np.unique(key, axis=0, return_inverse=True)
    inv = inv.ravel()
    f = np.cross(mir[tt[:, 1]] - mir[tt[:, 0]], mir[tt[:, 2]] - mir[tt[:, 0]])
    acc = np.zeros((inv.max() + 1, 3))
    [np.add.at(acc, inv[tt[:, k]], f) for k in range(3)]
    nn = acc[inv][: len(v)]
    nn /= np.linalg.norm(nn, axis=1, keepdims=True) + 1e-12
    n = nn * np.sign((nn * n).sum(1).mean())
    print("groove lifted by mm", (lift * 1000).round(0)[::6])
    if (vnormals(v, t) * n).sum() < 0:
        t = t[:, ::-1]
    # normals of the skin around, added up over the pieces that meet there
    S = T[~GEN[T].any(1)]
    f = np.cross(X[S[:, 1]] - X[S[:, 0]], X[S[:, 2]] - X[S[:, 0]])
    acc = np.zeros((INV.max() + 1, 3))
    [np.add.at(acc, INV[S[:, k]], f) for k in range(3)]
    out = acc[INV[b]]
    out /= np.linalg.norm(out, axis=1, keepdims=True) + 1e-12
    (0 if (n[: len(b)] * out).sum() > 0 else (n.__imul__(-1), t.__setitem__(slice(None), t[:, ::-1].copy())))
    print("normals agree with the skin around:", round(float((n[: len(b)] * out).sum(1).mean()), 3))
    np.savez(f"{HIS}/patch.npz", b=b, v=v, t=t, n=n)
    print(len(v), len(t), v.min(0).round(3), v.max(0).round(3))
    print("middle line", v[-len(b) :][::9].round(4).tolist())
