"""Carry one complete, previously deployed asset revision into a Pages artifact.

No network or arbitrary extraction here: GitHub Actions downloads the prior
successful deployment's artifact, then this helper copies only safe regular
assets for the exact prior SHA into the new site. The new index never changes.
"""
from __future__ import annotations

import argparse
import re
import shutil
import tarfile
import tempfile
from pathlib import Path

SHA = re.compile(r"[0-9a-f]{40}")
ASSET = re.compile(r"[a-zA-Z0-9_-]+\.(?:js|mjs|wasm|css)")
REQUIRED = {
    "show3d.js", "show3d_bg.wasm", "show3d_webgpu.js", "show3d_webgpu_bg.wasm",
    "tiktok_live_ui.mjs", "tiktok_crowd_slots.mjs", "tiktok_gift_cues.mjs",
    "tiktok_live_events.mjs", "tiktok_screen_chat.mjs",
}
MAX_FILE = 64 * 1024 * 1024
MAX_TOTAL = 160 * 1024 * 1024


def retain(archive: Path, site: Path, prior: str, current: str) -> int:
    if not (SHA.fullmatch(prior) and SHA.fullmatch(current)):
        raise ValueError("Invalid revision")
    if prior == current:
        return 0
    dest = site / prior
    if dest.exists() or dest.is_symlink():
        raise ValueError("Prior revision already exists")
    with tarfile.open(archive, "r:*") as tar:
        assets: dict[str, tarfile.TarInfo] = {}
        index = None
        total = 0
        for member in tar:
            name = member.name.removeprefix("./")
            if name == "index.html":
                if index is not None or not member.isfile() or member.size > 1024 * 1024:
                    raise ValueError("Invalid prior index")
                index = member
                continue
            if not name.startswith(prior + "/"):
                continue
            asset = name[len(prior) + 1:]
            # The Aftermovie feature was intentionally removed. Do not
            # republish its legacy modules from a cached prior revision.
            if asset.startswith("aftermovie") or not ASSET.fullmatch(asset):
                continue
            if not member.isfile() or asset in assets or not 0 < member.size <= MAX_FILE:
                raise ValueError("Invalid prior asset: " + asset)
            total += member.size
            if total > MAX_TOTAL:
                raise ValueError("Prior revision too large")
            assets[asset] = member
        if index is None or not REQUIRED.issubset(assets):
            raise ValueError("Incomplete previous deployment")
        with tar.extractfile(index) as source:
            html = source.read()
        for entry in ("show3d.js", "show3d_webgpu.js", "tiktok_live_ui.mjs"):
            if f"./{prior}/{entry}".encode() not in html:
                raise ValueError("Previous index does not reference exact revision")
        # Staging directory outside the destination prevents a partial prior
        # revision from replacing a working current one after an I/O error.
        with tempfile.TemporaryDirectory(prefix="retain-pages-", dir=site) as tmp:
            stage = Path(tmp) / "revision"
            stage.mkdir()
            for asset, member in assets.items():
                with tar.extractfile(member) as source, (stage / asset).open("xb") as out:
                    if asset.endswith(".wasm"):
                        magic = source.read(4)
                        if magic != b"\0asm":
                            raise ValueError("Bad previous WASM header")
                        out.write(magic)
                    shutil.copyfileobj(source, out, length=1024 * 1024)
                if (stage / asset).stat().st_size != member.size:
                    raise ValueError("Truncated previous asset")
            stage.rename(dest)
    return total


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("archive", type=Path)
    p.add_argument("site", type=Path)
    p.add_argument("prior")
    p.add_argument("current")
    a = p.parse_args()
    print(f"Retained {retain(a.archive, a.site, a.prior, a.current)} bytes of previous revision")
