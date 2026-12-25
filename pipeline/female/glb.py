# Reads the parts of a GLB file: name, the nodes above it, vertices, triangles.
import json, struct, numpy as np


def load(path):
    b = open(path, "rb").read()
    assert b[:4] == b"glTF"
    n = struct.unpack_from("<I", b, 12)[0]
    js = json.loads(b[20 : 20 + n])
    off = 20 + n
    blen = struct.unpack_from("<I", b, off)[0]
    bin_ = b[off + 8 : off + 8 + blen]
    return js, bin_


def acc(js, bin_, i):
    a = js["accessors"][i]
    v = js["bufferViews"][a["bufferView"]]
    ty = {5120: "i1", 5121: "u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[a["componentType"]]
    k = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[a["type"]]
    st = v.get("byteStride") or 0
    o = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    size = np.dtype(ty).itemsize * k
    if st and st != size:
        raw = np.frombuffer(bin_, "u1", count=st * (a["count"] - 1) + size, offset=o)
        idx = np.arange(a["count"])[:, None] * st + np.arange(size)
        return raw[idx].copy().view(ty).reshape(-1, k)
    return np.frombuffer(bin_, ty, count=a["count"] * k, offset=o).reshape(-1, k)


def mat(n):
    if "matrix" in n:
        return np.array(n["matrix"], float).reshape(4, 4).T
    t = np.eye(4)
    if "scale" in n:
        t = np.diag([*n["scale"], 1.0])
    if "rotation" in n:
        x, y, z, w = n["rotation"]
        r = np.array(
            [
                [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
            ]
        )
        m = np.eye(4)
        m[:3, :3] = r
        t = m @ t
    if "translation" in n:
        m = np.eye(4)
        m[:3, 3] = n["translation"]
        t = m @ t
    return t


def parts(path):
    js, bin_ = load(path)
    out = []

    def walk(i, m, up):
        n = js["nodes"][i]
        m = m @ mat(n)
        name = n.get("name", str(i))
        if "mesh" in n:
            V, T, k = [], [], 0
            for p in js["meshes"][n["mesh"]]["primitives"]:
                if "KHR_draco_mesh_compression" in p.get("extensions", {}):
                    raise SystemExit("draco " + path)
                v = acc(js, bin_, p["attributes"]["POSITION"]).astype(float)
                v = v @ m[:3, :3].T + m[:3, 3]
                t = acc(js, bin_, p["indices"]).reshape(-1, 3).astype(int) if "indices" in p else np.arange(len(v)).reshape(-1, 3)
                V.append(v)
                T.append(t + k)
                k += len(v)
            out.append((name, up, np.concatenate(V), np.concatenate(T)))
        for c in n.get("children", []):
            walk(c, m, up + [name])

    for r in js["scenes"][js.get("scene", 0)]["nodes"]:
        walk(r, np.eye(4), [])
    return out
