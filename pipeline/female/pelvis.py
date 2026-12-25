# Step 3. Our man's pelvis, over the scanned woman's, to that of a typical woman of 1.585 m.
from paths import HIS, HRA
from warp import *
from glb import parts
from man import Male
from scipy.spatial import cKDTree
from scipy.optimize import least_squares
import pickle

mx = np.array([-1, 1, 1.0])


def ref():
    P = parts(f"{HRA}/3d-vh-f-pelvis.glb")
    g = {n: (v, t) for n, _, v, t in P}

    def join(k):
        V = []
        T = []
        o = 0

    out = {}
    for side in "LR":
        V = []
        T = []
        o = 0
        for n in ("ilium", "ischium", "pubis"):
            v, t = g[f"VH_F_{n}_compact_bone_{side}"]
            V.append(v)
            T.append(t + o)
            o += len(v)
        out["hip" + side] = (np.concatenate(V), np.concatenate(T))
    out["sacrum"] = g["VH_F_sacrum"]
    out["coccyx"] = g["VH_F_coccyx"]
    return out


def sphere(p, w=None):
    c = p.mean(0)
    f = lambda x: np.linalg.norm(p - x[:3], axis=1) - x[3]
    s = least_squares(f, np.r_[c, 0.024], loss="soft_l1", f_scale=0.0005)
    return s.x[:3], s.x[3]


def head_of_femur(v):  # the ball at the upper inner end
    top = v[v[:, 1] > v[:, 1].max() - 0.055]
    c = top[top[:, 0].argmin()] + np.array([0.022, 0, 0])
    for _ in range(12):
        d = np.linalg.norm(top - c, axis=1)
        q = top[(d < 0.030) & (top[:, 0] < c[0] + 0.008)]
        c, r = sphere(q)
    return c, r


def marks(h, sac, coc, ac):
    "h: left hip bone (x>0). ac: centre of the socket"
    o = {}
    top = h[:, 1].max()
    up = h[h[:, 1] > ac[1] + 0.045]
    o["asis"] = up[(up[:, 2] - 0.25 * abs(up[:, 1] - (ac[1] + 0.075))).argmax()]
    o["crest"] = h[h[:, 1].argmax()]
    o["psis"] = up[(-up[:, 2]).argmax()]
    o["tubercle"] = h[h[:, 0].argmax()]
    o["tuber"] = h[h[:, 1].argmin()]
    s = h[h[:, 0] < h[:, 0].min() + 0.004]
    o["sym top"] = s[s[:, 1].argmax()]
    o["sym low"] = s[s[:, 1].argmin()]
    p = h[(h[:, 2] < ac[2] - 0.02) & (h[:, 1] < ac[1] + 0.012) & (h[:, 1] > ac[1] - 0.035)]
    o["spine"] = p[(p[:, 0] + 0.7 * p[:, 2]).argmin()]
    a = h[(h[:, 1] > ac[1] + 0.02) & (h[:, 1] < ac[1] + 0.045) & (h[:, 2] > ac[2])]
    o["aiis"] = a[a[:, 2].argmax()]
    o["socket"] = ac
    m = sac[abs(sac[:, 0]) < 0.012]
    u = m[m[:, 1] > sac[:, 1].max() - 0.05]
    o["promontory"] = u[u[:, 2].argmax()]
    o["promontory"][0] = 0
    l = sac[sac[:, 1] > sac[:, 1].max() - 0.05]
    o["ala"] = l[l[:, 0].argmax()]
    o["apex"] = np.r_[0, m[m[:, 1].argmin()][1:]]
    o["tip"] = np.r_[0, coc[coc[:, 1].argmin()][1:]]
    return o


def sizes(o, name, h=None):
    d = lambda a, b: np.linalg.norm(o[a] - o[b]) * 100
    r = dict(
        breadth=2 * o["tubercle"][0] * 100,
        inter_asis=2 * o["asis"][0] * 100,
        spines=2 * o["spine"][0] * 100,
        tubers=2 * o["tuber"][0] * 100,
        sockets=2 * o["socket"][0] * 100,
        conjugate=d("promontory", "sym top"),
        height=(o["crest"][1] - o["tuber"][1]) * 100,
        sacrum_w=2 * o["ala"][0] * 100,
        sacrum_l=d("promontory", "apex"),
    )
    if h is not None:  # inner width of the ring at the brim, angle of the pubic arch
        n = None
        a = o["promontory"]
        b = o["sym top"]
        k = np.array([0, -(b - a)[2], (b - a)[1]])
        k /= np.linalg.norm(k)
        d0 = (h - a) @ k
        q = h[(abs(d0) < 0.004) & (h[:, 2] > o["ala"][2] - 0.0) & (h[:, 2] < b[2] - 0.01)]
        if len(q):
            r["brim"] = 2 * q[:, 0].min() * 100
        s = o["sym low"]
        e = h[(h[:, 1] < s[1] - 0.004) & (h[:, 2] < s[2] + 0.01)]
        ang = []
        for y in np.arange(0.006, 0.035, 0.004):
            z = h[abs(h[:, 1] - (s[1] - y)) < 0.003]
            if len(z):
                ang.append(np.degrees(np.arctan2(z[:, 0].min() - 0, y)))
        r["arch"] = 2 * np.median(ang) if ang else 0
    print(name, {k: round(float(v), 1) for k, v in r.items()})
    return r


MID = -0.0085


def side(r, s, f):
    g = np.array([1 if s == "L" else -1, 1, 1.0])
    mv = lambda v: (v - np.array([MID, 0, 0])) * g
    fl = (lambda t: t) if s == "L" else (lambda t: t[:, ::-1])
    fe = [p for p in parts(f"{HRA}/3d-vh-f-knee-{f}.glb") if p[0] == f"VH_F_femur_{s}"][0][2]
    c, rad = head_of_femur(mv(fe))
    return dict(
        hip=(mv(r["hip" + s][0]), fl(r["hip" + s][1])),
        sac=(mv(r["sacrum"][0]), fl(r["sacrum"][1])),
        coc=(mv(r["coccyx"][0]), fl(r["coccyx"][1])),
        head=c,
        rad=rad,
    )


def ring(c, r, n=60):  # points on a sphere
    i = np.arange(n) + 0.5
    ph = np.arccos(1 - 2 * i / n)
    th = np.pi * (1 + 5**0.5) * i
    return c + r * np.c_[np.cos(th) * np.sin(ph), np.sin(th) * np.sin(ph), np.cos(ph)]


if __name__ == "__main__":
    m = Male()
    H = m.one("Hip bone", "bone")
    S = m.one("Sacrum", "bone")
    C = m.one("Coccyx", "bone")
    fem = m.one("Femur", "bone")
    fc, fr = head_of_femur(m.v(fem))
    om = marks(m.v(H), m.v(S), m.v(C), fc)
    r = ref()
    out = []
    # one set of points on our bones: the left hip bone, and both halves of the bones in the middle
    ph, nh = sample(m.v(H), m.t(H), 9000)
    ps, ns = sample(m.v(S), m.t(S), 6000)
    pc, nc = sample(m.v(C), m.t(C), 1200)
    ih = spread(ph, 900)
    i_s = spread(ps, 520)
    ic = spread(pc, 90)
    P = np.concatenate([ph[ih], ps[i_s], pc[ic]])
    N0 = np.concatenate([nh[ih], ns[i_s], nc[ic]])
    K = np.r_[np.zeros(len(ih)), np.ones(len(i_s)), 2 * np.ones(len(ic))].astype(int)
    for s, f in (("L", "l"), ("R", "r")):
        t = side(r, s, f)
        tm = marks(t["hip"][0], t["sac"][0], t["coc"][0], t["head"])
        keys = [k for k in om]
        LP = np.array([om[k] for k in keys])
        LQ = np.array([tm[k] for k in keys])
        LP = np.concatenate([LP, LP[[keys.index("ala")]] * mx, ring(fc, fr)])
        LQ = np.concatenate([LQ, LQ[[keys.index("ala")]] * mx, ring(t["head"], t["rad"])])
        w = TPS(LP, LQ, 1e-3)
        T = []
        for k in ("hip", "sac", "coc"):
            q, n = sample(*t[k], 60000)
            T.append((cKDTree(q), q, n))
        for lam in (3e-3, 1e-3, 6e-4, 3e-4, 2e-4, 1e-4, 6e-5, 4e-5, 3e-5):
            X = w(P)
            eps = 1e-4
            a = np.cross(N0, [0.0, 1, 0])
            a /= np.linalg.norm(a, axis=1, keepdims=True) + 1e-9
            b = np.cross(N0, a)
            da = w(P + eps * a) - X
            db = w(P + eps * b) - X
            n = np.cross(da, db)
            n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
            n *= np.sign((np.cross(a, b) * N0).sum(1))[:, None]
            Q = np.zeros_like(P)
            c = np.zeros(len(P))
            for k in range(3):
                j = np.where(K == k)[0]
                tr, q, tn = T[k]
                d, i = tr.query(X[j], k=20)
                s2 = np.einsum("nkj,nj->nk", tn[i], n[j])
                best = np.argmin(d + np.where(s2 > 0.4, 0, 1.0), 1)
                ii = i[np.arange(len(j)), best]
                Q[j] = q[ii]
                c[j] = (s2[np.arange(len(j)), best] > 0.4) * np.exp(-((d[np.arange(len(j)), best] / 0.012) ** 2))
            w = TPS(np.concatenate([P, LP]), np.concatenate([Q, LQ]), lam, np.r_[np.maximum(c, 1e-4), np.full(len(LP), 0.15)])
            e = np.linalg.norm(w(P) - Q, axis=1)[c > 0.3]
        print(
            s,
            "left over mm: middle",
            round(np.median(e) * 1000, 2),
            "95%",
            round(np.quantile(e, 0.95) * 1000, 2),
            "matched",
            round((c > 0.3).mean(), 3),
        )
        out.append((w, t["head"], t["rad"], tm))
    ph2 = [w(P) for w, _, _, _ in out]
    Y = (ph2[0] + ph2[1]) / 2  # mean of both sides
    # the middle bones must be the same on both sides
    head = (out[0][1] + out[1][1]) / 2
    both = TPS(P, Y, 1e-6)
    pickle.dump(dict(P=P, Y=Y, K=K, head=head), open(f"{HIS}/pelvis.pkl", "wb"))
    v, t2 = m.v(H), m.t(H)
    o = marks(both(v), both(m.v(S)), both(m.v(C)), head)
    q, _ = sample(both(v), t2, 60000)
    sizes(o, "ours warped", q)
