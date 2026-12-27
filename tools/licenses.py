#!/usr/bin/env python3
"""Writes LICENSES.txt: what the app is made of, and under which terms. Run after changing Cargo.toml."""
import json, pathlib, subprocess
root = pathlib.Path(__file__).resolve().parent.parent
seen = {}
for target in ("x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnu"):
    meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--filter-platform", target], cwd=root, check=True, capture_output=True, text=True).stdout)
    node = {n["id"]: n for n in meta["resolve"]["nodes"]}
    pack = {p["id"]: p for p in meta["packages"]}
    todo, used = [meta["resolve"]["root"]], set()
    while todo:
        i = todo.pop()
        if i in used:
            continue
        used.add(i)
        todo += [d["pkg"] for d in node[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    for i in used:
        if i != meta["resolve"]["root"]:
            seen[(pack[i]["name"], pack[i]["version"])] = pack[i]
texts, order = {}, []
def add(who, text):
    text = text.replace("\r\n", "\n").strip()
    if text not in texts:
        texts[text] = []
        order.append(text)
    texts[text].append(who)
for (name, version), p in sorted(seen.items()):
    where = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in where.iterdir() if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")))
    # One text is enough where there is a choice; MIT is the shortest.
    pick = [f for f in files if "MIT" in f.name.upper()] or files
    who = f"{name} {version} ({p.get('license') or 'see text'})"
    if pick:
        for f in pick:
            add(who, f.read_text(errors="replace"))
    else:
        add(who, f"The package names its license, {p.get('license')}, without a text of its own. Source: {p.get('repository') or 'crates.io'}")
for f in sorted((root / "assets").rglob("*LICENSE*")) + sorted((root / "assets").rglob("OFL*")):
    add(f"{f.parent.name}/{f.name}", f.read_text(errors="replace"))
out = ["Tearsheet is made with the work below. Thank you.\n"]
for t in order:
    out.append("=" * 78 + "\n" + "\n".join(texts[t]) + "\n" + "-" * 78 + "\n" + t + "\n")
(root / "LICENSES.txt").write_text("\n".join(out))
print(len(seen), "packages,", len(order), "texts")
