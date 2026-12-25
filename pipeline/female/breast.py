# The left breast: fat, gland, ducts, bands, vessels and lymph paths between the chest wall and the skin (the right one mirrors it)
from paths import HIS
from vessels import *
from fit import our_skin
from scipy.ndimage import gaussian_filter, map_coordinates

TURN = np.radians(25)
E1 = A(np.cos(TURN), 0, -np.sin(TURN))
E2 = A(0, 1, 0)
E3 = A(np.sin(TURN), 0, np.cos(TURN))
R3 = np.stack([E1, E2, E3])  # across, up, out of the chest
A0, A1, B0, B1, ST = -0.045, 0.150, 1.075, 1.300, 0.001
BP = ["Breast", "Regions of thorax"]
GL = ["Mammary gland"] + BP


def heights(ms):
    "highest place over each point of the grid"
    na, nb = int((A1 - A0) / ST) + 1, int((B1 - B0) / ST) + 1
    H = np.full(na * nb, -9.0)
    rng = np.random.default_rng(1)
    for v, t in ms:
        q = v @ R3.T
        k = (q[:, 0] > A0 - 0.02) & (q[:, 0] < A1 + 0.02) & (q[:, 1] > B0 - 0.02) & (q[:, 1] < B1 + 0.02) & (q[:, 2] > -0.03)
        t = t[k[t].all(1)]
        if not len(t):
            continue
        P = q[t]
        ar = np.abs((P[:, 1, 0] - P[:, 0, 0]) * (P[:, 2, 1] - P[:, 0, 1]) - (P[:, 2, 0] - P[:, 0, 0]) * (P[:, 1, 1] - P[:, 0, 1])) / 2
        c = np.ceil(ar / ST**2 * 7 + 4).astype(int)
        i = np.repeat(np.arange(len(t)), c)
        r = rng.random((len(i), 2))
        f = r.sum(1) > 1
        r[f] = 1 - r[f]
        s = P[i, 0] + r[:, :1] * (P[i, 1] - P[i, 0]) + r[:, 1:] * (P[i, 2] - P[i, 0])
        x = np.round((s[:, 0] - A0) / ST).astype(int)
        y = np.round((s[:, 1] - B0) / ST).astype(int)
        ok = (x >= 0) & (x < na) & (y >= 0) & (y < nb)
        np.maximum.at(H, x[ok] * nb + y[ok], s[ok, 2])
    return H.reshape(na, nb)


class Mound:
    def __init__(s):
        V, T, N = our_skin()
        X = np.load(f"{HIS}/skin_f.npy")
        s.X = X
        s.T = T
        HS = heights([(X, T)])
        W = []
        for p in m.parts:
            if p["s"] not in ("muscle", "fascia", "bone", "joint") or not p["v"][1]:
                continue
            v = m.v(p)
            if v[:, 1].min() > 1.44 or v[:, 1].max() < 1.15 or v[:, 2].max() < 0.03:
                continue
            v = IN(v)
            W.append((v, m.t(p)))
            if p["x"]:
                W.append((v * mx, m.t(p)))
        HW = heights(W)
        fill = lambda H: np.where(H < -1, np.nan, H)
        for k, H in enumerate((HS, HW)):
            g = fill(H)
            bad = np.isnan(g)
            w = (~bad).astype(float)
            g0 = np.where(bad, 0, g)
            g = np.where(bad, gaussian_filter(g0, 4) / np.maximum(gaussian_filter(w, 4), 1e-6), g)
            (setattr(s, "hs", gaussian_filter(g, 1.0)) if k == 0 else setattr(s, "hw", gaussian_filter(g, 3.5)))
        n = vnormals(X, T)
        mam = np.isin(np.array(N), ["Mammary region"])
        q = X[mam]
        i = np.where(mam)[0][q[:, 2].argmax()]
        s.tip = X[i]
        near = np.linalg.norm(X - s.tip, axis=1)
        ring = (near > 0.010) & (near < 0.022)
        s.axis = unit(n[ring].mean(0))
        s.axis = s.axis if s.axis @ E3 > 0 else -s.axis
        c = X[ring].mean(0)
        s.nip = s.tip
        s.ta, s.tb, s.th = s.tip @ R3.T
        print(
            "nipple",
            s.tip.round(4),
            "axis",
            s.axis.round(3),
            "space at the nipple mm",
            round((s.at(s.hs, s.ta, s.tb) - s.at(s.hw, s.ta, s.tb)) * 1000, 1),
        )
        # the outline: from the second to the sixth rib, breastbone to the side, with a tail toward the armpit
        a = A0 + ST * np.arange(s.hs.shape[0])[:, None]
        b = B0 + ST * np.arange(s.hs.shape[1])[None]
        ca, cb = s.ta - 0.010, s.tb + 0.012
        dx, dy = a - ca, b - cb
        r = np.sqrt((dx / np.where(dx < 0, 0.0570, 0.0640)) ** 2 + (dy / np.where(dy < 0, 0.0500, 0.0620)) ** 2)
        u_, v_ = (dx - 0.044) * 0.66 + (dy - 0.040) * 0.75, -(dx - 0.044) * 0.75 + (dy - 0.040) * 0.66
        tail = np.sqrt((u_ / 0.040) ** 2 + (v_ / 0.027) ** 2)
        k = 0.24
        f = -k * np.log(np.exp(-r / k) + np.exp(-tail / k))
        s.f = f
        s.mask = 1 - sm(f, 0.80, 1.10)
        s.ca, s.cb = ca, cb

    def at(s, G, a, b):
        return map_coordinates(
            G, [(np.asarray(a, float).ravel() - A0) / ST, (np.asarray(b, float).ravel() - B0) / ST], order=1, mode="nearest"
        ).reshape(np.shape(a))

    def world(s, a, b, h):
        return np.stack(np.broadcast_arrays(a, b, h), -1) @ R3

    def put(s, a, b, f):
        "a place by share of the way from the chest wall to the skin"
        lo = s.at(s.hw, a, b) + 0.0008
        hi = s.at(s.hs, a, b) - 0.0022
        return s.world(a, b, lo + (hi - lo) * f)


M = Mound()
_o = np.cross(M.X[M.T[:, 1]] - M.X[M.T[:, 0]], M.X[M.T[:, 2]] - M.X[M.T[:, 0]])
_n = np.zeros_like(M.X)
[np.add.at(_n, M.T[:, k], _o) for k in range(3)]
_n = unit(_n)
_n = _n if _n[np.linalg.norm(M.X - M.tip, axis=1) < 0.03].mean(0) @ E3 > 0 else -_n
_near = np.where(np.linalg.norm(M.X - M.tip, axis=1) < 0.16)[0]
_t = cKDTree(M.X[_near])


def under(q):
    "how far under the skin of the chest"
    d, i = _t.query(q, k=6)
    i = _near[i]
    return np.median(-((np.asarray(q)[..., None, :] - M.X[i]) * _n[i]).sum(-1), -1), unit(_n[i].mean(-2))


def press(v, least):
    "whatever comes too near the skin is drawn in"
    for _ in range(6):
        e, n = under(v)
        b = np.maximum(least - e, 0)
        if b.max() <= 0:
            break
        v = v - n * b[:, None]
    return v


_g = M.world(A0 + ST * np.arange(M.hw.shape[0])[:, None], B0 + ST * np.arange(M.hw.shape[1])[None], M.hw).reshape(-1, 3)
_k = cKDTree(_g[:, :2])


def wall(x, y):
    "the place on the chest wall seen straight from the front"
    d, i = _k.query([x, y], k=12)
    return _g[i[_g[i, 2].argmax()]]


def fat():
    "lobules of fat: grooves between cells"
    g = 0.00125
    a = np.arange(A0 + 0.004, A1 - 0.004, g)
    b = np.arange(B0 + 0.004, B1 - 0.004, g)
    AA, BB = np.meshgrid(a, b, indexing="ij")
    lo, hi = M.at(M.hw, AA, BB) + 0.0004, M.at(M.hs, AA, BB) - 0.0022
    w = M.at(M.mask, AA, BB)
    rng = np.random.default_rng(3)
    q = []
    miss = 0
    while len(q) < 235:
        c = np.array([rng.uniform(a[0], a[-1]), rng.uniform(b[0], b[-1])])
        if all(np.hypot(*(c - x)) > 0.0102 for x in q):
            q.append(c)
        else:
            miss = miss + 1 if q else 0
            if miss > 9000:
                break
    q = np.array(q)
    warp = 0.0021 * np.stack(
        [np.sin(BB * 430 + 1.3 + 2 * np.sin(AA * 210)) + np.sin(AA * 190), np.cos(AA * 390 + 0.4 + 2 * np.sin(BB * 230)) + np.sin(BB * 170 + 2)], -1
    )
    d, _ = cKDTree(q).query(np.stack([AA, BB], -1) + warp, k=2)
    e = d[..., 1] - d[..., 0]
    bump = 1 - (1 - np.clip(e / 0.0068, 0, 1)) ** 2.4
    near = np.hypot(AA - M.ta, BB - M.tb)
    bump = bump * sm(near, 0.004, 0.016) + (1 - sm(near, 0.004, 0.016))
    top = lo + (hi - lo) * w - 0.0019 * (1 - bump) * sm(w, 0.05, 0.5) - 0.0024 * (1 - sm(w, 0, 0.09))
    keep = w > 0.0015
    n = AA.shape
    id_ = np.arange(AA.size).reshape(n)
    c = keep[:-1, :-1] | keep[1:, :-1] | keep[:-1, 1:] | keep[1:, 1:]
    i, j = np.where(c)
    p = id_[i, j], id_[i + 1, j], id_[i, j + 1], id_[i + 1, j + 1]
    t = np.concatenate([np.stack([p[0], p[1], p[2]], 1), np.stack([p[1], p[3], p[2]], 1)])
    vo = M.world(AA, BB, top).reshape(-1, 3)
    vi = M.world(AA, BB, lo - 0.0026).reshape(-1, 3)
    u, inv = np.unique(t, return_inverse=True)
    t = inv.reshape(-1, 3)
    nu = len(u)
    vo, vi = vo[u], vi[u]
    r = rims(t)
    e = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    key = e[:, 0] * nu + e[:, 1]
    rk = e[:, 1] * nu + e[:, 0]
    edge = e[~np.isin(key, rk)]
    side = np.concatenate([np.c_[edge[:, 1], edge[:, 0], edge[:, 0] + nu], np.c_[edge[:, 1], edge[:, 0] + nu, edge[:, 1] + nu]])
    v = np.concatenate([vo, vi])
    tt = np.concatenate([t, t[:, ::-1] + nu, side])
    if trimesh.Trimesh(v, tt, process=False).volume < 0:
        tt = tt[:, ::-1]
    nn = welded(v, tt)
    uv = np.r_[np.c_[AA.ravel()[u], BB.ravel()[u]], np.c_[AA.ravel()[u], BB.ravel()[u]]] / 0.016
    msk = np.r_[1 - bump.ravel()[u], np.zeros(nu)]
    add("Adipose tissue of breast", v, tt, sys="fascia", mat=GLAND, side="l", mirror=True, path=BP, uv=uv, nrm=nn, mask=msk)
    vol = trimesh.Trimesh(v, tt, process=False).volume
    print("fat mound: triangles", len(tt), "volume ml", round(vol * 1e6))


# ---- gland: lobes round the nipple, each with its duct
def outline(th):
    "how far the breast reaches from the nipple in a direction"
    r = np.linspace(0.004, 0.11, 107)
    a, b = M.ta + np.cos(th) * r, M.tb + np.sin(th) * r
    f = M.at(M.f, a, b)
    k = np.argmax(f > 0.93)
    return r[k] if k else r[-1]


def build_lobes():
    rng = np.random.default_rng(11)
    N = 16
    th = np.linspace(0, 2 * np.pi, 400)
    R = np.array([outline(x) for x in th])
    dens = np.cumsum(R**1.0 * (1 + 0.35 * np.exp(-(((th - np.radians(48)) / 0.6) ** 2))))
    dens /= dens[-1]
    ang = np.interp((np.arange(N) + 0.5) / N, dens, th)
    half = np.gradient(np.r_[ang[-1] - 2 * np.pi, ang, ang[0] + 2 * np.pi])[1:-1] / 2
    U = np.stack([unit(np.cross(M.axis, A(0, 1, 0))) * -1, A(0, 1, 0) * 0], 0)
    e1 = unit(E1 - (E1 @ M.axis) * M.axis)
    e2 = np.cross(M.axis, e1)
    e2 = e2 if e2[1] > 0 else -e2
    balls = []
    ducts = []
    sinus = []
    allc = np.zeros((0, 3))
    for i in range(N):
        t0 = ang[i]
        Rr = outline(t0)
        c = []
        tries = 0
        want = int(np.clip(round(8 + Rr / 0.0066), 12, 21))
        while len(c) < want and tries < 7000:
            tries += 1
            r = Rr * np.sqrt(rng.uniform(0.10, 0.90))
            t_ = t0 + rng.uniform(-0.86, 0.86) * half[i]
            aa, bb = M.ta + np.cos(t_) * r, M.tb + np.sin(t_) * r
            dome = 1 - 0.45 * (r / Rr) ** 2
            f = rng.uniform(0.16, 0.80 * dome + 0.06)
            p = M.put(aa, bb, f)
            if M.at(M.mask, aa, bb) < 0.75 or np.linalg.norm(p - M.nip) < 0.017 or under(p[None])[0][0] < 0.0066:
                continue
            if len(allc) and np.linalg.norm(allc - p, axis=1).min() < 0.0062:
                continue
            allc = np.r_[allc, p[None]]
            c.append(p)
        c = np.array(c)
        c = c[np.argsort(np.linalg.norm(c - M.nip, axis=1))]
        for p in c:
            k = rng.integers(9, 13)
            d = unit(rng.normal(size=(k, 3))) * rng.uniform(0.0014, 0.0028, (k, 1))
            balls.append(np.c_[p + d, rng.uniform(0.00125, 0.00175, k)])
        # the duct: from its opening on the nipple, a wider part under the areola, then out to the lobe
        s0 = M.nip - M.axis * 0.0022 + (np.cos(t0) * e1 + np.sin(t0) * e2) * 0.0021 * (0.55 + 0.45 * (i % 2))
        s1 = s0 - M.axis * 0.0070 + (np.cos(t0) * e1 + np.sin(t0) * e2) * 0.0010
        s2 = s1 - M.axis * 0.0065 + (np.cos(t0) * e1 + np.sin(t0) * e2) * 0.0042
        far = c[int(len(c) * 0.55) :].mean(0)
        mid = c[: max(2, len(c) // 3)].mean(0)
        s3 = s2 * 0.45 + mid * 0.55
        main = curve([s0, s1, s2, s3, mid * 0.55 + far * 0.45, far], 60)
        s = np.linspace(0, 1, 60)
        L = np.linalg.norm(np.diff(main, axis=0), axis=1).sum()
        x = s * L
        rad = 0.00055 + 0.00105 * np.exp(-(((x - 0.0135) / 0.0042) ** 2)) + 0.00030 * np.exp(-(((x - 0.03) / 0.02) ** 2))
        rad = np.where(x > 0.02, np.maximum(rad * (1 - 0.35 * s), 0.0005), rad)
        ducts.append(np.c_[main, rad])
        tree = np.c_[main[14:], rad[14:]]
        for p in c:
            dd = np.linalg.norm(tree[:, :3] - p, axis=1) + 0.35 * np.linalg.norm(tree[:, :3] - M.nip, axis=1)
            j = dd.argmin()
            q = tree[j]
            if np.linalg.norm(q[:3] - p) < 0.0030:
                continue
            jn = max(j - 3, 0)
            dirn = unit(q[:3] - tree[jn, :3] + 1e-9) if j > 0 else unit(p - q[:3])
            mid_ = (q[:3] + p) / 2 + dirn * np.linalg.norm(p - q[:3]) * 0.16
            b = curve([q[:3], mid_, p], 9)
            rr = np.linspace(min(q[3] * 0.8, 0.00062), 0.00036, 9)
            ducts.append(np.c_[b, rr])
            tree = np.r_[tree, np.c_[b[2:], rr[2:]]]
    return np.concatenate(balls), ducts, ang, allc


def nets(f, lo, h, level=0.0):
    "surface nets: the surface where f crosses the level"
    s = f < level
    n = np.array(f.shape)
    c = np.zeros(n - 1, int)
    acc = np.zeros((*(n - 1), 3))
    cnt = np.zeros(n - 1)
    for ax in range(3):
        a = [slice(None)] * 3
        b = [slice(None)] * 3
        a[ax] = slice(0, -1)
        b[ax] = slice(1, None)
        x = s[tuple(a)] != s[tuple(b)]
        i = np.argwhere(x)
        fa, fb = f[tuple(a)][x], f[tuple(b)][x]
        t = (level - fa) / (fb - fa)
        p = i.astype(float)
        p[:, ax] += t
        o = [k for k in range(3) if k != ax]
        for d0 in (0, -1):
            for d1 in (0, -1):
                j = i.copy()
                j[:, o[0]] += d0
                j[:, o[1]] += d1
                ok = ((j >= 0) & (j < n - 1)).all(1)
                q = tuple(j[ok].T)
                np.add.at(acc, q, p[ok])
                np.add.at(cnt, q, 1)
    on = cnt > 0
    idx = np.full(cnt.shape, -1)
    idx[on] = np.arange(on.sum())
    V_ = lo + h * (acc[on] / cnt[on][:, None])
    T_ = []
    for ax in range(3):
        a = [slice(None)] * 3
        b = [slice(None)] * 3
        a[ax] = slice(0, -1)
        b[ax] = slice(1, None)
        sa = s[tuple(a)]
        x = sa != s[tuple(b)]
        i = np.argwhere(x)
        o = [(ax + 1) % 3, (ax + 2) % 3]
        ok = (i[:, o[0]] > 0) & (i[:, o[1]] > 0) & (i[:, o[0]] < n[o[0]] - 1) & (i[:, o[1]] < n[o[1]] - 1)
        i = i[ok]
        up = sa[x][ok]
        g = lambda d0, d1: (lambda j: idx[tuple(j.T)])(i + np.eye(3, dtype=int)[o[0]] * d0 + np.eye(3, dtype=int)[o[1]] * d1)
        q = np.stack([g(-1, -1), g(0, -1), g(0, 0), g(-1, 0)], 1)
        q[~up] = q[~up][:, ::-1]
        T_.append(np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]]))
    return V_, np.concatenate(T_)


def soften(v, t, rounds):
    n = len(v)
    i = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    G = sp.coo_matrix((np.ones(2 * len(i)), (np.r_[i[:, 0], i[:, 1]], np.r_[i[:, 1], i[:, 0]])), (n, n)).tocsr()
    G = sp.diags(1 / np.maximum(np.asarray(G.sum(1)).ravel(), 1)) @ G
    for j in range(rounds):
        v = v + (0.5 if j % 2 == 0 else -0.52) * (G @ v - v)
    return v


def lobes(balls, h=0.00085):
    lo = balls[:, :3].min(0) - 0.006
    hi = balls[:, :3].max(0) + 0.006
    n = np.ceil((hi - lo) / h).astype(int) + 1
    F = np.zeros(n)
    k = 0.00026
    w = int(np.ceil(0.0032 / h))
    for c in balls:  # soft union
        i = np.round((c[:3] - lo) / h).astype(int)
        a = np.maximum(i - w, 0)
        b = np.minimum(i + w + 1, n)
        g = np.stack(np.meshgrid(*[np.arange(x, y) for x, y in zip(a, b)], indexing="ij"), -1) * h + lo
        d = np.linalg.norm(g - c[:3], axis=-1) - c[3]
        F[tuple(slice(x, y) for x, y in zip(a, b))] += np.exp(-d / k)
    F = -k * np.log(np.maximum(F, 1e-9))
    v, t = nets(F, lo, h)
    tm = trimesh.Trimesh(v, t, process=False)
    t = t if tm.volume > 0 else t[:, ::-1]
    v = soften(v, t, 4)
    add("Glandular tissue of breast", v, t, mat=GLAND, side="l", mirror=True, path=GL, nrm=vnormals(v, t))
    print("lobes: triangles", len(t), "volume ml", round(trimesh.Trimesh(v, t, process=False).volume * 1e6, 1))


def pipes(name, runs_, k, path, mat=ORGAN, piece=""):
    V_, T_, N_, U_ = [], [], [], []
    o = 0
    for r in runs_:
        v, t, u = sweep(r[:, :3], r[:, 3], r[:, 3], k=k, frame=carried, w0=(0.3, 0.9, 0.2))
        V_.append(v)
        T_.append(t + o)
        N_.append(welded(v, t))
        U_.append(u)
        o += len(v)
    return add(
        name,
        np.concatenate(V_),
        np.concatenate(T_),
        mat=mat,
        side="l",
        mirror=True,
        path=path,
        uv=np.concatenate(U_),
        nrm=np.concatenate(N_),
        piece=piece,
    )


def bands(ang):
    "bands of connective tissue from the chest wall to the skin, between the lobes"
    rng = np.random.default_rng(23)
    V_, T_, N_ = [], [], []
    o = 0
    for i in range(len(ang)):
        t0 = (ang[i] + (ang[(i + 1) % len(ang)] + (2 * np.pi if i == len(ang) - 1 else 0))) / 2
        R = outline(t0)
        for fr in ((0.40, 0.58), (0.62, 0.80), (0.82, 0.96)) if R > 0.045 else ((0.50, 0.70), (0.78, 0.94)):
            t1 = t0 + rng.uniform(-0.07, 0.07)
            r0, r1 = R * (fr[0] + rng.uniform(-0.03, 0.03)), R * fr[1]
            f = np.linspace(0.0, 1.0, 12)
            r = r0 + (r1 - r0) * (f**1.4 - 0.35 * np.sin(np.pi * f) * 0.5)
            sway = t1 + 0.05 * np.sin(np.pi * f * 1.3 + i)
            aa, bb = M.ta + np.cos(sway) * r, M.tb + np.sin(sway) * r
            c = np.stack([M.put(a, b, x) for a, b, x in zip(aa, bb, f)])
            c = press(curve(c, 15), 0.0014)
            e = np.abs(np.linspace(-1, 1, 15))
            w = 0.00055 + 0.0016 * e**3
            v, t, _ = sweep(c, w, 0.00026 + 0.0002 * e**3, w0=E1 * np.cos(t1) + E2 * np.sin(t1), k=8, ends=(True, True))
            V_.append(v)
            T_.append(t + o)
            N_.append(welded(v, t))
            o += len(v)
            j = 9
            q = c[j]
            g = M.put(M.ta + np.cos(t1 + 0.10) * (r1 * 0.93), M.tb + np.sin(t1 + 0.10) * (r1 * 0.93), 1.0)
            c2 = press(curve([q, (q + g) / 2 + E3 * 0.0012, g], 8), 0.0014)
            e = np.linspace(0, 1, 8)
            v, t, _ = sweep(c2, 0.0005 + 0.0012 * e**3, 0.00024 + 0.0002 * e**3, w0=E1 * np.cos(t1) + E2 * np.sin(t1), k=7)
            V_.append(v)
            T_.append(t + o)
            N_.append(welded(v, t))
            o += len(v)
    add("Suspensory ligaments of breast", np.concatenate(V_), np.concatenate(T_), mat=LIG, side="l", mirror=True, path=BP, nrm=np.concatenate(N_))


def polar(r, deg, f, share=True):
    t = np.radians(deg)
    R = outline(t) * r if share else r
    return M.put(M.ta + np.cos(t) * R, M.tb + np.sin(t) * R, f)


def supply():
    # arteries: from beside the breastbone, and round the edge of the chest muscle from the side
    med = []
    lat = []
    for y, deg, seed in ((1.241, 128, 1), (1.2130, 152, 2), (1.1830, 178, 3)):
        q = onto("Internal thoracic artery", (0.015, y, 0.07))
        a = polar(1.02, deg, 0.10)
        w = wall(0.0285, q[1] - 0.002)
        thr = q * 0.5 + w * 0.5
        trunk = way(
            [q, thr, w + E3 * 0.0012, a, polar(0.70, deg + 4, 0.30), polar(0.42, deg - 3, 0.55)],
            [0.00085, 0.0007, 0.0004],
            50,
            0.0006,
            5,
            200 + seed,
            0.1,
        )
        med.append(trunk)
        for d2, at in ((22, 30), (-24, 34)):
            b = trunk[at, :3]
            med.append(
                way(
                    [b, polar(0.62, deg + d2 * 0.6, 0.42), polar(0.44, deg + d2 * 1.4, 0.60)],
                    [0.00045, 0.00022],
                    24,
                    0.0005,
                    3,
                    210 + seed + int(d2),
                    0.12,
                )
            )
    line(
        "Medial mammary branches",
        med,
        "artery",
        ARTERY,
        "l",
        True,
        ["Internal thoracic artery", "Left subclavian artery", "Systemic arteries", "Arterial system"],
    )
    for y, deg, seed in ((1.176, 32, 4), (1.150, 4, 5), (1.130, -30, 6)):
        q = onto("Lateral thoracic artery", (0.110, y, 0.047))
        a = polar(0.96, deg, 0.20)
        trunk = way(
            [q, q * 0.45 + a * 0.55 + E3 * 0.0045, a, polar(0.66, deg + 5, 0.36), polar(0.38, deg - 2, 0.58)],
            [0.00095, 0.0007, 0.0004],
            46,
            0.0007,
            5,
            220 + seed,
            0.1,
        )
        lat.append(trunk)
        for d2, at in ((24, 24), (-22, 28)):
            b = trunk[at, :3]
            lat.append(
                way(
                    [b, polar(0.64, deg + d2 * 0.6, 0.46), polar(0.42, deg + d2 * 1.5, 0.62)],
                    [0.0005, 0.00022],
                    24,
                    0.0005,
                    3,
                    230 + seed + int(d2),
                    0.12,
                )
            )
    line(
        "Lateral mammary branches",
        lat,
        "artery",
        ARTERY,
        "l",
        True,
        ["Lateral thoracic artery", "Axillary artery", "Left subclavian artery", "Systemic arteries", "Arterial system"],
    )
    # veins: a ring round the areola, and ways out beside the arteries
    wob = lambda t, s_: 1 + 0.10 * np.sin(3 * t + s_) + 0.07 * np.sin(5 * t + 2 * s_) + 0.05 * np.sin(8 * t + s_ * 3)
    net = lambda R_, d_, s_: np.stack(
        [
            M.world(
                M.ta + np.cos(t) * R_ * wob(t, s_),
                M.tb + np.sin(t) * R_ * wob(t, s_),
                M.at(M.hs, M.ta + np.cos(t) * R_ * wob(t, s_), M.tb + np.sin(t) * R_ * wob(t, s_)) - d_ - 0.0006 * np.sin(4 * t + s_),
            )
            for t in np.linspace(0, 2 * np.pi, 49)
        ]
    )
    ring = net(0.0125, 0.0040, 1.0)
    vr = np.c_[ring, np.full(49, 0.00055)]
    vm = []
    vl = []
    k = lambda deg: ring[int(round((deg % 360) / 360 * 48))]
    for y, deg, seed in ((1.245, 118, 1), (1.2170, 146, 2), (1.1870, 172, 3)):
        q = onto("Internal thoracic veins", (0.012, y, 0.07))
        w = wall(0.0265, q[1] - 0.001)
        vm.append(
            way(
                [k(deg), polar(0.45, deg - 4, 0.86), polar(0.75, deg + 3, 0.72), polar(1.0, deg, 0.30), w + E3 * 0.0016, q * 0.5 + w * 0.5, q],
                [0.0005, 0.0009, 0.0010],
                54,
                0.0009,
                5,
                240 + seed,
                0.08,
            )
        )
        vm.append(way([polar(0.55, deg + 30, 0.88), polar(0.74, deg + 16, 0.80), vm[-1][26, :3]], [0.0004, 0.0007], 22, 0.0006, 3, 245 + seed))
    for y, deg, seed in ((1.184, 44, 4), (1.158, 12, 5), (1.136, -22, 6)):
        q = onto("Lateral thoracic vein", (0.108, y, 0.050))
        a = polar(0.98, deg, 0.36)
        vl.append(
            way(
                [k(deg), polar(0.42, deg + 5, 0.86), polar(0.72, deg - 3, 0.74), a, q * 0.5 + a * 0.5 + E3 * 0.0035, q],
                [0.0005, 0.0010, 0.0012],
                50,
                0.0009,
                5,
                250 + seed,
                0.08,
            )
        )
        vl.append(way([polar(0.52, deg - 26, 0.88), polar(0.72, deg - 15, 0.80), vl[-1][24, :3]], [0.0004, 0.0007], 22, 0.0006, 3, 255 + seed))
    V_ = ["Internal thoracic veins", "Left brachiocephalic vein", "Superior vena cava", "Systemic veins", "Venous system"]
    line("Medial mammary veins", vm + [vr], "vein", VEIN, "l", True, V_)
    line("Lateral mammary veins", vl, "vein", VEIN, "l", True, ["Lateral thoracic vein", "Axillary vein", "Systemic veins", "Venous system"])
    # lymph: a net under the areola, most of it off to the armpit
    r2 = net(0.0160, 0.0050, 2.4)
    g = lambda deg: r2[int(round((deg % 360) / 360 * 48))]
    an = nodes("Anterior axillary nodes")
    an = an[np.argsort(an[:, 1])]
    ps = nodes("Parasternal nodes")
    ip = nodes("Interpectoral nodes")
    ce = nodes("Central axillary nodes")
    print(
        "front armpit nodes", an.round(3).tolist(), "beside the breastbone", ps.round(3).tolist(), "between the chest muscles", ip.round(3).tolist()
    )
    L = [np.c_[r2, np.full(49, 0.00036)]]
    for j, (deg, n_) in enumerate(((58, an[min(2, len(an) - 1)]), (30, an[1]), (2, an[0]))):
        e = polar(1.0, [62, 40, 16][j], 0.46)
        L.append(
            way(
                [g(deg), polar(0.45, deg + 4, 0.70), polar(0.76, deg + 8, 0.60), e, (e + n_) / 2 + E3 * 0.003, n_],
                [0.00036, 0.0006],
                60,
                0.0011,
                8,
                260 + j,
                0.06,
            )
        )
    for j, (deg, y) in enumerate(((140, 1.232), (170, 1.196))):
        n_ = ps[np.argmin(abs(ps[:, 1] - y))]
        w = wall(0.0305, n_[1] - 0.001)
        L.append(
            way(
                [g(deg), polar(0.45, deg + 5, 0.62), polar(0.78, deg - 4, 0.44), polar(1.02, deg, 0.18), w + E3 * 0.0010, w * 0.5 + n_ * 0.5, n_],
                [0.00034, 0.0005],
                56,
                0.0010,
                7,
                270 + j,
                0.06,
            )
        )
    n_ = ip[np.argmin(np.linalg.norm(ip - polar(0.9, 80, 0.0), axis=1))]
    up = polar(0.80, 84, 0.10)
    L.append(way([polar(0.45, 70, 0.40), polar(0.62, 78, 0.22), up, (up + n_) / 2, n_], [0.0003, 0.00045], 44, 0.0008, 6, 280, 0.08))
    for j in range(22):  # gathering vessels from the lobes to the net
        deg = j * 360 / 22 + 5 * np.sin(j * 2.3)
        f0 = 0.55 + 0.30 * ((j * 7) % 5) / 4
        L.append(
            way(
                [polar(f0, deg + 9 * np.cos(j * 1.7), 0.34), polar(f0 * 0.66, deg + 5, 0.55), g(deg)], [0.00024, 0.00032], 24, 0.0009, 3, 290 + j, 0.1
            )
        )
    line("Lymphatic vessels of breast", L, "lymph", 21, "l", True, ["Superficial lymphatic vessels", "Lymphatic vessels", "Lymphatic system"])
    # nerves of the fourth and fifth space, to the nipple
    N_ = []
    c = np.concatenate([x for x in course("Intercostal nerves")])
    for y, deg, seed in ((1.158, 8, 1), (1.135, -22, 2)):
        near = c[(abs(c[:, 1] - y) < 0.016) & (c[:, 2] > 0.0) & (c[:, 2] < 0.07)]
        q = near[np.argmax(near[:, 0]), :3] if len(near) else A(0.118, y, 0.03)
        a = polar(0.98, deg, 0.24)
        N_.append(
            way(
                [q, q * 0.4 + a * 0.6 + E1 * 0.004, a, polar(0.6, deg + 3, 0.36), polar(0.25, deg, 0.62), M.nip - M.axis * 0.006],
                [0.00055, 0.0003],
                46,
                0.0006,
                4,
                300 + seed,
            )
        )
        print("nerve starts", q.round(3))
    line(
        "Mammary branches of intercostal nerves", N_, "nerve", NERVE, "l", True, ["Intercostal nerves", "Spinal nerves", "Peripheral nervous system"]
    )


def breast():
    first = len(PARTS)
    fat()
    balls, ducts, ang, _ = build_lobes()
    lobes(balls)
    s = [d[:22] for d in ducts if len(d) == 60]
    pipes("Lactiferous ducts", ducts, 7, GL)
    print("ducts", len(ducts), len(PARTS[-1]["t"]))
    bands(ang)
    print("bands", len(PARTS[-1]["t"]))
    supply()
    least = {"Lactiferous ducts": 0.0009, "Suspensory ligaments of breast": 0.0010, "Glandular tissue of breast": 0.0022}
    for p in PARTS[first:]:
        if p["n"] in least:
            q = press(p["v"], least[p["n"]])
            print(
                p["n"],
                "drawn in: corners",
                int((np.linalg.norm(q - p["v"], axis=1) > 1e-5).sum()),
                "by up to mm",
                round(np.linalg.norm(q - p["v"], axis=1).max() * 1000, 1),
            )
            p["v"] = q
            p["nrm"] = vnormals(q, p["t"]) * np.sign((vnormals(q, p["t"]) * p["nrm"]).sum()) if p["n"] == "Glandular tissue of breast" else p["nrm"]
        elif p["l"]:
            p["l"] = [np.c_[press(l[:, :3], 0.0016), l[:, 3]] for l in p["l"]]
        if p["n"] == "Adipose tissue of breast":
            p["uv"] = p["uv"] - np.floor(p["uv"].min(0))
