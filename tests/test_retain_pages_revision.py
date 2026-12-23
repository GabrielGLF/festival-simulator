import io
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from retain_pages_revision import retain, REQUIRED

OLD = "a" * 40
NEW = "b" * 40
OLDER = "c" * 40


def write_archive(path, omit=None, bad_wasm=False, duplicate=False, wrong_index=False, symlink=False, legacy_aftermovie=False):
    def add(tar, name, data):
        info = tarfile.TarInfo(name); info.size = len(data)
        tar.addfile(info, io.BytesIO(data))
    with tarfile.open(path, "w") as tar:
        revision = OLDER if wrong_index else OLD
        html = " ".join(f"./{revision}/{name}" for name in REQUIRED)
        if legacy_aftermovie:
            html += f' <script type="module" src="./{revision}/aftermovie_ui.mjs"></script>'
        add(tar, "./index.html", html.encode())
        for name in REQUIRED - {omit}:
            data = b"\x00asm\x01\x00\x00\x00" if name.endswith(".wasm") and not bad_wasm else b"fixture"
            add(tar, f"./{OLD}/{name}", data)
        if legacy_aftermovie:
            for name in ("aftermovie_ui.mjs","aftermovie_moments.mjs","aftermovie_export.mjs","aftermovie.css"):
                add(tar, f"./{OLD}/{name}", b"old feature")
        add(tar, f"./{OLDER}/show3d.js", b"ancient")
        add(tar, f"./{OLD}/../../outside.js", b"must not extract")
        if duplicate:
            add(tar, f"./{OLD}/show3d.js", b"duplicate")
        if symlink:
            link = tarfile.TarInfo(f"./{OLD}/linked.mjs")
            link.type = tarfile.SYMTYPE
            link.linkname = "../../private"
            tar.addfile(link)


class RetentionTests(unittest.TestCase):
    def fixture(self, **kwargs):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        site = root / "site"; site.mkdir()
        (site / NEW).mkdir()
        (site / "index.html").write_text("NEW INDEX")
        archive = root / "old.tar"
        write_archive(archive, **kwargs)
        return root, site, archive

    def test_preserve_only_exact_prior_assets(self):
        root, site, archive = self.fixture()
        self.assertGreater(retain(archive, site, OLD, NEW), 0)
        self.assertEqual({p.name for p in (site / OLD).iterdir()}, REQUIRED)
        self.assertEqual((site / "index.html").read_text(), "NEW INDEX")
        self.assertTrue((site / NEW).is_dir())
        self.assertFalse((site / OLDER).exists())
        self.assertFalse((root / "outside.js").exists())

    def test_prior_assets_preserved_without_removed_aftermovie(self):
        _, site, archive = self.fixture(legacy_aftermovie=True)
        self.assertGreater(retain(archive, site, OLD, NEW), 0)
        self.assertEqual({p.name for p in (site / OLD).iterdir()}, REQUIRED)

    def test_incomplete_invalid_or_partial_never_retained(self):
        for kwargs in [dict(omit="show3d.js"), dict(bad_wasm=True),
                       dict(duplicate=True), dict(wrong_index=True), dict(symlink=True)]:
            with self.subTest(kwargs=kwargs):
                _, site, archive = self.fixture(**kwargs)
                with self.assertRaises(ValueError):
                    retain(archive, site, OLD, NEW)
                self.assertFalse((site / OLD).exists())
                self.assertEqual((site / "index.html").read_text(), "NEW INDEX")

    def test_same_revision_and_unsafe_sha(self):
        _, site, archive = self.fixture()
        self.assertEqual(retain(archive, site, NEW, NEW), 0)
        with self.assertRaises(ValueError):
            retain(archive, site, "../invalid", NEW)


if __name__ == "__main__":
    unittest.main()
