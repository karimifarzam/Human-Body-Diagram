# The finished male model, as written by `bake … --shape`
from paths import HIS
import json, numpy as np

D = f"{HIS}/"


class Male:
    def __init__(s, d=D):
        j = json.load(open(d + "shape.json"))
        s.parts = j["parts"]
        s.joints = {x["n"]: np.array(x["p"]) for x in j["joints"]}
        s.V = np.fromfile(d + "shape_v.f32", "<f4").reshape(-1, 3).astype(float)
        s.normals = np.fromfile(d + "shape_n.f32", "<f4").reshape(-1, 3).astype(float)
        s.T = np.fromfile(d + "shape_t.u32", "<u4").reshape(-1, 3).astype(int)
        s.L = np.fromfile(d + "shape_l.f32", "<f4").reshape(-1, 4).astype(float)
        for i, p in enumerate(s.parts):
            p["i"] = i

    def v(s, p):
        a, n = p["v"]
        return s.V[a : a + n]

    def n(s, p):
        a, n = p["v"]
        return s.normals[a : a + n]

    def t(s, p):
        a, n = p["t"]
        return s.T[a : a + n]

    def l(s, p):
        a, n = p["l"]
        return s.L[a : a + n]

    def find(s, name, sys=None, side=None):
        return [p for p in s.parts if p["n"] == name and (sys is None or p["s"] == sys) and (side is None or p["d"] == side)]

    def one(s, name, sys=None):
        r = s.find(name, sys)
        r = [p for p in r if p["d"] != "r"] or r
        assert r, (name, sys)
        return r[0]

    def of(s, sys):
        return [p for p in s.parts if p["s"] == sys]
