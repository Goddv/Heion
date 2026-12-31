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
        shutil.copytree(ROOT / "docs/preview", docs / "preview")
        shutil.copyfile(ROOT / "docs/index.html", docs / "index.html")
        self.output = self.work / "_site"

    def stage(self, version, *, missing=False, draft=False, prerelease=False, error=None):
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
        if missing or draft or prerelease or error:
            self.assertNotEqual(run.returncode, 0)
            if error:
                self.assertIn(error, run.stderr)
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

    def test_desktop_showcases_ship_with_the_site(self):
        page = self.stage("0.2.9.3")
        site = self.output / "site"
        for section in ("tour", "compare", "motion", "desktops"):
            self.assertEqual(page.count(f'id="{section}"'), 1)
            self.assertIn(f'href="#{section}"', page)
        for script in ("showcase", "settings-demo"):
            for extension in ("js", "css"):
                name = f"{script}.{extension}"
                self.assertIn(f'"site/{name}"', page)
                self.assertTrue((site / name).is_file())
        for view in ("appearance", "spaces", "tabs", "manager", "newtab"):
            self.assertIn(f'data-view="{view}"', page)
            before, after = [(site / f"{view}-{version}.webp").read_bytes()
                             for version in ("0293", "030")]
            self.assertNotEqual(before, after)
        for platform in ("macos", "linux", "windows"):
            self.assertIn(f'value="{platform}"', page)
            for extension in ("webp", "mp4", "webm"):
                self.assertTrue((site / f"spaces-{platform}.{extension}").is_file())
        for file in ("settings-030.mp4", "settings-030.webm", "setup-style-030.webp", "fjord-updates.webp"):
            self.assertTrue((site / file).is_file())
        self.assertNotIn("autoplay", page)
        self.assertEqual(page.count('preload="none"'), 2)

    def test_preview_keeps_public_installers(self):
        page = self.stage("0.2.9.3")
        self.assertIn("Heion 0.3 preview · Codename Fjord", page)
        self.assertIn("current 0.2 interface", page)

    def test_stable_release_removes_preview(self):
        page = self.stage("0.3.0")
        self.assertIn("Heion 0.3 · Codename Fjord", page)
        self.assertNotIn("Heion 0.3 preview", page)
        self.assertNotIn("0.2 interface", page)
        self.assertNotIn("data-focus-preview", page)
        self.assertIn("Updates <span>Tab volume</span>", page)
        self.assertFalse((self.output / "site/fjord-focus-day.webp").exists())

    def test_keyboard_preview_follows_public_release(self):
        # A newer checkout must not promise a feature or depend on a
        # screenshot before that release is public.
        for image in (self.work / "docs/preview").glob("Heion-0.3.2-*.webp"):
            image.unlink()
        page = self.stage("0.3.1")
        self.assertNotIn("0.3.2", page)
        self.assertNotIn('id="extensions"', page)
        self.assertNotIn('data-extensions-preview', page)
        self.assertFalse((self.output / "site/fjord-extensions-day.webp").exists())
        self.assertIn("Heion 0.3.1 · Codename Fjord", page)
        self.assertIn('id="tour-stage" data-focus-preview', page)
        self.assertIn("Updates <span>Keyboard focus</span>", page)
        self.assertNotIn("Updates <span>Tab volume</span>", page)
        self.assertIn('id="highlights-title">Try the controls from 0.3.0', page)
        for topic in ("whats-new", "appearance", "tab-volume"):
            self.assertIn(f'data-link="{topic}"', page)
        for theme in ("day", "night"):
            source = ROOT / "docs/preview" / f"Heion-0.3.1-focus-{theme}.webp"
            staged = self.output / "site" / f"fjord-focus-{theme}.webp"
            self.assertEqual(staged.read_bytes(), source.read_bytes())

    def test_extensions_tour_and_earlier_releases(self):
        page = self.stage("0.3.2")
        self.assertIn("Heion 0.3.2 · Codename Fjord", page)
        self.assertNotIn("doesn’t yet support extensions", page)
        self.assertIn("Some websites, videos and extensions", page)
        self.assertIn('href="#extensions">Try Heion 0.3.2', page)
        self.assertIn('id="tour-stage" data-extensions-preview', page)
        self.assertIn("Updates <span>Extensions</span>", page)
        self.assertNotIn("data-focus-preview", page)
        self.assertNotIn("Updates <span>Keyboard focus</span>", page)
        self.assertIn('id="focus"', page)
        self.assertIn(f"{RELEASES}/tag/heion-v0.3.1", page)
        self.assertIn('href="site/fjord-focus-day.webp"', page)
        self.assertNotIn('src="preview/', page)
        for topic in ("extensions", "streaming-video", "whats-new", "appearance", "tab-volume"):
            self.assertEqual(page.count(f'id="{topic}"'), 1)
            self.assertIn(f'data-link="{topic}"', page)
        for name, version in (("extensions", "0.3.2"), ("focus", "0.3.1")):
            for theme in ("day", "night"):
                source = ROOT / "docs/preview" / f"Heion-{version}-{name}-{theme}.webp"
                staged = self.output / "site" / f"fjord-{name}-{theme}.webp"
                self.assertEqual(staged.read_bytes(), source.read_bytes())
        script = (self.output / "site/highlights.js").read_text(encoding="utf-8")
        for label in ("Hide comments", "Show comments", "Seek to 0:35", "Load next part", "Try again"):
            self.assertIn(label, script)
        for name in ("day.webp", "night.webp"):
            self.assertTrue((self.output / "site" / name).is_file())

    def test_later_installer_keeps_last_matching_tour(self):
        page = self.stage("0.3.2.1")
        self.assertIn('data-extensions-preview', page)
        self.assertIn('href="#extensions">Try Heion 0.3.2', page)

    def test_missing_tour_image_stops_staging(self):
        (self.work / "docs/preview/Heion-0.3.2-extensions-night.webp").unlink()
        self.stage("0.3.2", error="Missing Updates screenshot")

    def test_unavailable_installers_do_not_publish(self):
        for flag in ("draft", "prerelease", "missing"):
            with self.subTest(flag=flag):
                self.stage("0.3.2", **{flag: True})


if __name__ == "__main__":
    unittest.main()
