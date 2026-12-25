# Bring MakeHuman's man into the pose and shape of our man; the woman gets the same pose.
import numpy as np, makehuman as mh, scipy.sparse as sp, scipy.sparse.linalg as sla
from man import Male

BODY = 13380
TR = mh.tris()
PAR = {n: b["parent"] for n, b in mh.RIG.items()}


def order():
    o = []
    seen = set()

    def go(n):
        if n in seen or not n:
            return
        go(PAR.get(n) or "")
        seen.add(n)
        o.append(n)

    for n in PAR:
        go(n)
    return o


ORD = order()
IDX = {n: i for i, n in enumerate(ORD)}
r, c, w = [], [], []
for n, l in mh.WT.items():
    if n not in IDX:
        continue
    for i, x in l:
        r.append(i)
        c.append(IDX[n])
        w.append(x)
W = sp.csr_matrix((w, (r, c)), (len(mh.V0), len(ORD)))
s = np.asarray(W.sum(1)).ravel()
s[s == 0] = 1
W = sp.diags(1 / s) @ W


def pose(v, G, t=np.zeros(3)):
    "G: world rotation per bone name; bones without one follow their parent"
    J = mh.joints(v)
    R = {}
    H = {}
    for n in ORD:
        p = PAR.get(n)
        h = J[n][0]
        R[n] = G[n] if n in G else (R[p] if p else np.eye(3))
        H[n] = h + t if not p else H[p] + R[p] @ (h - J[p][0])
    o = np.zeros_like(v)
    A = np.array([R[n] for n in ORD])
    B = np.array([H[n] - R[n] @ J[n][0] for n in ORD])
    MA = (W @ A.reshape(len(ORD), 9)).reshape(-1, 3, 3)
    MB = W @ B
    return np.einsum("nij,nj->ni", MA, v) + MB, {n: (H[n], H[n] + R[n] @ (J[n][1] - J[n][0])) for n in ORD}


def normals(v, t):
    f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    n = np.zeros_like(v)
    for k in range(3):
        np.add.at(n, t[:, k], f)
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


def lap(t, n):
    e = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    A = sp.coo_matrix((np.ones(len(e) * 2), (np.r_[e[:, 0], e[:, 1]], np.r_[e[:, 1], e[:, 0]])), (n, n)).tocsr()
    A.data[:] = 1
    d = np.asarray(A.sum(1)).ravel()
    d[d == 0] = 1
    return sp.eye(n) - sp.diags(1 / d) @ A


L = lap(TR, BODY)
L2 = L.T @ L


def smooth(d, c, a):
    "displacements d known with confidence c, smoothed with strength a"
    K = (sp.diags(c) + a * L2 + 1e-6 * sp.eye(BODY)).tocsc()
    s = sla.splu(K)
    return np.stack([s.solve(c * d[:, k]) for k in range(3)], 1)


def rot(a, b):  # best rotation taking centred a to b
    H = a.T @ b
    U, _, Vt = np.linalg.svd(H)
    D = np.diag([1, 1, np.sign(np.linalg.det(Vt.T @ U.T))])
    return Vt.T @ D @ U.T


def axis(ax, deg):
    a = np.radians(deg)
    x, y, z = np.array(ax, float) / np.linalg.norm(ax)
    c, s = np.cos(a), np.sin(a)
    C = 1 - c
    return np.array(
        [
            [c + x * x * C, x * y * C - z * s, x * z * C + y * s],
            [y * x * C + z * s, c + y * y * C, y * z * C - x * s],
            [z * x * C - y * s, z * y * C + x * s, c + z * z * C],
        ]
    )


def part_w(names):
    return np.asarray(W[:BODY, [IDX[n] for n in names if n in IDX]].sum(1)).ravel()


def mirror_rot(R):
    m = np.diag([-1, 1, 1.0])
    return m @ R @ m


NOT_SKIN = ("Hair", "Eyelash", "Nail", "Perionyx")


def our_skin():
    m = Male()
    mx = np.array([-1, 1, 1.0])
    V = []
    T = []
    N = []
    o = 0
    for p in m.of("skin"):
        if any(k in p["n"] for k in NOT_SKIN):
            continue
        v, t = m.v(p), m.t(p)
        V.append(v)
        T.append(t + o)
        N += [p["n"]] * len(v)
        o += len(v)
    return np.concatenate(V), np.concatenate(T), np.array(N)
