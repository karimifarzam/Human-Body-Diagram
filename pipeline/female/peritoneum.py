# Structures both have, but which run differently in a woman: they get a version of their own
from organs import *
import scipy.sparse as sp, scipy.sparse.linalg as sla
from scipy.spatial import cKDTree
from scipy.ndimage import gaussian_filter1d

OWN = set()  # names whose common version stays with the man


def rims(t):
    e = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    s = np.sort(e, 1)
    u, c = np.unique(s, axis=0, return_counts=True)
    b = u[c == 1]
    import collections

    nb = collections.defaultdict(list)
    for a, d in b:
        nb[a].append(d)
        nb[d].append(a)
    seen = set()
    out = []
    for a in list(nb):
        if a in seen:
            continue
        st = [a]
        comp = []
        while st:
            q = st.pop()
            if q in seen:
                continue
            seen.add(q)
            comp.append(q)
            st += nb[q]
        out.append(np.array(comp))
    return out


def laplace(v, t, fixed, val):
    n = len(v)
    I = []
    K = []
    W = []
    for k in range(3):
        i, j, o = t[:, (k + 1) % 3], t[:, (k + 2) % 3], t[:, k]
        a, b = v[i] - v[o], v[j] - v[o]
        c = np.clip((a * b).sum(1) / np.maximum(np.linalg.norm(np.cross(a, b), axis=1), 1e-12), 0.05, 4) / 2
        I.append(i)
        K.append(j)
        W.append(c)
    I, K, W = map(np.concatenate, (I, K, W))
    G = sp.coo_matrix((np.r_[W, W], (np.r_[I, K], np.r_[K, I])), (n, n)).tocsr()
    L = (sp.diags(np.asarray(G.sum(1)).ravel() + 1e-9) - G).tocsr()
    fr = np.ones(n, bool)
    fr[fixed] = False
    x = np.zeros(n)
    x[fixed] = val
    x[fr] = sla.spsolve(L[fr][:, fr].tocsc(), -L[fr][:, ~fr] @ x[~fr])
    return x


def bowel():
    "the sigmoid colon, slimmer and lifted clear of the left ovary; returns how it moved"
    p = m.one("Sigmoid colon", "organ")
    v0 = IN(m.v(p))
    t0 = m.t(p)
    key = np.round(v0 / 1e-5).astype(int)
    _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
    inv = inv.ravel()
    v = v0[first]
    t = inv[t0]
    t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]
    r = sorted(rims(t), key=len)[-2:]
    r.sort(key=lambda q: v[q][:, 0].mean())
    print("sigmoid rims", [(len(q), v[q].mean(0).round(3)) for q in r])  # first the rectum's
    u = laplace(v, t, np.concatenate(r), np.r_[np.zeros(len(r[0])), np.ones(len(r[1]))])
    g = np.linspace(0, 1, 80)
    c = []
    for x in g:
        w = np.exp(-(((u - x) / 0.018) ** 2))
        c.append((v * w[:, None]).sum(0) / w.sum())
    c = gaussian_filter1d(np.array(c), 2, axis=0, mode="nearest")
    at = np.stack([np.interp(u, g, c[:, k]) for k in range(3)], 1)
    b = sm(u, 0.03, 0.22) * (1 - sm(u, 0.72, 0.97))
    off = v - at
    new = at + off * (1 - 0.36 * b)[:, None] + b[:, None] * A(-0.002, 0.0125, -0.0060)
    print("course", c[::10].round(3).tolist())
    add("Sigmoid colon", new[inv], t0, mat=GUT, path=p["p"], nrm=welded(new[inv], t0))
    OWN.add("Sigmoid colon")
    return v, new - v


def follow(q, src, far=(0.004, 0.022)):
    "neighbours go along with what moved"
    v, d = src
    dd, i = cKDTree(v).query(q, k=6)
    w = 1 / (dd + 1e-4) ** 2
    w /= w.sum(1, keepdims=True)
    return q + (d[i] * w[..., None]).sum(1) * (1 - sm(dd[:, 0], *far))[:, None]


def runs(p):
    q = m.l(p)
    o = 0
    r = []
    for n in p["ls"]:
        r.append(q[o : o + n].copy())
        o += n
    return r


def carry(names, fn, sys_=None):
    for p in m.parts:
        if p["n"] not in names or p["s"] == "patch" or sys_ and p["s"] != sys_:
            continue
        OWN.add(p["n"])
        if p["v"][1]:
            v = fn(IN(m.v(p)))
            add(p["n"], v, m.t(p), sys=p["s"], mat=p["m"], side=p["d"], mirror=p["x"], piece=p["z"], path=p["p"], nrm=welded(v, m.t(p)))
        if p["l"][1]:
            line(p["n"], [np.c_[fn(IN(l[:, :3])), l[:, 3]] for l in runs(p)], p["s"], p["m"], p["d"], p["x"], p["p"])


# ---- ureters: past the neck of the uterus, under its artery, into the back of the bladder
def ureters():
    OWN.add("Ureter")
    for p in m.find("Ureter"):
        l = runs(p)[0]
        q = np.c_[IN(l[:, :3]), l[:, 3]]
        s = 1 if p["d"] == "l" else -1
        k = np.argmax(q[:, 1] > 0.866)
        up = q[k:]
        low = np.array(
            [
                [0.0125, 0.7885, 0.0005],
                [0.0185, 0.7915, -0.0045],
                [0.0275, 0.7990, -0.0145],
                [0.0350, 0.8110, -0.0245],
                [0.0405, 0.8290, -0.0315],
                [0.0425, 0.8480, -0.0315],
            ]
        ) * [s, 1, 1]
        g = curve(np.concatenate([low, up[:12:3, :3]]), 40)[:, :3]
        e = np.argmin(np.linalg.norm(g - up[0, :3], axis=1))
        r = np.full(e, q[2:20, 3].min())
        line("Ureter", [np.concatenate([np.c_[g[:e], r], up])], p["s"], p["m"], p["d"], p["x"], p["p"])
