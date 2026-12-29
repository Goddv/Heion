"""Check the Heion website against stable and unreleased installer manifests."""

import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
REPO = "Goddv/Heion"
RELEASES = f"https://github.com/{REPO}/releases"


class WebsiteTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.work = Path(temp.name)
        docs = self.work / "docs"
        shutil.copytree(ROOT / "docs/site", docs / "site")
        shutil.copyfile(ROOT / "docs/index.html", docs / "index.html")
        self.output = self.work / "_site"

    def stage(self, version, *, missing=False, draft=False, prerelease=False):
        tag = f"heion-v{version}"
        installers = [
            f"Heion-{version}-arm64.dmg",
            f"Heion-{version}-x86_64.dmg",
            f"Heion-{version}-windows-x64-install.exe",
            f"Heion-{version}-windows-x64-setup.exe",
            f"heion_{version}_amd64.deb",
            f"heion_{version}_arm64.deb",
            f"heion-{version}-1.fc44.x86_64.rpm",
            f"heion-{version}-1.fc44.aarch64.rpm",
        ]
        manifest = {
            "tag_name": tag,
            "draft": draft,
            "prerelease": prerelease,
            "assets": [{"name": name, "state": "uploaded"} for name in installers],
        }
        if missing:
            manifest["assets"].pop()
        (self.work / "release.json").write_text(json.dumps(manifest), encoding="utf-8")
        run = subprocess.run(
            [sys.executable, ROOT / "scripts/stage-website.py", "release.json", REPO],
            cwd=self.work, text=True, capture_output=True,
        )
        if missing or draft or prerelease:
            self.assertNotEqual(run.returncode, 0)
            self.assertFalse(self.output.exists())
            return
        self.assertEqual(run.returncode, 0, run.stderr)
        page = (self.output / "index.html").read_text(encoding="utf-8")
        self.assertIn(f'content="{tag}"', page)
        self.assertIn(f"{RELEASES}/tag/{tag}", page)
        self.assertIn(f"Get Heion {version}</h2>", page)
        self.assertCountEqual(
            re.findall(r'href="([^"]+/releases/download/[^"]+)"', page),
            [f"{RELEASES}/download/{tag}/{name}" for name in installers],
        )
        return page

    def test_release_tour_links_and_comparison_assets(self):
        page = self.stage("0.2.9.3")
        notes = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
        for topic in ("whats-new", "appearance", "tab-volume"):
            self.assertIn(f"https://goddv.github.io/Heion/#{topic}", notes)
            self.assertEqual(page.count(f'id="{topic}"'), 1)
            self.assertIn(f'data-link="{topic}"', page)
        for file in ("highlights.js", "highlights.css"):
            self.assertIn(f'"site/{file}"', page)
            self.assertTrue((self.output / "site" / file).is_file())
        # Direct fragment navigation in Heion can skip lazy images below the fold.
        for light in ("day", "night"):
            name = f"fjord-horizon-{light}.webp"
            tag = re.search(rf'<img [^>]*src="site/{re.escape(name)}"[^>]*>', page)
            self.assertIsNotNone(tag)
            self.assertNotIn('loading="lazy"', tag[0])
            self.assertTrue((self.output / "site" / name).is_file())
        for desktop in ("linux", "windows"):
            for base in ("basic", "neutral"):
                for mode in ("light", "dark"):
                    image = self.output / "site" / f"{desktop}-{base}-{mode}.webp"
                    self.assertTrue(image.is_file(), image)

    def test_preview_keeps_public_installers(self):
        page = self.stage("0.2.9.3")
        self.assertIn("Heion 0.3 preview · Codename Fjord", page)
        self.assertIn("current 0.2 interface", page)

    def test_stable_release_removes_preview(self):
        page = self.stage("0.3.0")
        self.assertIn("Heion 0.3 · Codename Fjord", page)
        self.assertNotIn("Heion 0.3 preview", page)
        self.assertNotIn("0.2 interface", page)

    def test_unavailable_installers_do_not_publish(self):
        for flag in ("draft", "prerelease", "missing"):
            with self.subTest(flag=flag):
                self.stage("0.3.0", **{flag: True})


if __name__ == "__main__":
    unittest.main()
