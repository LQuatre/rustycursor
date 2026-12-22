"""Serves rustyfiles' add-on list with the packaged rustycursor added, on this PC only.

usage: python tools/test-addons.py ZIP...  (the last one is offered)
Then start rustyfiles with RUSTYFILES_ADDONS_MANIFEST=http://127.0.0.1:8765/addons.json
"""

import hashlib
import json
import re
import sys
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

PORT = 8765
OFFICIAL = "https://raw.githubusercontent.com/gelenmedya/rustyfiles/main/addons.json"
zips = {Path(a).name: Path(a).read_bytes() for a in sys.argv[1:]}
icon = (Path(__file__).resolve().parent.parent / "assets" / "rustycursor-256.png").read_bytes()
name = Path(sys.argv[-1]).name
base = f"http://127.0.0.1:{PORT}/"
entry = {
    "id": "rustycursor",
    "name": "rustycursor",
    "version": re.search(r"rustycursor-(.+)-x64\.zip", name)[1],
    "license": "MIT",
    "by": "community",
    "author": "LQuatre",
    "experimental": True,
    "source": "https://github.com/LQuatre/rustycursor",
    "icon": base + "icon.png",
    "files": {"x64": {"url": base + name, "sha256": hashlib.sha256(zips[name]).hexdigest(), "size": len(zips[name])}},
    "summary": "Cursor packs for Windows in one click, with their authors and sources",
    "description": "A gallery of cursor packs, each with its author, licence and source. Installs and applies a pack without "
    "administrator rights, imports your own from a zip or a folder, puts your earlier cursors back, and can follow Windows' "
    "light and dark theme.",
    "usage": "Install it, then Open it. Before you remove it, use Restore to get your earlier cursors back.",
}
with urllib.request.urlopen(OFFICIAL, timeout=20) as r:
    listed = json.load(r)
listed["addons"].append(entry)
served = {"/addons.json": json.dumps(listed).encode(), "/icon.png": icon, **{"/" + n: b for n, b in zips.items()}}


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        body = served.get(self.path)
        self.send_response(200 if body else 404)
        self.send_header("Content-Length", str(len(body or b"")))
        self.end_headers()
        self.wfile.write(body or b"")


print(base + "addons.json", "offers", name, flush=True)
ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
