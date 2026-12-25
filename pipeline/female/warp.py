# Smooth warps of space from scattered pairs of points
import numpy as np, scipy.linalg as sl
from scipy.spatial.distance import cdist


class TPS:
    "f(x)=x + affine + sum c_i |x-x_i|  (biharmonic in space), with smoothing"

    def __init__(s, P, Q, lam=1e-4, w=None, cubic=False):
        s.P = np.asarray(P, float)
        s.cubic = cubic
        D = np.asarray(Q, float) - s.P
        n = len(P)
        s.m = s.P.mean(0)
        s.k = 1 / max(np.ptp(s.P, 0).max(), 1e-9)
        X = (s.P - s.m) * s.k
        K = s.phi(cdist(X, X))
        w = np.ones(n) if w is None else np.asarray(w, float)
        sign = 1 if cubic else -1
        K = sign * K
        K[np.arange(n), np.arange(n)] += lam * n / np.maximum(w, 1e-6)
        A = np.c_[np.ones(n), X]
        M = np.zeros((n + 4, n + 4))
        M[:n, :n] = K
        M[:n, n:] = A
        M[n:, :n] = A.T
        b = np.zeros((n + 4, 3))
        b[:n] = D
        x = sl.solve(M, b, assume_a="sym")
        s.c = sign * x[:n]
        s.a = x[n:]

    def phi(s, r):
        return r**3 if s.cubic else r

    def __call__(s, X, chunk=20000):
        X = np.asarray(X, float)
        o = np.empty_like(X)
        for i in range(0, len(X), chunk):
            Y = (X[i : i + chunk] - s.m) * s.k
            o[i : i + chunk] = X[i : i + chunk] + s.phi(cdist(Y, (s.P - s.m) * s.k)) @ s.c + np.c_[np.ones(len(Y)), Y] @ s.a
        return o


def vnormals(v, t):
    f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    n = np.zeros_like(v)
    for k in range(3):
        np.add.at(n, t[:, k], f)
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-15)


def sample(v, t, n, seed=0):
    "points spread evenly over a surface, with normals"
    f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    a = np.linalg.norm(f, axis=1)
    r = np.random.default_rng(seed)
    i = r.choice(len(t), n, p=a / a.sum())
    u = r.random((n, 2))
    b = u.sum(1) > 1
    u[b] = 1 - u[b]
    p = v[t[i, 0]] + u[:, :1] * (v[t[i, 1]] - v[t[i, 0]]) + u[:, 1:] * (v[t[i, 2]] - v[t[i, 0]])
    return p, f[i] / np.maximum(a[i], 1e-15)[:, None]


def spread(p, n, seed=0):
    "farthest point subset"
    if len(p) <= n:
        return np.arange(len(p))
    i = [int(np.random.default_rng(seed).integers(len(p)))]
    d = np.linalg.norm(p - p[i[0]], axis=1)
    for _ in range(n - 1):
        j = int(d.argmax())
        i.append(j)
        d = np.minimum(d, np.linalg.norm(p - p[j], axis=1))
    return np.array(i)
