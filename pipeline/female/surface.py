# The skin of our man, and her form set onto her skeleton level by level.
from paths import HIS
from fit import *
import field, pickle, measure as MM, skeleton as sk
from warp import sample, spread, vnormals
from scipy.interpolate import PchipInterpolator
from scipy.ndimage import gaussian_filter1d
import trimesh, scipy.sparse as sp, scipy.sparse.linalg as sla

mx = np.array([-1, 1, 1.0])
IN = field.load(f"{HIS}/IN.npz")
V, T, N = our_skin()
S0 = IN(V)
F0 = pickle.load(open(f"{HIS}/mhf.pkl", "rb"))["v"][:BODY]
armsF = part_w([x for x in ORD if x.startswith(("upperarm", "lowerarm", "wrist", "finger", "metacarpal"))])
armN = np.array(
    [any(k in n for k in ("of arm", "of hand", "wrist", "hand", "Palm", "bicipital", "elbow", "Cubital", "Radial fov", "forearm", "Nail")) for n in N]
)


def lines(v, t, arm, full):
    "front, back of the middle; centre and depth of the leg, at every level"
    tt = t[~arm[t].any(1)]
    Y = np.arange(0.05, 1.50, 0.01)
    o = []
    for y in Y:
        s = MM.section(v, tt, y).reshape(-1, 2)
        s = s[s[:, 0] > -0.002] if full else s
        mid = s[abs(s[:, 0]) < 0.010]
        leg = s[(s[:, 0] > 0.0) & (s[:, 0] < 0.2)]
        o.append(
            (
                mid[:, 1].max() if len(mid) else np.nan,
                mid[:, 1].min() if len(mid) else np.nan,
                (leg[:, 0].min() + leg[:, 0].max()) / 2,
                (leg[:, 1].min() + leg[:, 1].max()) / 2,
                leg[:, 0].min(),
                leg[:, 0].max(),
                leg[:, 1].min(),
                leg[:, 1].max(),
            )
        )
    return Y, np.array(o)


sm = sk.sm
# as the engine has them
Vn = np.concatenate([sk.m.n(p) for p in sk.m.of("skin") if not any(k in p["n"] for k in NOT_SKIN)])


# ------- one closed surface, both sides, for smoothing
def weld():
    A = np.concatenate([V, V * mx])
    K = np.round(A / 2e-5).astype(int)
    u, first, inv = np.unique(K, axis=0, return_index=True, return_inverse=True)
    inv = inv.ravel()
    t = np.concatenate([T, T[:, ::-1] + len(V)])
    return first, inv[: len(V)], inv[t]


FIRST, INV, TW = weld()


def fair(X, scale, keep):
    "implicit smoothing of the welded surface; keep: 1 where nothing may change"
    A = np.concatenate([X, X * mx])[FIRST]
    n = len(A)
    I = []
    J_ = []
    Wc = []
    for k in range(3):
        i, j, o = TW[:, (k + 1) % 3], TW[:, (k + 2) % 3], TW[:, k]
        u, v_ = A[i] - A[o], A[j] - A[o]
        c = np.einsum("ij,ij->i", u, v_) / np.maximum(np.linalg.norm(np.cross(u, v_), axis=1), 1e-12)
        I.append(i)
        J_.append(j)
        Wc.append(np.clip(c, 0.05, 3) / 2)
    I, J_, Wc = map(np.concatenate, (I, J_, Wc))
    ok = I != J_
    I, J_, Wc = I[ok], J_[ok], Wc[ok]
    G = sp.coo_matrix((np.r_[Wc, Wc], (np.r_[I, J_], np.r_[J_, I])), (n, n)).tocsr()
    d = np.asarray(G.sum(1)).ravel()
    area = np.zeros(n)
    f = np.linalg.norm(np.cross(A[TW[:, 1]] - A[TW[:, 0]], A[TW[:, 2]] - A[TW[:, 0]]), axis=1) / 6
    for k in range(3):
        np.add.at(area, TW[:, k], f)
    k2 = np.concatenate([keep, keep])[FIRST]
    L = sp.diags(d) - G
    M = sp.diags(area + 1e-9)
    K = M + scale**2 * 0.5 * L
    K = K + sp.diags(k2 * 1e3 * area)
    pre = 1 / K.diagonal()
    o = np.empty_like(A)
    for c in range(3):
        o[:, c], _ = sla.cg(K, (area + k2 * 1e3 * area + 1e-9) * A[:, c], x0=A[:, c], rtol=1e-6, maxiter=400, M=sp.diags(pre))
    return o[INV]


def region(*names):
    return np.isin(N, names)


GEN = region("Urogenital region")


def blob(c, r):
    return np.exp(-(((V - np.array(c)) / np.array(r)) ** 2).sum(1))


def limits():
    Y, a = lines(S0, T, armN, False)
    _, b = lines(F0, TR, armsF > 0.35, True)
    return Y, a, b


def seat(F, Y, a, b, front=0.005, back=0.003):
    "MakeHuman's form moved onto our skeleton, level by level"
    g = lambda x, s=2: gaussian_filter1d(np.interp(Y, Y[~np.isnan(x)], x[~np.isnan(x)]), s, mode="nearest")
    y = F[:, 1]
    at = lambda x: np.interp(y, Y, x)
    dx, dz = at(g(a[:, 2] - b[:, 2])), at(g(a[:, 3] - b[:, 3])) - 0.001
    leg = np.c_[F[:, 0] + np.sign(F[:, 0]) * dx * sm(np.abs(F[:, 0]), 0, 0.03), y, F[:, 2] + dz]
    # trunk: front and back follow the middle line, buttocks their own
    ff, fb = g(b[:, 0]), g(b[:, 1])
    tf, tb = g(a[:, 0]) + front, g(a[:, 1]) - back
    low = Y < 0.90
    sb = g(a[:, 6])
    fbb = g(b[:, 6])
    m = 1 - sm(Y, 0.84, 0.95)
    fb = fb * (1 - m) + fbb * m
    tb = tb * (1 - m) + (sb - 0.006) * m
    zf, zb, Tf, Tb = at(ff), at(fb), at(tf), at(tb)
    k = (Tf - Tb) / (zf - zb)
    z = Tb + (F[:, 2] - zb) * k
    # what stands out in front of the middle line (the breasts) keeps its size
    over = np.maximum(F[:, 2] - zf, 0)
    z = np.where(F[:, 2] > zf, Tf + over, z)
    hb, ha = g(b[:, 5]), g(a[:, 5])
    r = np.where(Y > 1.17, np.nan, (ha + 0.004) / hb)
    r = np.interp(Y, Y[~np.isnan(r)], r[~np.isnan(r)])
    r = 1 + (r - 1) * sm(Y, 0.98, 1.08)
    kx = at(gaussian_filter1d(r, 3))
    tr = np.c_[F[:, 0] * kx, y, z]
    w = sm(y, 0.715, 0.80)[:, None]
    return leg * (1 - w) + tr * w
