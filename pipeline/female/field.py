# A smooth displacement of space on a grid for x>=0; the other side is its mirror image.
import numpy as np, scipy.sparse as sp, time
from concurrent.futures import ThreadPoolExecutor

LO = np.array([0.0, -0.024, -0.176])
HI = np.array([0.376, 1.752, 0.176])


class Grid:
    def __init__(s, h):
        s.h = h
        s.n = np.round((HI - LO) / h).astype(int) + 1
        s.N = int(np.prod(s.n))
        s.d = np.zeros((*s.n, 3))

    def weights(s, p):
        "indices and trilinear weights of points with x>=0"
        q = (p - LO) / s.h
        q = np.clip(q, 0, s.n - 1 - 1e-6)
        i = np.floor(q).astype(int)
        f = q - i
        I = []
        Wt = []
        for a in (0, 1):
            for b in (0, 1):
                for c in (0, 1):
                    I.append((i[:, 0] + a) * s.n[1] * s.n[2] + (i[:, 1] + b) * s.n[2] + i[:, 2] + c)
                    Wt.append((f[:, 0] if a else 1 - f[:, 0]) * (f[:, 1] if b else 1 - f[:, 1]) * (f[:, 2] if c else 1 - f[:, 2]))
        return np.stack(I, 1), np.stack(Wt, 1)

    def disp(s, p):
        p = np.asarray(p, float)
        m = np.sign(p[:, 0])
        m[m == 0] = 1
        q = p.copy()
        q[:, 0] = np.abs(q[:, 0])
        I, w = s.weights(q)
        d = np.einsum("nk,nkj->nj", w, s.d.reshape(-1, 3)[I])
        d[:, 0] *= m
        return d

    def __call__(s, p):
        return np.asarray(p, float) + s.disp(p)

    def jac(s, p, e=None):
        e = e or s.h * 0.75
        return np.stack([(s(p + e * np.eye(3)[k]) - s(p - e * np.eye(3)[k])) / (2 * e) for k in range(3)], 2)


def lap(n, odd):
    "second differences, x=0 is a mirror: the sideways part changes sign there"

    def d2(m, mir=0):
        A = sp.diags([np.ones(m - 1), -2 * np.ones(m), np.ones(m - 1)], [-1, 0, 1]).tolil()
        A[0] = 0
        A[m - 1] = 0
        if mir == 1:
            A[0, 0] = -2
            A[0, 1] = 2
        return A.tocsr()

    I = [sp.eye(k, format="csr") for k in n]
    out = []
    out.append(sp.kron(sp.kron(d2(n[0], 0 if odd else 1), I[1]), I[2], format="csr"))
    out.append(sp.kron(sp.kron(I[0], d2(n[1])), I[2], format="csr"))
    out.append(sp.kron(sp.kron(I[0], I[1]), d2(n[2]), format="csr"))
    return out


def cross(n):
    def d1(m):
        A = sp.diags([-np.ones(m), np.ones(m - 1)], [0, 1]).tolil()
        A[m - 1] = 0
        return A.tocsr()

    I = [sp.eye(k, format="csr") for k in n]
    D = [d1(k) for k in n]
    return [
        sp.kron(sp.kron(D[0], D[1]), I[2], format="csr"),
        sp.kron(sp.kron(D[0], I[1]), D[2], format="csr"),
        sp.kron(sp.kron(I[0], D[1]), D[2], format="csr"),
    ]


def cg(A, b, x, M, tol, its, keep):
    r = (b - A @ x) * keep
    z = M * r
    p = z.copy()
    rz = r @ z
    b0 = max(np.sqrt((b * M * b).sum()), 1e-30)
    for k in range(its):
        q = (A @ p) * keep
        a = rz / (p @ q)
        x += a * p
        r -= a * q
        z = M * r
        n = r @ z
        if np.sqrt(n) / b0 < tol:
            break
        p = z + (n / rz) * p
        rz = n
    return x, k + 1


def solve(P, Q, w=None, steps=(0.032, 0.016, 0.008), lam=0.02, mem=0.0, tol=2e-4, its=500, start=None, verbose=True):
    "thin plate through the pairs P->Q; w: how much each pair counts. Points with x<0 are mirrored."
    P = np.asarray(P, float).copy()
    D = np.asarray(Q, float) - P
    neg = P[:, 0] < 0
    P[neg, 0] *= -1
    D[neg, 0] *= -1
    w = np.ones(len(P)) if w is None else np.asarray(w, float)
    g = None
    for h in steps:
        t = time.time()
        G = Grid(h)
        I, W = G.weights(P)
        base = start.disp if start is not None else None
        X = np.stack(np.meshgrid(*[LO[k] + h * np.arange(G.n[k]) for k in range(3)], indexing="ij"), -1).reshape(-1, 3)
        if g is not None:
            G.d = g.disp(X).reshape(*G.n, 3)
        elif start is not None:
            G.d = start.disp(X).reshape(*G.n, 3)
        R = np.repeat(np.arange(len(P)), 8)
        A = sp.csr_matrix((W.ravel(), (R, I.ravel())), (len(P), G.N))
        # every cell counts alike, however many points fall into it
        cell = np.asarray((sp.diags((w > 0) * 1.0) @ A).sum(0)).ravel()
        dens = A @ cell
        ww = w / np.maximum(dens, 1.0)
        AtA = (A.T @ sp.diags(ww) @ A).tocsr()
        S = {}
        for odd in (True, False):
            L = lap(G.n, odd)
            C = cross(G.n)
            S[odd] = sum(l.T @ l for l in L) + 2 * sum(c.T @ c for c in C)

        def one(k):
            odd = k == 0
            K = (AtA + lam * S[odd] + 1e-9 * sp.eye(G.N)).tocsr()
            keep = np.ones(G.N)
            if odd:
                keep.reshape(G.n)[0] = 0
            b = A.T @ (ww * D[:, k])
            x = G.d[..., k].ravel() * keep
            return cg(K, b, x, 1 / K.diagonal(), tol, its, keep)

        with ThreadPoolExecutor(3) as ex:
            r = list(ex.map(one, range(3)))
        for k in range(3):
            G.d[..., k] = r[k][0].reshape(G.n)
        e = np.linalg.norm(G(P) - P - D, axis=1)
        if verbose:
            print(
                f"grid {h*1000:.0f} mm {tuple(G.n)} steps {[x[1] for x in r]} left mm: middle {np.median(e)*1000:.2f} 95% {np.quantile(e,.95)*1000:.2f} worst {e.max()*1000:.1f}  {time.time()-t:.1f}s",
                flush=True,
            )
        g = G
    return g


def save(g, f):
    np.savez_compressed(f, h=g.h, d=g.d.astype("f4"))


def load(f):
    z = np.load(f)
    g = Grid(float(z["h"]))
    g.d = z["d"].astype(float)
    return g
