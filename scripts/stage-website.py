"""Stage Heion's GitHub Pages site with the latest stable installer URLs."""

import json
from pathlib import Path
import re
import shutil
import sys


TAG = r"heion-v(\d+\.\d+\.\d+(?:\.\d+)?)"


def version_order(version: str) -> tuple[int, ...]:
    return tuple(int(part) for part in version.split(".") + ["0"])[:4]


def replace_once(page: str, previous: str, updated: str) -> str:
    if page.count(previous) != 1:
        raise SystemExit(f"Expected exactly one {previous!r} in docs/index.html")
    return page.replace(previous, updated, 1)


def main() -> None:
    release_path, repository = sys.argv[1:]
    release = json.loads(Path(release_path).read_text())
    latest = re.fullmatch(TAG, release["tag_name"], re.ASCII)
    if not latest or release["draft"] or release["prerelease"]:
        raise SystemExit("Expected a public stable Heion release")

    docs = Path("docs")
    page = (docs / "index.html").read_text(encoding="utf-8")
    minimum = re.search(rf'name="heion-release" content="({TAG})"', page, re.ASCII)
    if not minimum:
        raise SystemExit("Missing a valid Heion release in the site metadata")
    latest_tag, latest_version = latest[0], latest[1]
    minimum_tag, minimum_version = minimum[1], minimum[2]
    if version_order(latest_version) < version_order(minimum_version):
        print(f"::notice::The site will deploy when {minimum_tag} is public.")
        return

    assets = {asset["name"] for asset in release["assets"] if asset["state"] == "uploaded"}
    base = f"https://github.com/{repository}/releases"
    page = replace_once(page, f'content="{minimum_tag}"', f'content="{latest_tag}"')
    page = replace_once(page, f"{base}/tag/{minimum_tag}", f"{base}/tag/{latest_tag}")
    page = replace_once(page, f"Get Heion {minimum_version}</h2>", f"Get Heion {latest_version}</h2>")
    # The tour previews Heion 0.3 while downloads still point at 0.2.
    # Lift the preview label only when the stable installers catch up.
    version = version_order(latest_version)
    show_extensions = version >= version_order("0.3.2")
    show_focus = version >= version_order("0.3.1")
    if show_extensions:
        page = replace_once(
            page,
            "Some websites and videos may still have issues.",
            "Some websites, videos and extensions may still have issues.",
        )
    if version >= version_order("0.3.0"):
        label = "0.3.2" if show_extensions else "0.3.1" if show_focus else "0.3"
        page = replace_once(page, "Heion 0.3 preview · Codename Fjord", f"Heion {label} · Codename Fjord")
        page = replace_once(
            page,
            "The tour previews Heion 0.3. These installers use the current 0.2 interface.",
            "Free and open source. Choose the installer for your desktop.",
        )

    # Every installer the page links to, for macOS, Windows and Linux, is
    # named after the release; each must be public in the latest one.
    prefix = f"{base}/download/{minimum_tag}/"
    linked = sorted(set(re.findall(rf'{re.escape(prefix)}([^"]+)"', page)))
    if not linked:
        raise SystemExit("Expected installer links in docs/index.html")
    for previous in linked:
        filename = previous.replace(minimum_version, latest_version)
        if filename not in assets:
            raise SystemExit(f"Missing public installer {filename}")
        page = page.replace(f"{prefix}{previous}", f"{base}/download/{latest_tag}/{filename}")

    # Keep historical links intact while changing the featured Updates
    # scene. A checkout can lead the release while installers are being built.
    start, end = "<!-- release-0.3.2 -->", "<!-- /release-0.3.2 -->"
    if page.count(start) != 1 or page.count(end) != 1 or page.index(start) >= page.index(end):
        raise SystemExit("Missing or repeated 0.3.2 tour in docs/index.html")
    previous, tour = page.split(start)
    section, following = tour.split(end)
    page = previous + (section if show_extensions else "") + following

    previews = []
    if show_focus:
        previews.append(("0.3.1", "focus"))
        name, caption = "focus", "Keyboard focus"
        if show_extensions:
            previews.append(("0.3.2", "extensions"))
            page = page.replace("preview/Heion-0.3.1-focus-day.webp", "site/fjord-focus-day.webp")
            name, caption = "extensions", "Extensions"
            page = replace_once(
                page, 'href="#compare">Explore Heion 0.3', 'href="#extensions">Try Heion 0.3.2',
            )
        page = replace_once(page, 'id="tour-stage"', f'id="tour-stage" data-{name}-preview')
        page = replace_once(page, "Updates <span>Tab volume</span>", f"Updates <span>{caption}</span>")

    screenshots = {}
    for number, name in previews:
        for theme in ("day", "night"):
            image = docs / "preview" / f"Heion-{number}-{name}-{theme}.webp"
            if not image.is_file():
                raise SystemExit(f"Missing Updates screenshot {image}")
            screenshots[f"fjord-{name}-{theme}.webp"] = image

    stage = Path("_site")
    shutil.copytree(docs / "site", stage / "site")
    for filename, image in screenshots.items():
        shutil.copyfile(image, stage / "site" / filename)
    (stage / "index.html").write_text(page, encoding="utf-8")
    print(f"Staged the website for {latest_tag}.")


if __name__ == "__main__":
    main()
