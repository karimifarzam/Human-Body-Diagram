# Step 9. Everything she has of her own, in one list.
from paths import HIS
from ends import *
import breast as BR, pickle

MALE = {
    "Testis",
    "Epididymis",
    "Ductus deferens",
    "Seminal gland",
    "Prostate",
    "Ejaculatory duct",
    "Glans penis",
    "Corpus cavernosum of penis",
    "Corpus spongiosum of penis",
    "Urethra",
    "Right testicular artery",
    "Left testicular artery",
    "Right testicular vein",
    "Left testicular vein",
    "Deep artery of penis",
    "Dorsal artery of penis",
    "Deep dorsal vein of penis",
    "Superficial dorsal veins of penis",
    "Lymphatic vessels of testis",
    "Cavernous nerves of penis",
    "Urogenital region",
}


def collect():
    everything()
    ends()
    BR.breast()
    return PARTS


if __name__ == "__main__":
    P = collect()
    have = {p["n"] for p in m.parts}
    print("male only, not found:", MALE - have, "| own versions, not found:", OWN - have)
    bad = []
    for p in P:
        q = p["v"] if len(p["v"]) else np.concatenate(p["l"])[:, :3]
        d = depth(q)
        if d.min() < 0.0008:
            bad.append((round(float(d.min() * 1000), 1), round(float((d < 0).mean() * 100), 2), p["n"], p["z"], q[d.argmin()].round(3).tolist()))
    print("least depth under .8 mm:", *sorted(bad), sep="\n  ")
    pickle.dump(dict(parts=P, own=sorted(OWN), male=sorted(MALE)), open(f"{HIS}/woman.pkl", "wb"))
    print(len(P), "parts", sum(len(p["t"]) for p in P), "triangles", sum(len(l) for p in P for l in p["l"]), "points in lines")
