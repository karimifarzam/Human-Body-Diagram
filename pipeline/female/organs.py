# What only a woman has inside the pelvis, modelled at typical adult sizes where the scanned woman has it.
# Metres, in the space of the finished female body.
from paths import HIS
from skeleton import *
import field, trimesh
from warp import vnormals, TPS
from scipy.interpolate import CubicSpline, PchipInterpolator

IN = field.load(f"{HIS}/IN.npz")
mx = A(-1, 1, 1)
unit = lambda v: v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)
# material numbers of the atlas
BONE, MUSCLE, LIG, FASCIA, ARTERY, VEIN, NERVE, BRAIN, ORGAN, LUNG, SKIN, LYMPH, GUT, GLAND = range(14)
BURSA, FILM, LYMPHATIC = 18, 20, 21
FIG = ["Female internal genitalia", "Female genital system", "Visceral systems"]
FEG = ["Female external genitalia", "Female genital system", "Visceral systems"]
PARTS = []


def add(n, v, t, sys="organ", mat=ORGAN, side="", mirror=False, piece="", path=FIG, uv=None, nrm=None, mask=None, seam=None, flat=None):
    v = np.asarray(v, float)
    t = np.asarray(t, int)
    nrm = vnormals(v, t) if nrm is None else nrm
    PARTS.append(
        dict(
            n=n,
            v=v,
            t=t,
            sys=sys,
            mat=mat,
            d=side,
            x=mirror,
            z=piece,
            p=path,
            uv=np.zeros((len(v), 2)) if uv is None else uv,
            nrm=nrm,
            mask=np.zeros(len(v)) if mask is None else mask,
            seam=np.zeros(len(v), bool) if seam is None else seam,
            flat=np.zeros(len(v), bool) if flat is None else flat,
            l=[],
        )
    )
    return PARTS[-1]


def line(n, ls, sys, mat, side="", mirror=False, path=()):
    "ls: runs of points with their radius"
    PARTS.append(
        dict(
            n=n,
            v=np.zeros((0, 3)),
            t=np.zeros((0, 3), int),
            sys=sys,
            mat=mat,
            d=side,
            x=mirror,
            z="",
            p=list(path),
            uv=np.zeros((0, 2)),
            nrm=np.zeros((0, 3)),
            mask=np.zeros(0),
            seam=np.zeros(0, bool),
            flat=np.zeros(0, bool),
            l=[np.asarray(l, float) for l in ls],
        )
    )
    return PARTS[-1]


def curve(p, n=60, closed=False):
    "evenly spaced points on a smooth curve through p (any number of columns after the third come along)"
    p = np.asarray(p, float)
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p[:, :3], axis=0), axis=1))]
    c = CubicSpline(d, p)
    f = c(np.linspace(0, d[-1], n * 8))
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(f[:, :3], axis=0), axis=1))]
    return np.stack([np.interp(np.linspace(0, s[-1], n), s, f[:, k]) for k in range(f.shape[1])], 1)


def frames(c, w0):
    "tangent, the broad direction next to w0, and the third"
    t = unit(np.gradient(c, axis=0))
    w = np.broadcast_to(np.asarray(w0, float), c.shape)
    w = unit(w - (w * t).sum(1, keepdims=True) * t)
    return t, w, np.cross(t, w)


def carried(c, w0):
    "the same without a twist"
    t = unit(np.gradient(c, axis=0))
    w = np.zeros_like(c)
    q = np.asarray(w0, float)
    for i in range(len(c)):
        q = q - (q @ t[i]) * t[i]
        q = q / np.linalg.norm(q)
        w[i] = q
    return t, w, np.cross(t, w)


def sweep(c, rw, ra, w0=(1, 0, 0), k=28, ends=(True, True), power=2.0, frame=frames, shape=None, scale=(0.016, 0.055)):
    "a tube with an elliptical section; power>2 squares it off. ends: rounded or left as they are"
    c = np.asarray(c, float)
    n = len(c)
    rw = np.broadcast_to(np.asarray(rw, float), n)
    ra = np.broadcast_to(np.asarray(ra, float), n)
    T_, W_, N_ = frame(c, w0)
    a = np.arange(k + 1) / k * 2 * np.pi
    co, si = np.cos(a), np.sin(a)
    q = 2 / power
    co, si = np.sign(co) * np.abs(co) ** q, np.sign(si) * np.abs(si) ** q
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(c, axis=0), axis=1))]
    f = np.ones((n, k + 1)) if shape is None else shape(s / s[-1], a)
    v = c[:, None] + (co[None, :] * rw[:, None] * f)[..., None] * W_[:, None] + (si[None, :] * ra[:, None] * f)[..., None] * N_[:, None]
    g = 2 * np.pi * np.maximum(rw, ra).max()
    uv = np.stack(np.broadcast_arrays((a / (2 * np.pi) * max(1, round(g / scale[0])))[None, :], (s / scale[1])[:, None]), -1)
    t = []
    for i in range(n - 1):
        for j in range(k):
            p = i * (k + 1) + j
            t += [[p, p + 1, p + k + 1], [p + 1, p + k + 2, p + k + 1]]
    v = v.reshape(-1, 3)
    uv = uv.reshape(-1, 2)
    t = np.array(t)
    extra = []
    for e, i, sg in ((ends[0], 0, -1), (ends[1], n - 1, 1)):
        if not e:
            continue
        o = len(v)
        R_ = min(rw[i], ra[i])
        m = 5
        ring = []
        for h in range(1, m + 1):
            x = h / m * np.pi / 2
            q = (
                c[i]
                + sg * T_[i] * R_ * np.sin(x) * (1 if e is True else e)
                + (co * rw[i] * np.cos(x) * f[i])[:, None] * W_[i]
                + (si * ra[i] * np.cos(x) * f[i])[:, None] * N_[i]
            )
            ring.append(q)
        v = np.concatenate([v] + ring)
        uv = np.concatenate([uv] + [uv[i * (k + 1) : (i + 1) * (k + 1)]] * m)
        prev = i * (k + 1)
        for h in range(m):
            cur = o + h * (k + 1)
            for j in range(k):
                q = [[prev + j, prev + j + 1, cur + j], [prev + j + 1, cur + j + 1, cur + j]]
                extra += q if sg > 0 else [x[::-1] for x in q]
            prev = cur
    t = np.concatenate([t, np.array(extra, int).reshape(-1, 3)])
    ar = np.linalg.norm(np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]), axis=1)
    t = t[ar > 1e-14]
    return v, t, uv


def welded(v, t):
    "normals as if corners in one place were one"
    key = np.round(v / 1e-6).astype(int)
    _, i = np.unique(key, axis=0, return_inverse=True)
    i = i.ravel()
    f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    a = np.zeros((i.max() + 1, 3))
    [np.add.at(a, i[t[:, k]], f) for k in range(3)]
    return unit(a)[i]


def tube(n, c, rw, ra=None, **k):
    kw = {x: k.pop(x) for x in ("w0", "k", "ends", "power", "frame", "shape", "scale") if x in k}
    v, t, uv = sweep(c, rw, rw if ra is None else ra, **kw)
    return add(n, v, t, uv=uv, nrm=welded(v, t), **k)


# ---- the uterus: seven and a half centimetres long, leaning forward over the bladder
UL = 0.0745
OS = A(0, 0.8005, -0.0212)


def uterus():
    s = np.linspace(0, UL, 150)
    ang = np.radians(np.interp(s, [0, 0.022, 0.036, 0.050, UL], [47, 45, 41, 37, 34]))
    ds = np.gradient(s)
    c = np.stack([0 * s, np.r_[0, np.cumsum((np.sin(ang) * ds)[1:])], np.r_[0, np.cumsum((np.cos(ang) * ds)[1:])]], 1) + OS
    k = [0, 0.0012, 0.004, 0.009, 0.016, 0.024, 0.030, 0.036, 0.044, 0.052, 0.059, 0.0645, 0.069, 0.0722, UL]
    w = PchipInterpolator(k, [0.0052, 0.0092, 0.0118, 0.0130, 0.0133, 0.0127, 0.0122, 0.0138, 0.0178, 0.0220, 0.0246, 0.0236, 0.0190, 0.0128, 0])(s)
    a = PchipInterpolator(k, [0.0045, 0.0082, 0.0104, 0.0113, 0.0114, 0.0106, 0.0100, 0.0109, 0.0128, 0.0143, 0.0148, 0.0137, 0.0108, 0.0072, 0])(s)
    return s, c, np.maximum(w, 1e-5), np.maximum(a, 1e-5)


US, UC, UW, UA = uterus()
UT, UX, UN = frames(UC, (1, 0, 0))  # UN looks up and back or down and forward: made to look forward
if UN[60] @ A(0, -1, 1) < 0:
    UN = -UN


def on_uterus(s, x, a):
    "place by way along the axis, and across and forward as shares of the half breadth and depth"
    i = np.interp(s, US, np.arange(len(US)))
    f = lambda q: np.stack([np.interp(i, np.arange(len(q)), q[:, k]) for k in range(3)], -1)
    g = lambda q: np.interp(i, np.arange(len(q)), q)
    return f(UC) + f(UX) * np.expand_dims(np.asarray(x) * g(UW), -1) + f(UN) * np.expand_dims(np.asarray(a) * g(UA), -1)


CUT = [("Cervix of uterus", 0, 0.0270), ("Isthmus of uterus", 0.0270, 0.0345), ("Body of uterus", 0.0345, 0.0600), ("Fundus of uterus", 0.0600, UL)]


def build_uterus():
    k = 56
    a = np.arange(k + 1) / k * 2 * np.pi
    UTER = ["Uterus"] + FIG

    def ring(s):
        # a little fuller behind than in front, and the corners where the tubes leave drawn out
        co, si = np.cos(a), np.sin(a)
        horn = np.exp(-(((s - 0.0608) / 0.0042) ** 2)) * np.exp(-((np.abs(si) / 0.30) ** 2)) * 0.16
        f = 1 + horn
        back = np.where(si < 0, 1.07, 0.95)
        q = on_uterus(np.full(k + 1, s), co * f, si * back)
        return q

    full = np.unique(
        np.r_[
            np.linspace(0, 0.004, 8),
            np.linspace(0.004, UL - 0.006, 70),
            UL - 0.006 + 0.006 * np.sin(np.linspace(0, 1, 12) * np.pi / 2),
            [c[1] for c in CUT[1:]],
        ]
    )
    whole = np.stack([ring(s) for s in full])
    V_ = whole.reshape(-1, 3)
    n = len(full)
    T_ = []
    for i in range(n - 1):
        for j in range(k):
            p = i * (k + 1) + j
            T_ += [[p, p + 1, p + k + 1], [p + 1, p + k + 2, p + k + 1]]
    T_ = np.array(T_)
    N0 = welded(V_, T_)
    if ((V_ - UC.mean(0)) * N0).sum() < 0:
        T_ = T_[:, ::-1]
        N0 = -N0
    for name, s0, s1 in CUT:
        i0 = int(np.argmin(abs(full - s0)))
        i1 = int(np.argmin(abs(full - s1)))
        keep = (T_.min(1) >= i0 * (k + 1)) & (T_.max(1) < (i1 + 1) * (k + 1))
        t = T_[keep] - i0 * (k + 1)
        v = V_[i0 * (k + 1) : (i1 + 1) * (k + 1)]
        nn = N0[i0 * (k + 1) : (i1 + 1) * (k + 1)]
        m = len(v)
        seam = np.zeros(m, bool)
        flat = np.zeros(m, bool)
        add_v = [v]
        add_t = [t]
        add_n = [nn]
        sm_ = [seam]
        fl = [flat]
        o = m
        for i, sg, real in ((i0, -1, s0 > 0), (i1, 1, s1 < UL)):
            r = V_[i * (k + 1) : (i + 1) * (k + 1)]
            local = (i - i0) * (k + 1)
            if real:
                seam[local : local + k + 1] = True
            q = r if real else r
            c = q[:-1].mean(0)
            nrm = sg * unit(np.interp(full[i], US, np.arange(len(US))) * 0 + UT[int(np.interp(full[i], US, np.arange(len(US))))])
            vv = np.concatenate([q, c[None]])
            tt = np.array([[j, j + 1, k + 1] for j in range(k)])
            f = np.cross(vv[tt[0, 1]] - vv[tt[0, 0]], vv[tt[0, 2]] - vv[tt[0, 0]])
            tt = tt if f @ nrm > 0 else tt[:, ::-1]
            add_v.append(vv)
            add_t.append(tt + o)
            add_n.append(np.broadcast_to(nrm, vv.shape))
            sm_.append(np.full(len(vv), real))
            fl.append(np.full(len(vv), real))
            o += len(vv)
        v = np.concatenate(add_v)
        t = np.concatenate(add_t)
        ar = np.linalg.norm(np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]), axis=1)
        add("Uterus", v, t[ar > 1e-13], piece=name, path=UTER, nrm=np.concatenate(add_n), seam=np.concatenate(sm_), flat=np.concatenate(fl))
    # the cavity: a flat triangle with its corners at the tubes, and the canal through the neck
    s = np.linspace(0.002, 0.0625, 70)
    w = PchipInterpolator(
        [0.002, 0.006, 0.015, 0.024, 0.0285, 0.036, 0.046, 0.055, 0.0598, 0.0625],
        [0.0022, 0.0026, 0.0034, 0.0026, 0.0018, 0.0034, 0.0078, 0.0130, 0.0160, 0.0085],
    )(s)
    d = PchipInterpolator([0.002, 0.015, 0.0285, 0.040, 0.055, 0.0625], [0.0014, 0.0018, 0.0014, 0.0020, 0.0023, 0.0012])(s)
    c = on_uterus(s, 0 * s, 0 * s)
    q = s < 0.0285
    j = int(q.sum())
    tube("Canal of cervix", c[: j + 1], w[: j + 1], d[: j + 1], path=UTER, k=32, power=2.3)
    tube("Endometrium", c[j:], w[j:], d[j:], path=UTER, k=36, power=2.6)


# ---- tubes and ovaries (left; the other side mirrors them)
HORN = on_uterus(A(0.0608), A(1.10), A(0.0))[0]
OV = A(0.0395, 0.8325, 0.0085)
OVA = unit(A(0.10, 0.93, -0.34))
OVR = A(0.0082, 0.0152, 0.0060)  # middle, long axis, half thickness, half length, half breadth


def ovary():
    # an almond, its surface slightly uneven
    ax = OVA
    out = unit(A(1, 0, 0.25) - (A(1, 0, 0.25) @ ax) * ax)
    br = np.cross(ax, out)
    nu, nv = 40, 26
    u = np.arange(nu + 1) / nu * 2 * np.pi
    th = np.linspace(0, np.pi, nv + 1)
    rng = np.random.default_rng(4)
    d = unit(rng.normal(size=(26, 3)))
    am = rng.uniform(0.5, 1, 26)
    n = np.stack([np.outer(np.sin(th), np.cos(u)), np.outer(np.cos(th), np.ones(nu + 1)), np.outer(np.sin(th), np.sin(u))], -1)
    b = (np.exp((n @ d.T - 1) * 38) * am).sum(-1)
    r = 1 + 0.050 * b - 0.02
    v = OV + (n * r[..., None]) @ np.stack([out * OVR[0], ax * OVR[1], br * OVR[2]])
    v = v.reshape(-1, 3)
    t = []
    for i in range(nv):
        for j in range(nu):
            p = i * (nu + 1) + j
            t += [[p, p + 1, p + nu + 1], [p + 1, p + nu + 2, p + nu + 1]]
    t = np.array(t)
    a = np.linalg.norm(np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]), axis=1)
    t = t[a > 1e-14]
    nn = welded(v, t)
    if ((v - OV) * nn).sum() < 0:
        t = t[:, ::-1]
        nn = -nn
    add("Ovary", v, t, side="l", mirror=True, mat=GLAND, nrm=nn)


OV_TOP = OV + OVA * OVR[1]
OV_LOW = OV - OVA * OVR[1]
TP = [
    HORN - A(0.0015, 0, 0),
    HORN + A(0.0050, 0.0004, -0.0012),
    HORN + A(0.0100, 0.0012, -0.0030),
    A(0.0380, 0.8432, 0.0200),
    A(0.0432, 0.8462, 0.0190),
    A(0.0472, 0.8508, 0.0150),
    A(0.0474, 0.8556, 0.0085),
    A(0.0440, 0.8582, 0.0022),
    A(0.0398, 0.8566, -0.0014),
    A(0.0370, 0.8522, -0.0016),
]


def tubes_():
    c = curve(TP, 150)
    s = np.linspace(0, 1, 150)
    wig = np.sin(s * 46) * np.exp(-(((s - 0.62) / 0.22) ** 2))
    T_, W_, N_ = carried(c, (0, 1, 0))
    c = c + W_ * (wig * 0.0011)[:, None] + N_ * (np.cos(s * 39) * np.exp(-(((s - 0.6) / 0.2) ** 2)) * 0.0011)[:, None]
    r = PchipInterpolator([0, 0.05, 0.28, 0.38, 0.52, 0.78, 0.90, 1], [0.0021, 0.0017, 0.0016, 0.0021, 0.0032, 0.0040, 0.0034, 0.0036])(s)
    P = ["Uterine tube"] + FIG
    kw = dict(side="l", mirror=True, path=P, k=22, frame=carried, w0=(0, 1, 0))
    i, j = int(0.36 * 150), int(0.90 * 150)
    tube("Uterine tube", c[: i + 1], r[: i + 1], piece="Isthmus of uterine tube", **kw)
    tube("Uterine tube", c[i : j + 1], r[i : j + 1], piece="Ampulla of uterine tube", **kw)
    # funnel: opens over the upper end of the ovary, its rim frayed into fringes
    e = c[j:]
    d = unit(e[-1] - e[-6])
    L = 0.0085
    f = np.concatenate([e, e[-1] + d * np.linspace(0.0008, L, 16)[:, None]])
    m = len(e)
    rr = np.r_[r[j:], PchipInterpolator([0, 0.25, 0.6, 1], [r[-1], 0.0041, 0.0060, 0.0086])(np.linspace(0.09, 1, 16))]
    T2, W2, N2 = carried(f, (0, 1, 0))
    k = 60
    a = np.arange(k + 1) / k * 2 * np.pi
    q = np.clip((np.arange(len(f)) - m) / 16, 0, 1)
    wav = 1 + 0.10 * q[:, None] * np.cos(a * 12)
    vo = f[:, None] + rr[:, None, None] * wav[..., None] * (np.cos(a)[None, :, None] * W2[:, None] + np.sin(a)[None, :, None] * N2[:, None])
    vi = (
        f[:, None]
        + T2[:, None] * 0.0002
        + np.maximum(rr - 0.0007, 0.0008)[:, None, None]
        * wav[..., None]
        * (np.cos(a)[None, :, None] * W2[:, None] + np.sin(a)[None, :, None] * N2[:, None])
    )
    n = len(f)
    v = np.concatenate([vo.reshape(-1, 3), vi.reshape(-1, 3)])
    t = []
    o = n * (k + 1)
    for i_ in range(n - 1):
        for j_ in range(k):
            p = i_ * (k + 1) + j_
            t += [[p, p + 1, p + k + 1], [p + 1, p + k + 2, p + k + 1]]
            p += o
            t += [[p, p + k + 1, p + 1], [p + 1, p + k + 1, p + k + 2]]
    for j_ in range(k):
        p = (n - 1) * (k + 1) + j_
        t += [[p, p + 1, p + o], [p + 1, p + 1 + o, p + o]]
    t = np.array(t)
    add("Uterine tube", v, t, side="l", mirror=True, path=P, piece="Infundibulum of uterine tube", nrm=welded(v, t))
    V2, T3, N3 = [], [], []
    base = 0
    rng = np.random.default_rng(7)
    toward = OV_TOP - f[-1]
    for h in range(13):
        x = (h + 0.5 * rng.uniform(0.6, 1.4)) / 13 * 2 * np.pi
        rad = np.cos(x) * W2[-1] + np.sin(x) * N2[-1]
        p0 = f[-2] + rad * rr[-2] * 0.98
        ln = rng.uniform(0.0062, 0.0098)
        lead = max(0, rad @ unit(toward))
        ln *= 1 + 0.55 * lead
        out = unit(rad * 0.55 + T2[-1] * 0.85)
        bend = unit(T2[-1] * 0.9 - rad * 0.35 + unit(toward) * 0.5 * lead)
        g = curve([p0 - out * 0.001, p0 + out * ln * 0.35, p0 + out * ln * 0.62 + bend * ln * 0.18, p0 + out * ln * 0.72 + bend * ln * 0.42], 14)
        wv = np.linspace(0, 1, 14)
        v, t, _ = sweep(g, 0.0013 * (1 - 0.55 * wv) * (1 + 0.18 * np.sin(wv * 17 + h)), 0.00042 * (1 - 0.3 * wv), w0=np.cross(out, rad) + 1e-3, k=10)
        V2.append(v)
        T3.append(t + base)
        N3.append(welded(v, t))
        base += len(v)
    add(
        "Uterine tube",
        np.concatenate(V2),
        np.concatenate(T3),
        side="l",
        mirror=True,
        path=P,
        piece="Fimbriae of uterine tube",
        nrm=np.concatenate(N3),
    )
    return c


# ---- vagina and urethra
INTRO = A(0, 0.7335, 0.0085)
MEATUS = A(0, 0.7375, 0.0182)
VC = curve(
    [A(0, 0.8015, -0.0236), A(0, 0.7965, -0.0229), A(0, 0.7880, -0.0209), A(0, 0.7740, -0.0140), A(0, 0.7560, -0.0030), A(0, 0.7435, 0.0040), INTRO],
    110,
)


def vagina():
    n = 110
    s = np.linspace(0, 1, n)
    w = PchipInterpolator([0, 0.10, 0.22, 0.45, 0.70, 0.88, 1], [0.0168, 0.0170, 0.0160, 0.0148, 0.0128, 0.0105, 0.0088])(s)
    a = PchipInterpolator([0, 0.06, 0.14, 0.24, 0.36, 0.50, 0.80, 1], [0.0132, 0.0130, 0.0112, 0.0082, 0.0064, 0.0056, 0.0052, 0.0050])(s)
    k = 44
    T_, W_, N_ = frames(VC, (1, 0, 0))
    th = np.arange(k + 1) / k * 2 * np.pi
    q = 2 / 2.7
    co, si = np.sign(np.cos(th)) * np.abs(np.cos(th)) ** q, np.sign(np.sin(th)) * np.abs(np.sin(th)) ** q
    fold = 1 + 0.018 * np.sin(s * 70) * np.clip((s - 0.2) * 5, 0, 1)
    low = VC[:, None] + (co[None] * (w * fold)[:, None])[..., None] * W_[:, None] + (si[None] * (a * fold)[:, None])[..., None] * N_[:, None]
    fw = 1 if N_[0] @ UN[20] > 0 else -1  # the same corner of both rings lies in front

    def neck(x, up):  # ring round the neck of the uterus: deeper behind than in front; x: how far out from it
        f = fw * np.sin(th)
        return on_uterus(np.clip(0.0125 - 0.0040 * f + up, 0.0, 0.03), np.cos(th) * x, f * x)

    # upward from the first ring: bulge, turn inward, meet the neck
    m = 14
    u = np.linspace(0, 1, m + 1)[1:]
    p0 = low[0]
    p3 = neck(1.0, 0.0008)
    p1 = p0 - T_[0] * 0.0075
    p2 = neck(1.45, 0.0052)
    top = [(1 - x) ** 3 * p0 + 3 * (1 - x) ** 2 * x * p1 + 3 * (1 - x) * x * x * p2 + x**3 * p3 for x in u][::-1]
    g = np.concatenate([np.stack(top), low])
    v = g.reshape(-1, 3)
    t = []
    for i in range(len(g) - 1):
        for j in range(k):
            b = i * (k + 1) + j
            t += [[b, b + 1, b + k + 1], [b + 1, b + k + 2, b + k + 1]]
    t = np.array(t)
    nn = welded(v, t)
    if ((v - np.repeat(g.mean(1), k + 1, 0)) * nn).sum() < 0:
        t = t[:, ::-1]
        nn = -nn
    add("Vagina", v, t, nrm=nn)


NECK = A(0, 0.7745, 0.0030)


def urethra():
    c = curve([NECK + A(0, 0.002, -0.0002), A(0, 0.7660, 0.0062), A(0, 0.7520, 0.0118), MEATUS], 50)
    tube(
        "Female urethra",
        c,
        PchipInterpolator([0, 0.1, 0.5, 1], [0.0042, 0.0036, 0.0033, 0.0030])(np.linspace(0, 1, 50)),
        k=22,
        path=["Urinary system", "Visceral systems"],
    )


# ---- bladder: ours, drawn into the smaller space behind the pubic bones
BM = A(
    [0, 0.788, -0.018],
    [0, 0.805, -0.047],
    [0, 0.841, -0.044],
    [0, 0.833, -0.015],
    [0, 0.822, 0.010],
    [0, 0.807, 0.030],
    [0, 0.790, 0.005],
    [0.044, 0.815, -0.015],
    [-0.044, 0.815, -0.015],
    [0.030, 0.803, 0.010],
    [-0.030, 0.803, 0.010],
    [0.030, 0.826, -0.038],
    [-0.030, 0.826, -0.038],
)
BF = A(
    [0, 0.7745, 0.003],
    [0, 0.7850, -0.0040],
    [0, 0.7985, 0.0008],
    [0, 0.8065, 0.0090],
    [0, 0.8150, 0.0215],
    [0, 0.8095, 0.0305],
    [0, 0.7870, 0.0155],
    [0.0290, 0.7945, 0.0060],
    [-0.0290, 0.7945, 0.0060],
    [0.0205, 0.7990, 0.0220],
    [-0.0205, 0.7990, 0.0220],
    [0.0200, 0.7930, -0.0040],
    [-0.0200, 0.7930, -0.0040],
)
BW = TPS(BM, BF, 2e-6)


def bladder():
    p = m.one("Urinary bladder", "organ")
    q = trimesh.Trimesh(BW(IN(m.v(p))), m.t(p), process=True)
    c = q.split(only_watertight=False)
    print("bladder pieces", [len(x.vertices) for x in c])
    V_, T_ = [], []
    o = 0
    for x in c:
        if len(x.vertices) < 100:
            continue
        x = x.subdivide_loop(iterations=1)
        L = trimesh.smoothing.laplacian_calculation(x, equal_weight=True)
        w = np.asarray(x.vertices).copy()
        w0 = w.copy()
        for k in range(26):
            w = w + 0.5 * (L @ w - w) if k % 2 == 0 else w - 0.52 * (L @ w - w)
        tip = np.exp(-((np.linalg.norm(w0 - A(0, 0.8095, 0.0305), axis=1) / 0.018) ** 2))[:, None]
        for k in range(420):
            w = w + 0.5 * tip * (L @ w - w)
        V_.append(w)
        T_.append(np.asarray(x.faces) + o)
        o += len(w)
    add("Urinary bladder", np.concatenate(V_), np.concatenate(T_), path=p["p"])


def build():
    PARTS.clear()
    build_uterus()
    ovary()
    c = tubes_()
    vagina()
    urethra()
    bladder()
    return c
