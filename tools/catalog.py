"""Writes packs.json from the packs' GitHub releases; with --check, compares it with what the releases hold now.

usage: python tools/catalog.py CACHE_FOLDER [--check]
"""

import hashlib
import json
import re
import sys
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

# id, name, author, licence, repository, release, asset pattern (its group is the variant's name)
DOWNLOADS = [
    ("bibata", "Bibata", "ful1e5", "GPL-3.0", "ful1e5/Bibata_Cursor", "v2.0.7", r"Bibata-(.+)-Windows\.zip"),
    ("breezex", "BreezeX", "ful1e5", "GPL-3.0", "ful1e5/BreezeX_Cursor", "v2.0.1", r"BreezeX-(.+)-Windows\.zip"),
    ("google", "Google Cursor", "ful1e5", "GPL-3.0", "ful1e5/Google_Cursor", "v2.0.0", r"GoogleDot-(.+)-Windows\.zip"),
    ("fuchsia", "Fuchsia", "ful1e5", "GPL-3.0", "ful1e5/fuchsia-cursor", "v2.0.1", r"Fuchsia(?:-(.+))?-Windows\.zip"),
    ("nordzy", "Nordzy", "guillaumeboehm", "GPL-3.0", "guillaumeboehm/Nordzy-cursors", "v2.4.0",
     r"Nordzy-cursors(?:-(.+))?_windows\.zip"),
    ("macos", "macOS", "ful1e5", "GPL-3.0", "ful1e5/apple_cursor", "v2.0.1", r"macOS(?:-(.+))?-Windows\.zip"),
]
# no licence that allows passing the files on: a link only
WIN11 = {
    "id": "windows-11-concept",
    "name": "Windows 11 Cursors Concept",
    "author": "jepriCreations",
    "license": "",
    "source": "https://www.deviantart.com/jepricreations/art/Windows-11-Cursors-Concept-v2-886489356",
    "mode": "link",
    "variants": [],
}


def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "catalog"}), timeout=50) as r:
        return r.read()


def variant(cache, family, asset, label):
    data = get(asset["browser_download_url"])
    (cache / asset["name"]).write_bytes(data)
    label = (label or "Default").replace("-", " ")
    return {
        "id": f"{family}-{label.lower().replace(' ', '-')}",
        "name": label[0].upper() + label[1:],
        "url": asset["browser_download_url"],
        "sha256": hashlib.sha256(data).hexdigest(),
        "size": len(data),
        "preview": None,
    }


def main():
    cache = Path(sys.argv[1])
    cache.mkdir(parents=True, exist_ok=True)
    families = []
    with ThreadPoolExecutor(6) as pool:
        for fid, name, author, licence, repo, tag, pattern in DOWNLOADS:
            release = json.loads(get(f"https://api.github.com/repos/{repo}/releases/tags/{tag}"))
            found = [(a, m[1]) for a in release["assets"] if (m := re.fullmatch(pattern, a["name"]))]
            jobs = [pool.submit(variant, cache, fid, a, label) for a, label in found]
            families.append({
                "id": fid, "name": name, "author": author, "license": licence,
                "source": f"https://github.com/{repo}", "mode": "download", "variants": jobs,
            })
        for f in families:
            f["variants"] = sorted((j.result() for j in f["variants"]), key=lambda v: (v["name"] != "Default", v["name"]))
    families.insert(-1, WIN11)

    target = Path(__file__).resolve().parent.parent / "packs.json"
    if target.exists():  # previews are added by hand: they are kept
        kept = {v["id"]: v.get("preview") for f in json.loads(target.read_text("utf-8"))["families"] for v in f["variants"]}
        for f in families:
            for v in f["variants"]:
                v["preview"] = kept.get(v["id"])
    text = json.dumps({"families": families}, indent=2, ensure_ascii=False) + "\n"
    if "--check" in sys.argv:
        if target.read_text("utf-8") != text:
            sys.exit("packs.json differs from the releases")
        print("packs.json matches the releases")
    else:
        target.write_text(text, "utf-8", newline="\n")
        print(sum(len(f["variants"]) for f in families), "variants written")


main()
