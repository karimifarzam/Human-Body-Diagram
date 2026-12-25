# MakeHuman's body (CC0): the same mesh as a man and as a woman. Units: metres, x>0 left, y up, z front.
from paths import MPFB
import gzip, json, os, numpy as np

R = f"{MPFB}/"
T = R + "targets/"


def obj():
    V = []
    F = []
    G = []
    g = None
    for l in open(R + "3dobjs/base.obj"):
        if l.startswith("v "):
            V.append([float(x) for x in l.split()[1:4]])
        elif l.startswith("g "):
            g = l.split()[1]
        elif l.startswith("f "):
            F.append([int(x.split("/")[0]) - 1 for x in l.split()[1:]])
            G.append(g)
    return np.array(V), F, G


V0, FACES, GROUP = obj()


def target(name):
    p = T + name
    p = p if os.path.exists(p) else p + ".target.gz"
    d = np.zeros_like(V0)
    for l in gzip.open(p, "rt"):
        s = l.split()
        if len(s) == 4 and s[0].isdigit():
            d[int(s[0])] = [float(x) for x in s[1:]]
    return d


def two(x, lo, mid, hi):  # weights of a 0..1 slider with three stops
    return {lo: max(0, 1 - 2 * x), mid: 1 - abs(2 * x - 1), hi: max(0, 2 * x - 1)}


def body(sex, muscle=0.5, weight=0.5, height=0.5, prop=0.5, cup=0.5, firm=0.5, race=dict(african=1 / 3, asian=1 / 3, caucasian=1 / 3), extra={}):
    v = V0.copy()
    m = two(muscle, "minmuscle", "averagemuscle", "maxmuscle")
    w = two(weight, "minweight", "averageweight", "maxweight")
    for r, k in race.items():
        v += k * target(f"macrodetails/{r}-{sex}-young")
    h = {"minheight": max(0, 1 - 2 * height), "maxheight": max(0, 2 * height - 1)}
    p = {"uncommonproportions": max(0, 1 - 2 * prop), "idealproportions": max(0, 2 * prop - 1)}
    for a, x in m.items():
        for b, y in w.items():
            k = x * y
            if k == 0:
                continue
            v += k * target(f"macrodetails/universal-{sex}-young-{a}-{b}")
            for c, z in h.items():
                if z:
                    v += k * z * target(f"macrodetails/height/{sex}-young-{a}-{b}-{c}")
            for c, z in p.items():
                if z:
                    v += k * z * target(f"macrodetails/proportions/{sex}-young-{a}-{b}-{c}")
            if sex == "female":
                for c, z in two(cup, "mincup", "averagecup", "maxcup").items():
                    for d, q in two(firm, "minfirmness", "averagefirmness", "maxfirmness").items():
                        if z * q:
                            n = f"breast/female-young-{a}-{b}-{c}-{d}"
                            if os.path.exists(T + n + ".target.gz"):
                                v += k * z * q * target(n)
    for n, k in extra.items():
        v += k * target(n)
    return v * 0.1


def tris(groups=("body",)):
    t = []
    for f, g in zip(FACES, GROUP):
        if g in groups:
            t.append(f[:3])
            if len(f) == 4:
                t.append([f[0], f[2], f[3]])
    return np.array(t)


RIG = json.load(open(R + "rigs/standard/rig.default.json"))
WT = json.load(open(R + "rigs/standard/weights.default.json"))["weights"]
_cube = {}
for f, g in zip(FACES, GROUP):
    _cube.setdefault(g, set()).update(f)


def end(v, e):
    s = e["strategy"]
    if s == "CUBE":
        return v[sorted(_cube[e["cube_name"]])].mean(0)
    if s == "VERTEX":
        return v[e["vertex_index"]]
    if s == "MEAN":
        return v[e["vertex_indices"]].mean(0)
    raise ValueError(s)


def joints(v):
    return {n: (end(v, b["head"]), end(v, b["tail"])) for n, b in RIG.items()}
