# Hands the woman's body to the build: two smooth fields that carry every place of the man's body to hers, and
# the parts only she has. Those are stored where the fields would have found them in the man's body.
from paths import HIS, RAW
from surface import *
from groin import both, welded
from scipy.spatial import cKDTree
import field as F, pickle, json
import os

OUT_ = f"{RAW}/"

os.makedirs(OUT_, exist_ok=True)
STEP = 1e-5
# how far the engine goes across a surface to see how it turns
REACH = 0.003


def quantised(g):
    q = np.round(g.d / STEP).astype(int)
    assert abs(q).max() < 2**15 * 8
    h = F.Grid(g.h)
    h.d = q * STEP
    return h


def back(g, q, rounds=40):
    "where the field takes to q from (Newton), and how far off that is"
    p = q - g.disp(q)
    best = p.copy()
    e0 = np.full(len(q), 9.0)
    for k in range(rounds):
        r = q - g(p)
        e = np.linalg.norm(r, axis=1)
        b = e < e0
        best[b] = p[b]
        e0[b] = e[b]
        if e0.max() < 2e-7:
            break
        J = g.jac(best, 0.0015 if k % 2 else 0.004)
        s = np.linalg.solve(J, (q - g(best))[..., None])[..., 0]
        l = np.linalg.norm(s, axis=1, keepdims=True)
        p = best + s * np.minimum(1, 0.012 / np.maximum(l, 1e-9)) * (1.0 if k < 20 else 0.6)
    # Where the field folds, some places are met by none: these go along with those around them
    lost = e0 > 2e-4
    if lost.any() and not lost.all():
        d, i = cKDTree(q[~lost]).query(q[lost], k=min(8, int((~lost).sum())))
        d, i = d.reshape(len(d), -1), i.reshape(len(d), -1)
        w = 1 / np.maximum(d, 1e-5) ** 2
        best[lost] = q[lost] + ((best[~lost] - q[~lost])[i] * w[..., None]).sum(1) / w.sum(1)[:, None]
    return best, e0


def carried(g, p, n, h):
    "a normal as the engine carries it (`pose` in body.wgsl): two short ways across the surface, moved, and their cross product"
    a = np.where(np.abs(n[:, 1:2]) < 0.8, np.array([[0, 1.0, 0]]), np.array([[1.0, 0, 0]]))
    u = np.cross(a, n)
    u /= np.linalg.norm(u, axis=1, keepdims=True)
    w = np.cross(n, u)
    q = g(p)
    r = np.cross(g(p + h * u) - q, g(p + h * w) - q)
    return r / np.maximum(np.linalg.norm(r, axis=1, keepdims=True), 1e-12)


def carried_back(g, p, n, h, rounds=60):
    "normals that come out right when the engine carries them"
    unit = lambda x: x / np.maximum(np.linalg.norm(x, axis=1, keepdims=True), 1e-12)
    n = np.where(np.linalg.norm(n, axis=1, keepdims=True) > 0.5, n, np.array([[0, 1.0, 0]]))
    m = unit(np.einsum("nji,nj->ni", g.jac(p, h / 2), n))
    best, least = m.copy(), np.full(len(p), 9.0)
    for k in range(rounds):
        c = carried(g, p, m, h)
        e = np.linalg.norm(c - n, axis=1)
        b = e < least
        best[b], least[b] = m[b], e[b]
        # turned back by as much as it comes out turned
        m = unit(best + (n - carried(g, p, best, h)) * (0.8 if k % 3 else 0.35) + (0 if k < 40 else 0.02) * np.random.default_rng(k).normal(size=m.shape))
    return best


if __name__ == "__main__":
    IN_ = quantised(F.load(f"{HIS}/IN.npz"))
    OUT = quantised(F.load(f"{HIS}/OUT.npz"))
    W = pickle.load(open(f"{HIS}/woman.pkl", "rb"))
    PT = np.load(f"{HIS}/patch.npz")
    X = OUT(V)
    np.save(f"{HIS}/skin_f.npy", X)
    parts = list(W["parts"])
    # the skin between the legs: its edge is the edge of the skin around it, corner for corner, and so are the normals there
    v = PT["v"].copy()
    n = PT["n"].copy()
    b = len(PT["b"])
    print("edge", b, "off by mm", round(np.linalg.norm(v[:b] - X[PT["b"]], axis=1).max() * 1000, 3))
    v[:b] = X[PT["b"]]
    edge = V[PT["b"]]
    same = {}
    [same.setdefault(INV[i], []).append(i) for i in np.where(~GEN)[0]]
    nm = np.stack([np.mean([Vn[j] for j in same.get(INV[i], [i])], 0) for i in PT["b"]])
    nm /= np.linalg.norm(nm, axis=1, keepdims=True)
    parts.append(
        dict(
            n="Vulva",
            v=v,
            t=PT["t"],
            sys="skin",
            mat=10,
            d="l",
            x=True,
            z="",
            p=["Urogenital region", "Perineal region", "Regions of human body"],
            uv=np.zeros((len(v), 2)),
            nrm=n,
            mask=np.zeros(len(v)),
            seam=np.r_[np.ones(b, bool), np.zeros(len(v) - b, bool)],
            flat=np.zeros(len(v), bool),
            l=[],
        )
    )
    vs, ts, ls, lst = [], [], [], []
    nv = nt = nl = 0
    for p in parts:
        skin = p["sys"] == "skin"
        g = OUT if skin else IN_
        if len(p["v"]):
            q, e = back(g, p["v"])
            if skin:
                # The skin's normals are worked out in both bodies: here as it spans the gap in the man
                q[:b] = edge
                m = welded(*both(q, p["t"]))[: len(q)]
                m[:b] = nm
                e = np.linalg.norm(g(q) - p["v"], axis=1)
                print(p["n"], "off by mm: 95%", round(np.quantile(e, 0.95) * 1000, 3), "worst", round(e.max() * 1000, 2), "against the skin around in the man, degrees", np.degrees(np.arccos(np.clip((welded(*both(q, p["t"]))[:b] * nm).sum(1), -1, 1))).round()[::6].tolist())
            else:
                m = carried_back(g, q, p["nrm"], REACH)
            if not skin and (e > 2e-4).any():
                print("  ", p["n"], p["z"], "has no place in the man:", int((e > 2e-4).sum()), "corners, nearest within mm", round(e.max() * 1000, 1))
            vs.append(np.c_[q, p["v"], m, p["nrm"], p["mask"], p["uv"], p["seam"] * 1.0 + p["flat"] * 2.0])
            ts.append(p["t"])
        L = []
        for l in p["l"]:
            q, e = back(g, l[:, :3])
            ls.append(np.c_[q, l[:, 3], l[:, :3]])
            L.append(len(l))
            if e.max() > 2e-4:
                print("  ", p["n"], "line has no place in the man:", int((e > 2e-4).sum()), "points, nearest within mm", round(e.max() * 1000, 1))
        lst.append(
            dict(
                n=p["n"],
                d=p["d"],
                s=p["sys"],
                m=int(p["mat"]),
                x=bool(p["x"]),
                z=p["z"],
                p=list(p["p"]),
                v=[nv, len(p["v"])],
                t=[nt, len(p["t"])],
                l=[nl, sum(L)],
                ls=L,
            )
        )
        nv += len(p["v"])
        nt += len(p["t"])
        nl += sum(L)
    v = np.concatenate(vs)
    assert np.isfinite(v).all()
    v.astype("<f4").tofile(OUT_ + "woman_v.f32")
    np.concatenate(ts).astype("<u4").tofile(OUT_ + "woman_t.u32")
    np.concatenate(ls).astype("<f4").tofile(OUT_ + "woman_l.f32")
    np.stack([np.round(g.d / STEP).astype("<i4") for g in (IN_, OUT)]).tofile(OUT_ + "woman_field.i32")
    own = sorted(set(W["own"]) | {"Urinary bladder"})
    json.dump(
        dict(
            parts=lst,
            own=own,
            male=W["male"],
            grid=dict(n=[int(k) for k in IN_.n], lo=F.LO.tolist(), hi=(F.LO + IN_.h * (IN_.n - 1)).tolist(), step=STEP),
        ),
        open(OUT_ + "woman.json", "w"),
    )
    print(len(parts), "parts", nv, "corners", nt, "triangles", nl, "points of lines; field", IN_.n)
    print("own versions:", own)
