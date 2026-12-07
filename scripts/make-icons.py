#!/usr/bin/env python3
"""Render launcher raster icons from Heion's 1024x1024 master.

    ./scripts/make-icons.py

Produces, all committed so a release needs no image tooling:

    assets/icon/heion-{128,256,512}.png   the hicolor sizes the Linux packages
                                          install, at the sizes their directory
                                          names claim
    assets/icon/heion.ico                 the Windows installer's icon
    assets/windows/msix/*.png             the MSIX package's logos, named as
                                          AppxManifest.xml refers to them

`assets/icon/Heion.icns` is built separately by scripts/make-icns.sh, which
uses stock macOS tools and so cannot run anywhere else.

Export the Default appearance of assets/icon/Heion.icon to
assets/icon/heion-1024.png after editing the artwork.

Needs Pillow. This is the one script in the tree with a dependency outside the
standard library, which is why its output is committed rather than generated at
package time.
"""

import sys
from pathlib import Path

try:
    from PIL import Image
except ImportError:
    raise SystemExit("this needs Pillow: pip install Pillow")

ROOT = Path(__file__).resolve().parent.parent
MASTER = ROOT / "assets" / "icon" / "heion-1024.png"

# The sizes the .deb, .rpm, tarball and AppDir install into
# /usr/share/icons/hicolor/<size>x<size>/apps/. 1024 is the master itself.
HICOLOR = (128, 256, 512)

# What Windows wants in an .ico. 256 is the largest the format can describe —
# its width and height fields are one byte each, with zero meaning 256.
ICO = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]

# The logos scripts/windows/AppxManifest.xml names, at the sizes Windows asks
# for at 100% scale. Plain names, with no scale qualifiers: those only work
# through a resources.pri, which the package does not carry.
MSIX = {"Square44x44Logo": 44, "Square150x150Logo": 150, "StoreLogo": 50}


def main() -> int:
    if not MASTER.exists():
        raise SystemExit(f"missing {MASTER}")

    master = Image.open(MASTER).convert("RGBA")
    if master.size != (1024, 1024):
        raise SystemExit(f"{MASTER} is {master.size[0]}x{master.size[1]}, expected 1024x1024")

    for size in HICOLOR:
        out = MASTER.with_name(f"heion-{size}.png")
        # Preserve the layered mark’s edges at smaller launcher sizes.
        master.resize((size, size), Image.LANCZOS).save(out, optimize=True)
        print(f"wrote {out.relative_to(ROOT)}")

    # Resized here so the ICO encoder keeps the frames as they are.
    frames = [master.resize(size, Image.LANCZOS) for size in ICO]
    ico = MASTER.with_name("heion.ico")
    frames[-1].save(ico, format="ICO", sizes=ICO, append_images=frames[:-1])
    print(f"wrote {ico.relative_to(ROOT)}")

    msix = ROOT / "assets" / "windows" / "msix"
    msix.mkdir(parents=True, exist_ok=True)
    for name, size in MSIX.items():
        out = msix / f"{name}.png"
        master.resize((size, size), Image.LANCZOS).save(out, optimize=True)
        print(f"wrote {out.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
