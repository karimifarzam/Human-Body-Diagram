# Ligaments, erectile tissue, vessels, nerves and lymph paths of the female pelvis
from peritoneum import *

LIGP = ["Ligaments of uterus"] + FIG
VULVA = ["Vulva"] + FEG
ILIAC = [
    "Anterior division of internal iliac artery",
    "Internal iliac artery",
    "Common iliac artery",
    "Aortic bifurcation",
    "Aorta",
    "Systemic arteries",
    "Arterial system",
]
AORTA = ["Abdominal aorta", "Aorta", "Systemic arteries", "Arterial system"]
VILIAC = [
    "Internal iliac vein",
    "Common iliac vein",
    "Inferior vena cava (abdominal part)",
    "Inferior vena cava (thoracic part)",
    "Systemic veins",
    "Venous system",
]
LP = ["Deep lymphatic vessels", "Lymphatic vessels", "Lymphatic system"]


def way(p, r, n=40, wind=0, turns=0, seed=1, fade=0.12):
    "a vessel through the points p; r: radius at the start and the end (metres); wind: how far it winds"
    c = curve(np.array(p, float), n)
    s = np.linspace(0, 1, n)
    if wind:
        T_, W_, N_ = carried(c, (0.3, 0.2, 1))
        rg = np.random.default_rng(seed)
        a = turns * 2 * np.pi * s + rg.uniform(0, 6)
        b = turns * 1.37 * 2 * np.pi * s + rg.uniform(0, 6)
        f = (np.clip(s / fade, 0, 1) * np.clip((1 - s) / fade, 0, 1))[:, None]
        c = c + f * wind * (np.sin(a)[:, None] * W_ + np.cos(b)[:, None] * N_)
    r = np.atleast_1d(r).astype(float)
    rr = np.interp(s, np.linspace(0, 1, len(r)), r)
    return np.c_[c, rr]


def course(name, side=None):
    p = [q for q in m.find(name) if side is None or q["d"] == side][0]
    return [np.c_[IN(l[:, :3]), l[:, 3]] for l in runs(p)]


def onto(name, q, side=None, mirror=False):
    "the place on a named vessel nearest to q"
    c = np.concatenate(course(name, side))
    c = c * A(-1, 1, 1, 1) if mirror else c
    i = np.argmin(np.linalg.norm(c[:, :3] - A(*q), axis=1))
    return c[i, :3]


side_ = lambda s, x=1.0, a=0.0: on_uterus(A(s), A(x), A(a))[0]
RING = A(0.0635, 0.8250, 0.0225)  # deep ring of the groin canal


def ligaments():
    # to the ovary
    c = curve([OV_LOW + OVA * 0.0012, (OV_LOW + HORN) / 2 + A(0, -0.0030, -0.0012), HORN + A(-0.0015, -0.0030, -0.0022)], 24)
    tube("Ovarian ligament", c, 0.0019, 0.0016, k=14, side="l", mirror=True, mat=LIG, path=LIGP)
    c = curve(
        [OV_TOP - OVA * 0.0015, A(0.0430, 0.8520, -0.0030), A(0.0505, 0.8650, -0.0045), A(0.0560, 0.8800, -0.0050), A(0.0565, 0.8930, -0.0050)], 40
    )
    w = np.linspace(0, 1, 40)
    tube("Suspensory ligament of ovary", c, 0.0034 + 0.0018 * w, 0.0011 - 0.0004 * w, w0=(0, 0.2, 1), k=18, side="l", mirror=True, mat=LIG, path=LIGP)
    # round ligament: over the outer iliac vessels, through the groin canal, into the fat of the mons
    c = curve(
        [
            HORN + A(-0.0012, -0.0042, 0.0030),
            A(0.0360, 0.8425, 0.0320),
            A(0.0480, 0.8365, 0.0345),
            A(0.0580, 0.8300, 0.0300),
            RING,
            A(0.0600, 0.8155, 0.0335),
            A(0.0480, 0.8050, 0.0385),
            A(0.0350, 0.7945, 0.0415),
            A(0.0270, 0.7835, 0.0430),
            A(0.0215, 0.7690, 0.0440),
            A(0.0185, 0.7560, 0.0420),
        ],
        110,
    )
    w = np.linspace(0, 1, 110)
    tube(
        "Round ligament of uterus",
        c,
        PchipInterpolator([0, 0.1, 0.45, 0.75, 1], [0.0028, 0.0021, 0.0018, 0.0015, 0.0008])(w),
        k=14,
        side="l",
        mirror=True,
        mat=LIG,
        path=LIGP,
    )
    # behind: past the rectum to the sacrum. Beside: to the wall of the pelvis
    c = curve(
        [side_(0.0165, 0.55, -0.86), A(0.0170, 0.8130, -0.0330), A(0.0290, 0.8230, -0.0480), A(0.0360, 0.8390, -0.0640), A(0.0330, 0.8560, -0.0800)],
        40,
    )
    w = np.linspace(0, 1, 40)
    tube("Uterosacral ligament", c, 0.0042 + 0.0030 * w, 0.0014 - 0.0003 * w, w0=(0, 1, 0.3), k=18, side="l", mirror=True, mat=LIG, path=LIGP)
    c = curve([side_(0.0130, 0.86), A(0.0220, 0.8070, -0.0150), A(0.0350, 0.8110, -0.0160), A(0.0480, 0.8150, -0.0170)], 30)
    w = np.linspace(0, 1, 30)
    tube("Cardinal ligament", c, 0.0060 + 0.0065 * w**1.3, 0.0021 - 0.0008 * w, w0=(0, 0.75, -0.66), k=20, side="l", mirror=True, mat=LIG, path=LIGP)


def broad(tubeline):
    "a fold of peritoneum from the side of the uterus to the wall of the pelvis; the tube runs in its upper edge"
    nu, nv = 46, 26
    u = np.linspace(0, 1, nu)
    up = curve(
        np.concatenate([tubeline[3:88:6] - A(0, 0.0016, 0), [A(0.0510, 0.8530, 0.0080), A(0.0555, 0.8580, 0.0040), A(0.0590, 0.8640, 0.0000)]]), nu
    )
    lo = curve([side_(0.0255, 1.02), A(0.0230, 0.8195, -0.0030), A(0.0380, 0.8180, 0.0015), A(0.0520, 0.8205, 0.0045), A(0.0595, 0.8240, 0.0065)], nu)
    v = np.linspace(0, 1, nv)
    inner = np.stack([side_(s, 1.02) for s in np.linspace(0.0255, 0.0575, nv)])
    inner[-1] = up[0]
    outer = curve([lo[-1], A(0.0612, 0.8420, 0.0060), up[-1]], nv)
    S = (
        (1 - v)[None, :, None] * lo[:, None]
        + v[None, :, None] * up[:, None]
        + (1 - u)[:, None, None] * inner[None]
        + u[:, None, None] * outer[None]
        - (
            (1 - u)[:, None, None] * (1 - v)[None, :, None] * lo[0]
            + (1 - u)[:, None, None] * v[None, :, None] * up[0]
            + u[:, None, None] * (1 - v)[None, :, None] * lo[-1]
            + u[:, None, None] * v[None, :, None] * up[-1]
        )
    )
    # hangs a little and keeps in front of the ovary
    b = np.sin(np.pi * u)[:, None] * np.sin(np.pi * v)[None]
    S = S + b[..., None] * A(0, -0.0012, 0.0125)
    q = S.reshape(-1, 3)
    t = []
    for i in range(nu - 1):
        for j in range(nv - 1):
            p = i * nv + j
            t += [[p, p + 1, p + nv], [p + 1, p + nv + 1, p + nv]]
    t = np.array(t)
    n = vnormals(q, t)
    h = 0.00055
    V2 = np.concatenate([q + n * h, q - n * h])
    T2 = [t, t[:, ::-1] + len(q)]
    e = np.concatenate(
        [np.arange(nv - 1), (np.arange(nu - 1) * nv + nv - 1), ((nu - 1) * nv + np.arange(nv - 1, 0, -1)), np.arange(nu - 1, 0, -1) * nv]
    )
    e2 = np.roll(e, -1)
    r = np.stack([np.c_[e, e2, e2 + len(q)], np.c_[e, e2 + len(q), e + len(q)]], 1).reshape(-1, 3)
    T2.append(r)
    T2 = np.concatenate(T2)
    uv = np.stack(np.meshgrid(u * 4, v * 3, indexing="ij"), -1).reshape(-1, 2)
    tm = trimesh.Trimesh(V2, T2, process=False)
    T2 = T2 if tm.volume > 0 else T2[:, ::-1]
    add("Broad ligament of uterus", V2, T2, side="l", mirror=True, mat=FASCIA, path=LIGP, uv=np.r_[uv, uv], nrm=welded(V2, T2))
    return S


def outer():
    "erectile tissue and glands beside the opening: under the skin"
    b = curve([A(0, 0.7655, 0.0290), A(0, 0.7640, 0.0345), A(0, 0.7575, 0.0375), A(0, 0.7515, 0.0365)], 26)
    w = np.linspace(0, 1, 26)
    v1, t1, u1 = sweep(b, 0.0036 - 0.0006 * w, 0.0034 - 0.0005 * w, k=18)
    V_, T_, U_ = [v1], [t1], [u1]
    o = len(v1)
    cr = curve([A(0.0008, 0.7660, 0.0290), A(0.0080, 0.7655, 0.0235), A(0.0170, 0.7625, 0.0130), A(0.0265, 0.7585, 0.0010)], 34)
    w = np.linspace(0, 1, 34)
    v2, t2, u2 = sweep(cr, 0.0034 - 0.0016 * w, 0.0031 - 0.0016 * w, k=16)
    V_ += [v2, v2 * mx]
    T_ += [t2 + o, t2[:, ::-1] + o + len(v2)]
    U_ += [u2, u2]
    v = np.concatenate(V_)
    t = np.concatenate(T_)
    add(
        "Clitoris",
        v,
        t,
        uv=np.concatenate(U_),
        nrm=np.concatenate([welded(a, b_) for a, b_ in ((v1, t1), (v2, t2), (v2 * mx, t2[:, ::-1]))]),
        path=VULVA,
    )
    c = curve([A(0.0060, 0.7520, 0.0235), A(0.0098, 0.7480, 0.0150), A(0.0128, 0.7440, 0.0050), A(0.0135, 0.7425, -0.0025)], 34)
    w = np.linspace(0, 1, 34)
    tube(
        "Bulb of vestibule",
        c,
        0.0050 * np.sin(np.clip(0.22 + w * 0.75, 0, 1) * np.pi) ** 0.6 + 0.0004,
        0.0030 * np.sin(np.clip(0.22 + w * 0.75, 0, 1) * np.pi) ** 0.6 + 0.0003,
        w0=(0, 1, 0.2),
        k=18,
        side="l",
        mirror=True,
        path=VULVA,
    )
    g = curve([A(0.0135, 0.7435, -0.0045), A(0.0138, 0.7425, -0.0085), A(0.0130, 0.7415, -0.0120)], 16)
    w = np.linspace(0, 1, 16)
    tube("Greater vestibular gland", g, 0.0030 * np.sin(np.pi * (0.18 + 0.66 * w)), k=14, side="l", mirror=True, mat=GLAND, path=VULVA)


def arteries():
    AR = dict(sys_="artery", mat=ARTERY) if False else {}
    s0 = onto("Anterior division of internal iliac artery", (0.0300, 0.8810, -0.0185))
    ut = []
    main = way(
        [
            s0,
            A(0.0385, 0.8660, -0.0245),
            A(0.0455, 0.8470, -0.0245),
            A(0.0450, 0.8290, -0.0215),
            A(0.0345, 0.8185, -0.0165),
            A(0.0235, 0.8160, -0.0100),
            side_(0.0230, 1.22),
        ],
        [0.00175, 0.0016, 0.0015],
        46,
        0.0008,
        4,
        3,
    )
    ut.append(main)
    up = [side_(s, 1.13 + 0.07 * np.sin(i * 1.9), 0.16 * np.cos(i * 2.3)) for i, s in enumerate(np.linspace(0.0230, 0.0570, 9))]
    asc = way([main[-1, :3]] + up[1:], [0.0015, 0.0012, 0.0010], 80, 0.0013, 8, 5, 0.05)
    ut.append(asc)
    # to the tube and the ovary, where it meets the ovarian artery
    e = asc[-1, :3]
    ut.append(
        way(
            [e, HORN + A(0.0050, -0.0035, -0.0040), A(0.0335, 0.8390, 0.0030), OV_LOW + A(-0.0040, 0.0040, -0.0005)],
            [0.0009, 0.0006],
            26,
            0.0006,
            3,
            8,
        )
    )
    ut.append(way([e, HORN + A(0.0060, -0.0028, 0.0000), A(0.0360, 0.8405, 0.0160), A(0.0430, 0.8445, 0.0145)], [0.0007, 0.0004], 26, 0.0005, 3, 9))
    ut.append(
        way(
            [main[-1, :3], side_(0.0165, 1.18), side_(0.0100, 1.25, -0.1), A(0.0172, 0.7960, -0.0205), A(0.0165, 0.7850, -0.0185)],
            [0.0010, 0.0006],
            26,
            0.0005,
            3,
            10,
        )
    )
    # arching branches over the front and the back of the uterus
    for i, s in enumerate((0.0180, 0.0265, 0.0330, 0.0395, 0.0455, 0.0515, 0.0565)):
        k = np.argmin(np.linalg.norm(asc[:, :3] - side_(s, 1.13), axis=1))
        q = asc[k, :3] if s > 0.0235 else side_(s, 1.16)
        for f in (1, -1):
            h = [
                on_uterus(A(s + 0.0010 * np.sin(j * 1.7 + i)), A(np.cos(t_)), A(f * np.sin(t_) * 1.06))[0] + UN[60] * f * 0.0004
                for j, t_ in enumerate(np.linspace(0.18, 1.42, 6))
            ]
            ut.append(way([q] + h, [0.0007, 0.00028], 26, 0.0004, 3, 20 + i * 2 + (f > 0), 0.2))
    line("Uterine artery", ut, "artery", ARTERY, "l", True, ILIAC)
    a0 = onto("Anterior division of internal iliac artery", (0.0300, 0.8800, -0.0190))
    vg = [
        way(
            [
                a0,
                A(0.0405, 0.8560, -0.0310),
                A(0.0445, 0.8330, -0.0330),
                A(0.0360, 0.8140, -0.0300),
                A(0.0235, 0.8000, -0.0245),
                A(0.0172, 0.7880, -0.0190),
            ],
            [0.0012, 0.0008],
            46,
            0.0007,
            4,
            41,
        )
    ]
    w = lambda s, x, a: (
        lambda i: VC[i]
        + A(1, 0, 0) * np.interp(s, np.linspace(0, 1, 110), np.linspace(0.0170, 0.0090, 110)) * x
        + unit(np.cross(unit(VC[min(i + 1, 109)] - VC[max(i - 1, 0)]), A(1, 0, 0)))
        * a
        * np.interp(s, np.linspace(0, 1, 110), np.linspace(0.0095, 0.0056, 110))
    )(int(np.clip(s, 0, 1) * 109))
    vg.append(way([vg[0][-1, :3], w(0.40, 1.06, 0), w(0.60, 1.06, 0.1), w(0.80, 1.08, 0), w(0.93, 1.10, 0)], [0.0008, 0.0004], 30, 0.0006, 4, 42))
    for i, s in enumerate((0.32, 0.45, 0.58, 0.71)):
        for f in (1, -1):
            vg.append(
                way(
                    [w(s, 1.07, 0), w(s + 0.02, 0.86, f * 0.98), w(s + 0.03, 0.50, f * 1.16), w(s + 0.03, 0.12, f * 1.14)],
                    [0.0005, 0.00022],
                    14,
                    0.0002,
                    2,
                    50 + i * 2 + (f > 0),
                    0.2,
                )
            )
    line("Vaginal artery", vg, "artery", ARTERY, "l", True, ILIAC)
    # ovarian arteries: from the aorta down the back wall, over the brim, in the suspensory ligament
    last = [
        A(0.0560, 0.8860, -0.0050),
        A(0.0535, 0.8720, -0.0052),
        A(0.0470, 0.8580, -0.0040),
        OV_TOP + A(-0.0030, -0.0010, -0.0052),
        OV + A(-0.0045, 0.0040, -0.0060),
        OV + A(-0.0040, -0.0060, -0.0045),
        OV_LOW + A(-0.0040, 0.0040, -0.0005),
    ]
    for side, nm, name in ((1, "Left testicular artery", "Left ovarian artery"), (-1, "Right testicular artery", "Right ovarian artery")):
        c = course(nm)[0]
        k = np.argmax(c[:, 1] < 0.905)
        top = c[:k:4]
        ls = [way(list(top[:, :3]) + [q * A(side, 1, 1) for q in last], [0.00095, 0.0009, 0.0007], 110, 0.0009, 14, 60 + side, 0.04)]
        ls.append(
            way(
                [OV_TOP + A(-0.0030, -0.0010, -0.0052), A(0.0420, 0.8530, 0.0000), A(0.0455, 0.8515, 0.0080), A(0.0440, 0.8460, 0.0150)],
                [0.0006, 0.00035],
                24,
                0.0004,
                3,
                63,
            )
            * A(side, 1, 1, 1)
        )
        for j, (x, y) in enumerate(((0.0020, 0.0045), (0.0010, -0.0005), (0.0, -0.0055))):
            q = OV + A(-0.0045, y, -0.0058)
            ls.append(way([q, OV + A(-0.0015, y * 1.1, -0.0062), OV + A(0.0030, y * 1.2 + 0.001, -0.0052)], [0.0004, 0.0002], 10) * A(side, 1, 1, 1))
        line(name, ls, "artery", ARTERY, "" if side > 0 else "r", False, AORTA)


def veins():
    e = onto("Internal iliac vein", (0.0240, 0.8950, -0.0140))
    ls = []
    a = way(
        [side_(0.0560, 1.20, -0.25)]
        + [side_(s, 1.24 + 0.08 * np.sin(i * 2.1), -0.30 - 0.12 * np.cos(i * 1.7)) for i, s in enumerate(np.linspace(0.050, 0.0230, 7))]
        + [
            A(0.0225, 0.8135, -0.0135),
            A(0.0350, 0.8160, -0.0205),
            A(0.0465, 0.8270, -0.0265),
            A(0.0480, 0.8460, -0.0290),
            A(0.0400, 0.8680, -0.0285),
            A(0.0300, 0.8850, -0.0205),
            e,
        ],
        [0.0011, 0.0017, 0.0021],
        100,
        0.0011,
        9,
        71,
        0.04,
    )
    b = way(
        [side_(0.0550, 1.16, 0.30)]
        + [side_(s, 1.18 + 0.07 * np.cos(i * 1.8), 0.32 + 0.10 * np.sin(i * 2.2)) for i, s in enumerate(np.linspace(0.0490, 0.0260, 6))]
        + [A(0.0205, 0.8170, -0.0055), A(0.0300, 0.8195, -0.0125), A(0.0410, 0.8250, -0.0200), A(0.0468, 0.8340, -0.0268)],
        [0.0009, 0.0013, 0.0015],
        70,
        0.0011,
        7,
        72,
        0.04,
    )
    ls = [a[::-1][::-1], b]
    for s in (0.0275, 0.0370, 0.0465):
        i = np.argmin(np.linalg.norm(a[:, :3] - side_(s, 1.24, -0.35), axis=1))
        j = np.argmin(np.linalg.norm(b[:, :3] - side_(s + 0.002, 1.18, 0.35), axis=1))
        ls.append(way([b[j, :3], (a[i, :3] + b[j, :3]) / 2 + A(0.0016, 0, 0), a[i, :3]], [0.0008, 0.0010], 10))
    line("Uterine veins", ls, "vein", VEIN, "l", True, VILIAC)
    w = lambda s, x, a: VC[int(np.clip(s, 0, 1) * 109)] + A(np.interp(s, [0, 1], [0.0170, 0.0090]) * x, 0, 0) + A(0, 0, 1) * a * 0.0062
    v = [
        way(
            [
                w(0.92, 1.18, -0.55),
                w(0.75, 1.17, -0.75),
                w(0.55, 1.16, -0.65),
                w(0.35, 1.15, -0.8),
                A(0.0205, 0.7990, -0.0290),
                A(0.0330, 0.8100, -0.0340),
                A(0.0440, 0.8280, -0.0365),
                A(0.0450, 0.8480, -0.0350),
                A(0.0385, 0.8690, -0.0310),
                A(0.0300, 0.8850, -0.0205),
            ],
            [0.0009, 0.0013, 0.0016],
            70,
            0.0010,
            7,
            81,
            0.05,
        )
    ]
    v.append(
        way(
            [w(0.88, 1.20, 0.50), w(0.66, 1.20, 0.6), w(0.46, 1.20, 0.5), w(0.30, 1.2, -0.2), A(0.0215, 0.7985, -0.0280)],
            [0.0007, 0.0010],
            40,
            0.0009,
            5,
            82,
            0.06,
        )
    )
    line("Vaginal veins", v, "vein", VEIN, "l", True, VILIAC)
    last = [
        A(0.0580, 0.8870, -0.0070),
        A(0.0555, 0.8720, -0.0072),
        A(0.0490, 0.8585, -0.0062),
        OV_TOP + A(-0.0040, -0.0010, -0.0072),
        OV + A(-0.0056, 0.0030, -0.0075),
        OV + A(-0.0052, -0.0070, -0.0056),
    ]
    for side, nm, name, path in (
        (1, "Left testicular vein", "Left ovarian vein", ["Left renal vein"]),
        (-1, "Right testicular vein", "Right ovarian vein", []),
    ):
        c = course(nm)[0]
        c = c if c[0, 1] > c[-1, 1] else c[::-1]
        k = np.argmax(c[:, 1] < 0.905)
        top = c[:k:4, :3]
        full = way(list(top) + [q * A(side, 1, 1) for q in last], [0.0019, 0.0017, 0.0011], 110, 0.0010, 12, 90 + side, 0.04)[::-1]
        side2 = way(
            [
                OV + A(-0.0035, -0.0040, -0.0062),
                OV + A(-0.0050, 0.0060, -0.0088),
                A(0.0420, 0.8570, -0.0085),
                A(0.0520, 0.8690, -0.0092),
                A(0.0580, 0.8850, -0.0085),
            ],
            [0.0008, 0.0012],
            36,
            0.0011,
            6,
            95,
            0.06,
        ) * A(side, 1, 1, 1)
        line(
            name,
            [full, side2],
            "vein",
            VEIN,
            "",
            False,
            path + ["Inferior vena cava (abdominal part)", "Inferior vena cava (thoracic part)", "Systemic veins", "Venous system"],
        )


def nerves():
    o = course("Cavernous nerves of penis")[0][0, :3]
    g = A(0.0305, 0.8175, -0.0380)
    ls = [way([o, A(0.0370, 0.8215, -0.0480), g], [0.0006, 0.0005], 14)]
    ends = [
        (side_(0.0210, 1.15, -0.55), side_(0.0420, 1.16, -0.35)),
        (side_(0.0150, 1.10, -0.8), side_(0.0300, 0.70, -1.05)),
        (side_(0.0080, 1.15, -0.6), A(0.0168, 0.7930, -0.0245)),
        (A(0.0195, 0.7950, -0.0270), A(0.0150, 0.7680, -0.0120)),
        (A(0.0190, 0.7930, -0.0220), A(0.0120, 0.7580, 0.0180)),
    ]
    for i, (a, b) in enumerate(ends):
        ls.append(
            way(
                [g, g * 0.55 + a * 0.45 + A(0, -0.0008 * i, 0), a, (a + b) / 2 + (a - b)[[1, 0, 2]] * 0 + A(0.0008, 0, -0.0008), b],
                [0.0004, 0.00025],
                26,
                0.0006,
                2.5,
                100 + i,
                0.15,
            )
        )
    line("Uterovaginal plexus", ls, "nerve", NERVE, "l", True, ["Peripheral nervous system"])


def nodes(name, side="l"):
    r = []
    for p in m.find(name):
        if p["d"] not in ("", side):
            continue
        v = IN(m.v(p))
        k = len(v) // 86
        r += [v[i * 86 : (i + 1) * 86].mean(0) for i in range(k)]
    return np.array(r)


def lymph():
    pick = lambda name, q, mir=1: (lambda n: n[np.argmin(np.linalg.norm(n - A(*q), axis=1))])(nodes(name) * A(mir, 1, 1))
    for side, nm in ((1, "l"), (-1, "r")):
        c = course("Lymphatic vessels of testis", nm)
        a = c[0]
        a = a if a[0, 1] < a[-1, 1] else a[::-1]
        k = np.argmax(a[:, 1] > 0.900)
        up = a[k::3]
        low = [
            OV + A(-0.0040, -0.0050, -0.0062),
            OV + A(-0.0062, 0.0040, -0.0082),
            A(0.0400, 0.8535, -0.0072),
            A(0.0500, 0.8640, -0.0085),
            A(0.0565, 0.8800, -0.0085),
        ]
        ls = [way([q * A(side, 1, 1) for q in low] + list(up[:, :3]), [0.00026, 0.0004, 0.0005], 90, 0.0008, 12, 110 + side, 0.04)] + [
            np.array(x) for x in c[1:]
        ]
        ls.append(
            way(
                [A(0.0445, 0.8470, 0.0140), A(0.0470, 0.8540, 0.0060), A(0.0455, 0.8590, -0.0020), A(0.0500, 0.8640, -0.0080)],
                [0.00026, 0.0004],
                24,
                0.0005,
                3,
                113,
            )
            * A(side, 1, 1, 1)
        )
        line("Lymphatic vessels of ovary", ls, "lymph", 22, nm, False, LP)
    ex = pick("Medial external iliac nodes", (0.0500, 0.8550, 0.0050))
    ob = pick("Obturator nodes", (0.0550, 0.8350, 0.0000))
    ii = nodes("Lateral sacral nodes")
    sa = ii[np.argmin(np.linalg.norm(ii - A(0.030, 0.860, -0.060), axis=1))]
    ing = pick("Superomedial superficial inguinal nodes", (0.0350, 0.7800, 0.0450))
    print("nodes: outer iliac", ex.round(3), "obturator", ob.round(3), "sacral", sa.round(3), "groin", ing.round(3))
    L = [
        way(
            [side_(0.0100, 1.02, 0.2), side_(0.0150, 1.22, 0.1), A(0.0260, 0.8165, -0.0060), A(0.0400, 0.8240, -0.0040), ob],
            [0.00026, 0.0005],
            40,
            0.0008,
            5,
            120,
        ),
        way(
            [side_(0.0130, 1.0, -0.4), A(0.0230, 0.8130, -0.0130), A(0.0380, 0.8230, -0.0120), A(0.0460, 0.8400, -0.0060), ex],
            [0.00026, 0.0005],
            44,
            0.0008,
            5,
            121,
        ),
        way([side_(0.0120, 0.7, -0.9), A(0.0180, 0.8150, -0.0350), A(0.0290, 0.8270, -0.0510), sa], [0.00026, 0.0005], 34, 0.0008, 4, 122),
        way(
            [side_(0.0400, 1.0, 0.5), side_(0.0340, 1.24, 0.45), side_(0.0260, 1.32, 0.3), A(0.0255, 0.8180, -0.0050), A(0.0400, 0.8240, -0.0040)],
            [0.00026, 0.0004],
            40,
            0.0007,
            5,
            123,
        ),
        way(
            [side_(0.0470, 1.0, -0.4), side_(0.0400, 1.24, -0.4), side_(0.0300, 1.30, -0.3), A(0.0240, 0.8180, -0.0100), A(0.0380, 0.8230, -0.0120)],
            [0.00026, 0.0004],
            44,
            0.0007,
            5,
            124,
        ),
        way(
            [
                side_(0.0660, 0.7, 0.3),
                HORN + A(-0.0010, -0.0055, 0.0040),
                A(0.0370, 0.8400, 0.0325),
                A(0.0485, 0.8345, 0.0350),
                A(0.0590, 0.8280, 0.0300),
                RING + A(0, 0.001, 0.001),
                A(0.0600, 0.8140, 0.0340),
                A(0.0480, 0.8035, 0.0395),
                A(0.0400, 0.7940, 0.0430),
                ing,
            ],
            [0.00026, 0.0005],
            70,
            0.0006,
            7,
            125,
            0.05,
        ),
    ]
    line("Lymphatic vessels of uterus", L, "lymph", 22, "l", True, LP)
    L = [
        way(
            [A(0.0140, 0.7900, -0.0200), A(0.0200, 0.8000, -0.0260), A(0.0330, 0.8130, -0.0300), A(0.0440, 0.8280, -0.0260), ob],
            [0.00026, 0.0005],
            40,
            0.0008,
            5,
            130,
        ),
        way(
            [A(0.0125, 0.7520, 0.0000), A(0.0160, 0.7510, 0.0140), A(0.0205, 0.7560, 0.0290), A(0.0260, 0.7670, 0.0400), ing],
            [0.00026, 0.0005],
            36,
            0.0006,
            4,
            131,
        ),
    ]
    line("Lymphatic vessels of vagina", L, "lymph", 22, "l", True, LP)


def everything():
    c = build()
    ligaments()
    broad(c)
    outer()
    arteries()
    veins()
    nerves()
    lymph()
    src = bowel()
    carry(("Free taenia", "Mesocolic taenia", "Omental taenia", "Sigmoid arteries", "Sigmoid veins"), lambda q: follow(q, src))
    ureters()
    carry(("Prevesical nodes", "Postvesical nodes", "Lateral vesical nodes"), BW)
    return c
