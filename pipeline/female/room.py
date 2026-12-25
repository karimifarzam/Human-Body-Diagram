# Step 8. The skin gives way where something inside would come through that does not in the man.
from surface import *
from within import Within
from scipy.spatial import cKDTree
from paths import HIS
import field


def closed(X, P=None):
    keep = T if P is None else T[~GEN[T].any(1)]
    v = [X, X * mx]
    t = [keep, keep[:, ::-1] + len(X)]
    o = 2 * len(X)
    if P is not None:
        for s in (1, -1):
            v.append(P["v"] * np.array([s, 1, 1.0]))
            t.append(P["t"][:, ::s] + o)
            o += len(P["v"])
    return np.concatenate(v), np.concatenate(t)


def depth(v, q):
    return cKDTree(v).query(q)[0]


def clear(g, f, want, PT, rounds, wide=0.030):
    "Pushes the skin out, smoothly around each place, where one of the inner places f is not as deep below it as wanted"
    for it in range(rounds):
        X = g(V)
        n = vnormals(X, T)
        W = Within(*closed(X, PT))
        d, i = cKDTree(X).query(f)
        s = ((f - X[i]) * n[i]).sum(1)
        o = ~W(f)
        need = np.where(o, d, -np.abs(s)) + want
        bad = need > 0
        print(it, "outside", o.sum(), "deepest mm", round(d[o].max() * 1000, 2) if o.any() else 0, "too close", bad.sum(), flush=True)
        if not bad.any() or (o.sum() < 40 and it > 1):
            break
        dd, ii = cKDTree(X[i[bad]]).query(X, k=min(60, int(bad.sum())), distance_upper_bound=0.08)
        dd, ii = dd.reshape(len(X), -1), ii.reshape(len(X), -1)
        w_ = wide if it == 0 else 0.014
        val = np.where(np.isfinite(dd), need[bad][np.minimum(ii, bad.sum() - 1)] * np.exp(-((np.minimum(dd, 1) / w_) ** 2)), 0).max(1)
        push = np.maximum(val * 1.03, 0)
        idx = np.unique(np.r_[np.random.default_rng(it).permutation(len(V))[:60000], np.where(push > 2e-4)[0]])
        idx = idx[~GEN[idx]]
        g = field.solve(V[idx], X[idx] + n[idx] * push[idx, None], lam=0.015, steps=(0.008,), start=g, verbose=False, its=140, tol=5e-4)
    return g


def run():
    m = sk.m
    g = field.load(f"{HIS}/OUT0.npz")
    PT = np.load(f"{HIS}/patch.npz")
    v, t = closed(V)
    Wm = Within(v, t)
    X = g(V)
    tr = cKDTree(X)

    def near(names, low, high):
        "Places of these systems less than 12 mm below her skin, between two heights, where they are, and which they are"
        q = [m.v(p) if len(m.v(p)) else m.l(p)[:, :3] for p in m.parts if names(p)]
        q = np.concatenate(q)
        f = IN(q)
        f = np.c_[abs(f[:, 0]), f[:, 1:]]
        ok = (tr.query(f)[0] < 0.012) & (f[:, 1] > low) & (f[:, 1] < high) & (f[:, 0] < 0.17)
        q, f = q[ok], f[ok]
        ok = Wm(q)
        return q[ok], f[ok]

    inner = lambda p: p["s"] not in ("skin", "patch", "brain", "organ") and "penis" not in p["n"] and "testi" not in p["n"]
    _, f = near(inner, 0.09, 0.70)
    print("places near the skin of the legs", len(f))
    g = clear(g, f, 0.0016, PT, 4)
    g = flanks(g)
    # Narrowed, the chest must leave as much room over muscles and fascia as it does in the man, up to those 1.6 mm.
    # The points of the hip bones need it too, and there the skin rises softly.
    for low, high, wide in ((0.90, 1.16, 0.014), (0.80, 0.90, 0.030)):
        q, f = near(lambda p: p["s"] in ("muscle", "fascia", "bone"), low, high)
        trunk = cKDTree(X[armN]).query(f)[0] > 0.028  # where the arm hangs beside it, there is no room to give
        q, f = q[trunk], f[trunk]
        print("and of the trunk", len(f))
        g = clear(g, f, np.minimum(cKDTree(np.r_[V, V * mx]).query(q)[0], 0.0016), PT, 3, wide)
    field.save(g, f"{HIS}/OUT.npz")
    X = g(V)
    np.save(f"{HIS}/skin_f.npy", X)
    return g


def flanks(g):
    "the chest a little narrower: all of its side and back shift evenly, the arm stays"
    X = g(V)
    x, y, z = X.T
    wy = sm(y, 1.02, 1.10) * (1 - sm(y, 1.195, 1.265))
    front = sm(z, 0.004, 0.045)
    low = 1 - sm(y, 1.105, 1.142)
    side = sm(x, 0.070, 0.140) * wy * np.maximum(front, low)
    back = sm(-z, 0.045, 0.090) * (1 - sm(x, 0.085, 0.135)) * wy
    d = np.zeros_like(X)
    d[:, 0] = -0.0095 * side
    d[:, 2] = 0.0045 * back
    d[armN | (x > 0.170)] = 0
    from skin import spread_add

    d = np.stack([spread_add(d[:, k]) for k in range(3)], 1)
    d[:, 0] *= sm(x, 0.0, 0.02)
    idx = np.unique(np.r_[np.random.default_rng(9).permutation(len(V))[:60000], np.where(np.linalg.norm(d, axis=1) > 2e-4)[0][::2]])
    idx = idx[~GEN[idx]]
    g = field.solve(V[idx], X[idx] + d[idx], lam=0.015, steps=(0.008,), start=g, verbose=False, its=160, tol=5e-4)
    print("chest narrower by up to mm", round(np.linalg.norm(d, axis=1).max() * 1000, 1))
    return g


if __name__ == "__main__":
    run()
