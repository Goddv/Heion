"""Write Heion's Linux or Windows update feed: the release's version and
notes, and the name, format, architecture, size and SHA-256 of every package
for that platform.

    update-feed.py linux PACKAGES_DIR VERSION BASE_URL NOTES_FILE > heion-linux-feed.json
    update-feed.py windows PACKAGES_DIR VERSION BASE_URL NOTES_FILE > heion-windows-feed.json

The updater (src/updates/feed.rs) picks the package matching how it was
installed and checks it against this feed, which make-update-feed.sh signs.
"""

import hashlib
import json
import re
import sys
from pathlib import Path

# Package names' architectures, as Rust's std::env::consts::ARCH says them.
ARCH = {"amd64": "x86_64", "arm64": "aarch64", "x64": "x86_64"}
# (pattern, format) per platform. Each pattern's one group is the architecture.
PATTERNS = {
    "linux": [
        (r"Heion-.+-(x86_64|aarch64)\.AppImage", "appimage"),
        (r"heion_.+_(amd64|arm64)\.deb", "deb"),
        (r"heion-.+\.(x86_64|aarch64)\.rpm", "rpm"),
        (r"Heion-.+-(x86_64|aarch64)\.flatpak", "flatpak"),
        (r"heion_.+_(amd64|arm64)\.snap", "snap"),
        (r"heion-.+-(x86_64|aarch64)-linux-gnu\.tar\.gz", "tarball"),
    ],
    "windows": [
        (r"Heion-.+-windows-(x64|arm64)\.msix", "msix"),
        (r"Heion-.+-windows-(x64|arm64)-setup\.exe", "nsis"),
        (r"Heion-.+-windows-(x64|arm64)\.zip", "zip"),
    ],
}


def main() -> None:
    platform, packages, version, base, notes = sys.argv[1:]
    if platform not in PATTERNS:
        raise SystemExit(f"unknown platform {platform}: {', '.join(PATTERNS)}")
    if not base.startswith("https://") or not base.endswith("/"):
        raise SystemExit(f"base URL must be an HTTPS directory: {base}")
    assets = []
    for path in sorted(Path(packages).iterdir()):
        for pattern, kind in PATTERNS[platform]:
            match = re.fullmatch(pattern, path.name)
            if match:
                digest = hashlib.sha256(path.read_bytes()).hexdigest()
                assets.append({
                    "name": path.name,
                    "format": kind,
                    "arch": ARCH.get(match.group(1), match.group(1)),
                    "size": path.stat().st_size,
                    "sha256": digest,
                })
                break
    if not assets:
        raise SystemExit(f"no {platform} packages in {packages}")
    feed = {
        "version": version,
        "notes": Path(notes).read_text(encoding="utf-8").strip(),
        "base": base,
        "assets": assets,
    }
    json.dump(feed, sys.stdout, indent=2, ensure_ascii=False)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
