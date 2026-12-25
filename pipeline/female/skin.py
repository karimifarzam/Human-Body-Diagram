# Step 6. The skin of a woman: ours drawn onto her form.
from paths import HIS
from surface import *
from scipy.spatial import cKDTree
import time

R = pickle.load(open(f"{HIS}/mhm.pkl", "rb"))


def subdivide(v, t, n=2):  # finer and rounder copy of the form (Loop)
    u, i = np.unique(t, return_inverse=True)
    m = trimesh.Trimesh(v[u], i.reshape(-1, 3), process=False)
    m = m.subdivide_loop(iterations=n)
    return np.asarray(m.vertices), np.asarray(m.faces)


def closest_on(P, v, t, k=12):
    "nearest place on a mesh: triangle and weights"
    c = v[t].mean(1)
    tr = cKDTree(c)
    _, i = tr.query(P, k=k)
    best = np.full(len(P), 9.0)
    bi = np.zeros(len(P), int)
    bw = np.zeros((len(P), 3))
    for j in range(k):
        q = trimesh.triangles.closest_point(v[t[i[:, j]]], P)
        d = np.linalg.norm(q - P, axis=1)
        b = trimesh.triangles.points_to_barycentric(v[t[i[:, j]]], q)
        u = d < best
        best[u] = d[u]
        bi[u] = i[u, j]
        bw[u] = b[u]
    return bi, bw, best


def spread_add(q):  # averaged over neighbours, so that no step shows
    e = np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]])
    w = FIRST
    n = len(FIRST)
    f = np.zeros(n)
    f = np.r_[q, q][FIRST]
    i = np.concatenate([TW[:, [0, 1]], TW[:, [1, 2]], TW[:, [2, 0]]])
    G = sp.coo_matrix((np.ones(2 * len(i)), (np.r_[i[:, 0], i[:, 1]], np.r_[i[:, 1], i[:, 0]])), (n, n)).tocsr()
    G = sp.diags(1 / np.maximum(np.asarray(G.sum(1)).ravel(), 1)) @ G
    for _ in range(60):
        f = 0.5 * f + 0.5 * (G @ f)
    return f[INV]


def aim(q, n, tree, FV, FN, k=16, far=0.045):
    "where the target form lies along the normal of each point"
    d, i = tree.query(q, k=k)
    c = np.einsum("nkj,nj->nk", FN[i], n)
    s = np.where(c > 0.35, d, 9)
    b = s.argmin(1)
    r = np.arange(len(q))
    ok = s[r, b] < far
    w = FV[i[r, b]]
    m = FN[i[r, b]]
    # plane of the nearest place, met along the point's own normal
    den = np.einsum("ij,ij->i", n, m)
    h = np.einsum("ij,ij->i", w - q, m) / np.maximum(den, 0.35)
    near = q + n * h[:, None]
    return near, ok


if __name__ == "__main__":
    t0 = time.time()
    Y, a, b = limits()
    F = seat(F0, Y, a, b)
    c0 = F[8451].copy()
    F = F - np.array([0.0125, 0, 0]) * np.exp(-(((F - c0) / np.array([0.054, 0.066, 0.075])) ** 2).sum(1))[:, None]
    print("nipple from", c0.round(4), "to", F[8451].round(4))
    armfree = (armsF < 0.5) & (F0[:, 1] < 1.50)
    tk = TR[armfree[TR].all(1)]
    tk = tk[(F[tk][:, :, 0].max(1) > -0.02)]
    FV, FT = subdivide(F, tk)
    FN = vnormals(FV, FT)
    tree = cKDTree(FV)
    print("form", len(FV), round(time.time() - t0, 1))
    # what follows the form, and what keeps to our own shape
    y, x, z = S0[:, 1], S0[:, 0], S0[:, 2]
    fr = sm(z, -0.02, 0.04)
    w = sm(y, 0.075, 0.13) * (fr * (1 - sm(y, 1.245, 1.300)) + (1 - fr) * (1 - sm(y, 1.17, 1.26)))
    w = np.where(armN, 0, w)
    chest = blob([0.105, 1.275, 0.12], [0.075, 0.065, 0.06])
    side = sm(x, 0.135, 0.165) * sm(y, 1.08, 1.16)
    w = w * (1 - side)
    w[GEN] = 0
    kneefoot = 1 - 0.35 * np.exp(-(((y - 0.42) / 0.04) ** 2))
    w *= kneefoot
    # our own shape: softer relief and a thin added layer
    keep = np.clip(sm(V[:, 1], 1.43, 1.49) + np.where(armN, 1 - sm(V[:, 1], 0.85, 0.89), 0) + 1 - sm(V[:, 1], 0.07, 0.11), 0, 1) ** 2
    S1 = fair(S0, 0.016, keep)
    soft = S1 + 0.45 * (S0 - S1)
    n0 = vnormals(soft, T)
    arm = armN * 1.0
    fair1 = lambda q, sc: fair(np.c_[q, q, q], sc, np.zeros(len(q)))[:, 0]
    add = np.full(len(V), 0.0035)
    upper = sm(V[:, 1], 1.05, 1.16)
    add = np.where(armN, 0.0022 + 0.0036 * upper, add)
    shoulder = blob([0.18, 1.40, -0.03], [0.06, 0.05, 0.07])
    add = add * (1 - 0.35 * shoulder)
    hand = np.where(armN, 1 - sm(V[:, 1], 0.845, 0.90), 0)
    foot = 1 - sm(V[:, 1], 0.065, 0.13)
    head = sm(V[:, 1], 1.40, 1.50)
    cheek = 0.0018 * blob([0.045, 1.553, 0.058], [0.022, 0.022, 0.03])
    add *= 1 - 0.9 * blob([0.165, 1.235, -0.035], [0.035, 0.055, 0.07])
    add = add * (1 - hand) * (1 - foot) * (1 - head) + 0.0004 * hand + 0.0005 * foot + head * (0.0006 + cheek)
    add = np.clip(spread_add(add), 0, 0.02)
    smooth_add = add
    own = soft + n0 * smooth_add[:, None]
    print("own shape", round(time.time() - t0, 1))
    # the chest: matched by meaning through the fitted man of the same mesh
    M = R["M"].copy()
    nip = np.array([0.1165, 1.279, 0.122])
    nM = M[8451]
    mt = TR[(M[TR][:, :, 0].max(1) > -0.02) & armfree[TR].all(1)]
    near = np.where((chest > 0.02) & ~armN)[0]
    g = np.exp(-(((V[near] - nip) / 0.06) ** 2).sum(1))[:, None]
    q = V[near] - (nip - nM) * g
    bi, bw, _ = closest_on(q, M, mt)
    start = np.einsum("nk,nkj->nj", bw, F[mt[bi]])
    P = V
    idx = spread_idx = np.random.default_rng(0).permutation(len(V))[:70000]
    idx = np.unique(np.r_[idx, near[::2], np.where(region("Umbilicus", "Gluteal fold", "Inframammary region"))[0]])
    from groin import relaxed, border_ids

    zone = (cKDTree(V[border_ids()]).query(V)[0] < 0.034) & ~GEN
    idx = idx[~GEN[idx] & ~zone[idx]]
    zi = np.where(zone)[0]
    tgt = own.copy()
    ch = (sm(chest, 0.04, 0.6) * w)[near][:, None]
    tgt[near] = tgt[near] * (1 - ch) + start * ch
    g = field.solve(P[idx], tgt[idx], lam=0.05, steps=(0.032, 0.016, 0.008), verbose=False)
    for it, (lam, pull) in enumerate(((0.3, 0.5), (0.2, 0.7), (0.12, 0.9), (0.08, 1), (0.05, 1), (0.03, 1), (0.02, 1))):
        X = g(V)
        n = vnormals(X, T)
        near_, ok = aim(X[idx], n[idx], tree, FV, FN)
        wi = (w[idx] * ok)[:, None] * pull
        cb = (sm(chest[idx], 0.02, 0.6) * w[idx])[:, None]
        base = X[idx] * cb + own[idx] * (1 - cb)
        t2 = base * (1 - wi) + near_ * wi
        c = np.where(ok | (w[idx] < 0.05), 1.0, 0.05)
        g = field.solve(P[idx], t2, c, lam=lam, steps=(0.008,), start=g, verbose=False, its=140, tol=5e-4)
        e = np.linalg.norm(g(P[idx]) - t2, axis=1)
        print(
            it,
            "off the form mm: middle",
            round(np.median(e) * 1000, 2),
            "95%",
            round(np.quantile(e, 0.95) * 1000, 2),
            "matched",
            round(ok[w[idx] > 0.5].mean(), 3),
            round(time.time() - t0, 1),
            flush=True,
        )
    R_, _, _ = relaxed(g(V))
    g = field.solve(np.r_[P[idx], P[zi]], np.r_[t2, R_[zi]], np.r_[c, np.ones(len(zi))], lam=0.015, steps=(0.008,), start=g, verbose=False)
    e = np.linalg.norm(g(P[zi]) - R_[zi], axis=1)
    print("between the legs: off mm", round(np.median(e) * 1000, 2), round(np.quantile(e, 0.95) * 1000, 2))
    field.save(g, f"{HIS}/OUT0.npz")
    X = g(V)
    np.save(f"{HIS}/skin_f.npy", X)
