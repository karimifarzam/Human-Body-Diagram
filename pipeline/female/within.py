# Which points lie inside a closed surface: rays along three axes, two of three decide
import numpy as np


class Within:
    def __init__(s, v, t, cell=0.003):
        s.v = v
        s.ax = []
        for a in range(3):
            b, c = (a + 1) % 3, (a + 2) % 3
            q = v[t][:, :, [b, c, a]]
            lo = np.floor(q[:, :, :2].min(1) / cell).astype(int)
            hi = np.floor(q[:, :, :2].max(1) / cell).astype(int)
            n = hi - lo + 1
            cnt = n[:, 0] * n[:, 1]
            idx = np.repeat(np.arange(len(t)), cnt)
            k = np.arange(cnt.sum()) - np.repeat(np.r_[0, np.cumsum(cnt)[:-1]], cnt)
            i = lo[idx, 0] + k // n[idx, 1]
            j = lo[idx, 1] + k % n[idx, 1]
            key = (i + 5000) * 20000 + (j + 5000)
            o = np.argsort(key, kind="stable")
            s.ax.append((b, c, a, q, key[o], idx[o]))
        s.cell = cell

    def rays(s, p, which):
        b, c, a, q, key, idx = s.ax[which]
        u = p[:, [b, c]] + np.array([1.3e-6, 2.7e-6])
        w = p[:, a]
        k = (np.floor(u[:, 0] / s.cell).astype(int) + 5000) * 20000 + np.floor(u[:, 1] / s.cell).astype(int) + 5000
        i0 = np.searchsorted(key, k, "left")
        i1 = np.searchsorted(key, k, "right")
        n = i1 - i0
        pi = np.repeat(np.arange(len(p)), n)
        e = np.repeat(i0, n) + np.arange(n.sum()) - np.repeat(np.r_[0, np.cumsum(n)[:-1]], n)
        T = q[idx[e]]
        P = u[pi]
        A_, B_, C_ = T[:, 0], T[:, 1], T[:, 2]
        f = lambda x, y, z: (y[:, 0] - x[:, 0]) * (z[:, 1] - x[:, 1]) - (y[:, 1] - x[:, 1]) * (z[:, 0] - x[:, 0])
        P3 = P
        d = f(A_, B_, C_)
        w0 = f(P3, B_, C_) / np.where(d == 0, 1, d)
        w1 = f(P3, C_, A_) / np.where(d == 0, 1, d)
        w2 = 1 - w0 - w1
        hit = (d != 0) & (w0 >= 0) & (w1 >= 0) & (w2 >= 0)
        h = w0 * A_[:, 2] + w1 * B_[:, 2] + w2 * C_[:, 2]
        up = np.bincount(pi[hit & (h > w[pi])], minlength=len(p))
        dn = np.bincount(pi[hit & (h <= w[pi])], minlength=len(p))
        return (up % 2) + (dn % 2)

    def __call__(s, p, chunk=20000):
        p = np.asarray(p, float)
        r = np.zeros(len(p), int)
        for i in range(0, len(p), chunk):
            for a in range(3):
                r[i : i + chunk] += s.rays(p[i : i + chunk], a)
        return r >= 3
