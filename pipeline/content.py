"""Compiles the reference text into two files for the app.

    python3 -I pipeline/content.py <repo> <raw dir> <packs dir> <TA2.csv> <output dir>

content.json  muscles, nerve routes, everyday names, and what surgeons name; loaded at start
about.json    Latin names and short descriptions; loaded when first needed

Descriptions come from data/descriptions.txt, then from the Wikipedia extracts that ship with
Z-Anatomy, which keep a link to their article.
"""
import csv
import unicodedata
import glob
import json
import re
import sys

repo, raw, packs, ta2, out = sys.argv[1:6]
atlas = json.load(open(f"{packs}/atlas.json"))
parts = [p for p in atlas["parts"] if p["s"] != "patch"]
ids = {}
for i, p in enumerate(atlas["parts"]):
    if p["s"] != "patch" and p.get("d") != "r":
        ids.setdefault(p["n"], []).append(i)
# What there is on the right side only
for i, p in enumerate(atlas["parts"]):
    if p["s"] != "patch" and p.get("d") == "r":
        ids.setdefault(p["n"], [i])
# Organs that were cut keep their name; each piece has its own besides
pieces = {p["z"] for p in parts if "z" in p}


def blocks(path):
    """`= Name` starts a block; `key: value` lines follow."""
    cur = None
    for line in open(path, encoding="utf-8"):
        line = line.rstrip("\n")
        if line.startswith("= "):
            if cur:
                yield cur
            cur = {"name": line[2:].strip()}
        elif cur is not None and re.match(r"[a-z]+: ", line):
            k, v = line.split(": ", 1)
            cur[k] = v.strip()
    if cur:
        yield cur


def split(v):
    return [x.strip() for x in v.split(";") if x.strip()]


# ---- Nerve routes ----
TRUNKS = ["Roots of brachial plexus", "Superior trunk of brachial plexus", "Middle trunk of brachial plexus", "Inferior trunk of brachial plexus"]
division = lambda w: [f"{w} division of {t} trunk of brachial plexus" for t in ("superior", "middle", "inferior")]
PLEXUS = {"none": [], "arm": TRUNKS, "arm-front": TRUNKS + division("Anterior"), "arm-back": TRUNKS + division("Posterior") + ["Posterior cord of brachial plexus"]}
SEG = {f"C{i}": i - 1 for i in range(1, 9)} | {f"T{i}": 7 + i for i in range(1, 13)} | {f"L{i}": 19 + i for i in range(1, 6)} | {f"S{i}": 24 + i for i in range(1, 5)}
routes = {}
for line in open(f"{repo}/data/nerves.txt", encoding="utf-8"):
    if line.startswith("#") or not line.strip():
        continue
    key, rest = line.split(":", 1)
    names, last, plexus, tract = [x.strip() for x in rest.split("|")]
    use = split(names) + PLEXUS[plexus]
    routes[key] = {"p": [ids[n][0] for n in use], "own": len(split(names)), "last": int(last), "tract": int(tract)}

# ---- Muscles ----
muscles = []
problems = []
for path in sorted(glob.glob(f"{repo}/data/muscles-*.txt")):
    for b in blocks(path):
        key, *segs = b.get("sig", "").split()
        if key and key not in routes:
            problems.append(f"{b['name']}: no route {key}")
        own = []
        for n in split(b["parts"]):
            if n not in ids:
                problems.append(f"{b['name']}: no part {n}")
            own += ids.get(n, [])
        art = []
        for n in split(b.get("a", "")):
            hit = ids.get(n) or ids.get("Left " + n[0].lower() + n[1:])
            art.append([n, hit[0] if hit else -1])
        muscles.append({k: v for k, v in {
            "n": b["name"], "p": own, "also": split(b.get("also", "")), "o": b.get("o"), "i": b.get("i"), "v": b.get("n"),
            "r": [key, *[SEG[s] for s in segs]] if key else None, "a": art, "d": b.get("d"),
        }.items() if v})

# ---- Everyday names ----
groups = {g for path in atlas["groups"] for g in path}
also = {}
for line in open(f"{repo}/data/common-names.txt", encoding="utf-8"):
    if line.startswith("#") or ":" not in line:
        continue
    n, v = line.split(":", 1)
    if n not in ids and n not in groups and n not in pieces:
        problems.append(f"everyday name for unknown structure: {n}")
        continue
    if n in also:
        problems.append(f"two lines of everyday names: {n}")
    also[n] = split(v)

# ---- Groups and places that surgeons name ----
sets, places, clinical = [], [], {}
known = {p["n"] for p in atlas["parts"]} | groups | pieces | {m["n"] for m in muscles}
for b in blocks(f"{repo}/data/clinical.txt"):
    more = ({"also": split(b["also"])} if "also" in b else {}) | ({"w": 1} if b.get("body") == "female" else {})
    if "d" in b:
        clinical[b["name"]] = b["d"]
    if at := re.match(r"(.+?) (-?[\d.]+) (-?[\d.]+) (-?[\d.]+) ([\d.]+)$", b.get("at", "")):
        if at[1] not in ids:
            problems.append(f"{b['name']}: no part {at[1]}")
        places.append({"n": b["name"], "on": at[1], "p": [round(float(x) / 100, 4) for x in at.groups()[1:4]], "r": float(at[5]) / 100, **more})
        continue
    own = split(b["parts"])
    problems += [f"{b['name']}: no part {n}" for n in own if n not in known]
    known.add(b["name"])
    sets.append({"n": b["name"], "p": own, **more})

json.dump({"muscles": muscles, "routes": routes, "also": also, "sets": sets, "places": places}, open(f"{out}/content.json", "w"), ensure_ascii=False, separators=(",", ":"))

# ---- Latin, from Terminologia Anatomica 2 ----
latin = {}
for row in csv.reader(open(ta2, encoding="utf-8-sig")):
    f = row[0].split(";") if row else []
    if len(f) < 3 or not f[2].strip():
        continue
    # Latin has no accents: a spelling checker put them there. A second name follows without a mark.
    la = "".join(c for c in unicodedata.normalize("NFD", f[2].strip()) if not unicodedata.combining(c))
    la = re.split(r" (?=nodi )", la)[0]
    for en in f[1].split("/"):
        latin.setdefault(re.sub(r"\s+", " ", en.strip().lower()), la)


def tries(n):
    n = n.lower().strip()
    bare = re.sub(r"\s*\([^)]*\)", "", n).strip()
    inner = re.sub(r"^\((.*)\)$", r"\1", n)
    for x in (n, bare, inner):
        if not x:
            continue
        yield x
        yield x + " muscle"
        yield re.sub(r" muscle$", "", x)
        yield re.sub(r" muscles (of (?:hand|foot))$", r" muscles of \1", x)
        yield re.sub(r"^(left|right) ", "", x)
        yield re.sub(r"s$", "", x)
        yield x + "s"
        yield x.replace("fifth finger of foot", "fifth toe").replace("finger of foot", "toe")
        yield re.sub(r"^vertebra ([ctls])\d+", lambda m: {"c": "cervical", "t": "thoracic", "l": "lumbar", "s": "sacral"}[m[1]] + " vertebra", x)


own = {}
for line in open(f"{repo}/data/latin.txt", encoding="utf-8"):
    if not line.startswith("#") and ": " in line:
        n, la = line.strip().split(": ", 1)
        own[n] = la


def first(n):
    return own.get(n) or next((latin[t] for t in tries(n) if t in latin), None)


# ---- Descriptions, from the Wikipedia extracts that come with Z-Anatomy ----
texts = json.load(open(f"{raw}/texts.json", encoding="utf-8"))
by = {re.sub(r"[()]", "", k).lower(): v for k, v in texts.items()}
END = re.compile(r"(?<=[a-z0-9)\]])\.(?=\s+[A-Z(])")


def about(n):
    t = texts.get(n) or by.get(re.sub(r"[()]", "", n).lower())
    if not t:
        return None
    url = re.findall(r"https?://\S*wikipedia\.org/\S+", t)
    body = re.split(r"\n=+ ", re.sub(r"https?://\S+", "", t))[0]
    paras = [re.sub(r"\s+", " ", x).strip() for x in body.split("\n\n")]
    paras = [x for x in paras if len(x) > 30 and x.upper() != x]
    if not paras:
        return None
    text = " ".join(paras[:2])
    if text.startswith("-") or text.count(" -") > 2:
        return None
    # Pronunciations, plurals and etymologies left over from the article's first line
    text = re.sub(r"\s*\((?:\s|,|;|[^)]*(?:pl\.|plural|singular|[əˈɪʊɛɔæ]))[^)]*\)", "", text)
    text = re.sub(r"\s*\((?:[Ll]atin|from|also spelled|pronounced|/)[^)]*\)", "", text)
    text = re.sub(r"\s+([.,;])", r"\1", text)
    cut = [m.end() for m in END.finditer(text)] + [len(text)]
    stop = max([c for c in cut if c <= 380] or [min(cut)])
    if stop > 620:
        return None
    text = text[:stop].strip()
    text = text.rstrip(":;, ")
    if text and text[-1] not in ".!?":
        text += "."
    return text[0].upper() + text[1:], url[-1] if url else None


written = {}
for line in open(f"{repo}/data/descriptions.txt", encoding="utf-8"):
    if line.startswith("#") or ": " not in line:
        continue
    names, text = line.strip().split(": ", 1)
    for n in split(names):
        # Structures that some people lack are in brackets in the atlas
        n = f"({n})" if f"({n})" in ids else n
        if n not in ids and n not in groups and n not in pieces:
            problems.append(f"description of unknown structure: {n}")
        written[n] = text
written |= clinical

info = {}
for n in sorted({p["n"] for p in parts} | groups | pieces | {m["n"] for m in muscles} | {x["n"] for x in sets}):
    e = {}
    if la := first(n):
        e["l"] = la
    if n in written:
        e["t"] = written[n]
    elif a := about(n):
        e["t"] = a[0]
        if a[1]:
            e["u"] = a[1].split("wikipedia.org/wiki/")[-1]
    if e:
        info[n] = e
problems += [f"Latin name for unknown structure: {n}" for n in own if n not in info]
json.dump(info, open(f"{out}/about.json", "w"), ensure_ascii=False, separators=(",", ":"))
names = {p["n"] for p in parts}
print(f"{len(muscles)} muscles, {len(routes)} routes, {len(also)} everyday names, {len(sets)} groups and {len(places)} places from clinics")
print(f"of {len(names)} structures: {sum('l' in info.get(n, {}) for n in names)} have Latin, {sum('t' in info.get(n, {}) for n in names)} have a description")
print("\n".join(problems) or "no problems")
