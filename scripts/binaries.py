#!/usr/bin/env python3
"""Write `main.binaries` into plugin.json from the assets of a release.

Usage: python scripts/binaries.py v<version>
"""
import hashlib
import json
import sys
import urllib.request
from pathlib import Path

REPO = "SdKay/winc-clangd-profiles"
NAME = "clangd-profiles"
TARGETS = ["macos-arm64", "macos-x64", "linux-arm64", "linux-x64", "windows-arm64", "windows-x64"]

if len(sys.argv) != 2:
    sys.exit(__doc__)
tag = sys.argv[1]
manifest_path = Path(__file__).resolve().parent.parent / "plugins" / NAME / "plugin.json"
manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
if tag != "v" + manifest["version"]:
    sys.exit(f"{tag} does not match plugin.json version {manifest['version']}")

binaries = {}
for target in TARGETS:
    url = f"https://github.com/{REPO}/releases/download/{tag}/{NAME}-{target}.zip"
    with urllib.request.urlopen(url, timeout=120) as reply:
        data = reply.read()
    binaries[target] = {"url": url, "sha256": hashlib.sha256(data).hexdigest(), "size": len(data)}
    print(target, len(data))

manifest["main"]["binaries"] = binaries
manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8",
                         newline="\n")
