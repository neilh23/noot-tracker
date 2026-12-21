"""Writes the licence texts of the Rust libraries that noottracker is built from.

    cargo metadata --format-version 1 --filter-platform <target> | python3 third-party.py

Each text is written once, under the libraries that carry it. A library with no licence
file in its package is listed with the licence that its Cargo.toml names. `downloads/make.sh`
puts the result into the file THIRD-PARTY.txt of each download.
"""
import hashlib
import json
import os
import re
import sys

meta = json.load(sys.stdin)

packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
root = next(p["id"] for p in meta["packages"] if p["name"] == "noottracker")


def for_target(dep):
    """Not a library that only the tests use. The metadata is made for one target already."""
    return any(kind["kind"] != "dev" for kind in dep["dep_kinds"])


seen, todo = set(), [root]
while todo:
    at = todo.pop()
    if at in seen:
        continue
    seen.add(at)
    todo += [d["pkg"] for d in nodes[at]["deps"] if for_target(d)]

texts = {}   # hash -> (text, [names])
bare = []    # (name, licence) with no file
for pid in sorted(seen, key=lambda i: packages[i]["name"]):
    p = packages[pid]
    if p["source"] is None:
        continue  # a package of this project
    name = "%s %s" % (p["name"], p["version"])
    folder = os.path.dirname(p["manifest_path"])
    files = sorted(f for f in os.listdir(folder) if re.match(r"(?i)^(licen[sc]e|copying|notice|unlicense)", f))
    files = [f for f in files if os.path.isfile(os.path.join(folder, f))]
    if not files:
        bare.append((name, p.get("license") or "see its package"))
        continue
    for f in files:
        text = open(os.path.join(folder, f), errors="replace").read().strip()
        key = hashlib.sha256(re.sub(r"\s+", " ", text).encode()).hexdigest()
        texts.setdefault(key, (text, []))[1].append("%s (%s, %s)" % (name, p.get("license") or "?", f))

o = sys.stdout
o.write("The Rust libraries, %d of them. Each licence text is given once, under the\n" % (len(seen) - 1))
o.write("libraries that carry it.\n\n")
for text, names in sorted(texts.values(), key=lambda t: t[1][0].lower()):
    o.write("=" * 78 + "\n")
    for name in names:
        o.write(name + "\n")
    o.write("-" * 78 + "\n")
    o.write(text + "\n\n")
if bare:
    o.write("=" * 78 + "\n")
    o.write("These libraries have no licence file in their package. Each is under the\n")
    o.write("licence that its package names:\n\n")
    for name, licence in bare:
        o.write("%s: %s\n" % (name, licence))
