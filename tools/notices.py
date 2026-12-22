"""Writes the licences of the libraries in the program. usage: python tools/notices.py OUTPUT_FILE"""

import json
import subprocess
import sys
from pathlib import Path

run = subprocess.run(
    ["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
    capture_output=True, check=True, encoding="utf-8",
)
data = json.loads(run.stdout)
packages = {p["id"]: p for p in data["packages"]}
nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
# what ends up in the program: no build or test tools
todo, used = [i for i, p in packages.items() if p["name"] == "rustycursor"], set()
while todo:
    if (i := todo.pop()) not in used:
        used.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]

texts, lines = {}, []
for p in sorted((packages[i] for i in used if packages[i]["source"]), key=lambda p: (p["name"], p["version"])):
    name = f"{p['name']} {p['version']}"
    lines.append(f"{name}: {p['license'] or 'see its files'} ({p['repository'] or 'no page'})")
    folder = Path(p["manifest_path"]).parent
    for f in sorted(folder.iterdir()):
        if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")):
            texts.setdefault(f.read_text("utf-8", "replace").strip(), []).append(name)

# rf-gpui keeps its licence at the top of its repository
for p in packages.values():
    if p["name"] == "gpui":
        top = next(d for d in Path(p["manifest_path"]).parents if (d / "LICENSE-APACHE").exists())
        texts.setdefault((top / "LICENSE-APACHE").read_text("utf-8").strip(), []).append("rf-gpui (every gpui library)")

out = ["rustycursor contains these libraries:", "", *lines]
for text, names in texts.items():
    out += ["", "=" * 100, ", ".join(names), "=" * 100, "", text]
Path(sys.argv[1]).write_text("\n".join(out) + "\n", "utf-8", newline="\n")
print(len(lines), "libraries,", len(texts), "texts")
