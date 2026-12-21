#!/usr/bin/env python3
"""Stage an isolated, locked WebGPU build with the upstream device-feature cache fix."""
import argparse
import hashlib
import io
import shutil
import tarfile
import urllib.request
from pathlib import Path

VERSION = "30.0.2"
SHA256 = "146fc3d654250e6207921a66c87534c621bc886c70df83dcf466c1d66813810e"
CRATE = f"wgpu-{VERSION}"
BEVY_VERSION = "0.20.1"
BEVY_CRATE = f"bevy_render-{BEVY_VERSION}"
BEVY_SHA = "0c74591faf8ff1b84beb59e93f05b233a03c62d1cbc446874bd2231b72dde184"

def read_crate(crate, package, sha, local):
    if local is not None:
        data = local.read_bytes()
    else:
        with urllib.request.urlopen(f"https://static.crates.io/crates/{package}/{crate}.crate",
                                    timeout=45) as response:
            data = response.read(2 << 20)
    if hashlib.sha256(data).hexdigest() != sha:
        raise ValueError(f"Locked {crate} archive checksum mismatch")
    return data

def unpack_crate(archive, crate, vendor):
    with tarfile.open(fileobj=io.BytesIO(archive), mode="r:gz") as tar:
        for member in tar:
            parts = Path(member.name).parts
            if not parts or parts[0] != crate or ".." in parts:
                raise ValueError("Unexpected package path")
            target = vendor.joinpath(*parts)
            if member.isdir():
                target.mkdir(parents=True, exist_ok=True)
            elif member.isfile():
                target.parent.mkdir(parents=True, exist_ok=True)
                with tar.extractfile(member) as src, target.open("wb") as dst:
                    shutil.copyfileobj(src, dst)
            else:
                raise ValueError("Unexpected archive entry type")


def replace_once(source, old, new):
    if source.count(old) != 1:
        raise ValueError("Dependency change does not match the reviewed patch")
    return source.replace(old, new)

def device_patch(source, cache_limits=False):
    source = replace_once(
        source, "                WebDevice {\n                    inner: device,",
        "                WebDevice {\n"
        "                    features: map_wgt_features(device.features()),\n"
        "                    inner: device,",
    )
    source = replace_once(
        source, "pub struct WebDevice {\n    pub(crate) inner: webgpu_sys::GpuDevice,",
        "pub struct WebDevice {\n    pub(crate) inner: webgpu_sys::GpuDevice,\n"
        "    // Granted capabilities are immutable for this specific device.\n"
        "    features: wgt::Features,",
    )
    source = replace_once(
        source, "impl dispatch::DeviceInterface for WebDevice {\n"
        "    fn features(&self) -> crate::Features {\n        map_wgt_features(self.inner.features())\n",
        "impl dispatch::DeviceInterface for WebDevice {\n"
        "    fn features(&self) -> crate::Features {\n        self.features\n",
    )
    if cache_limits:
        source = replace_once(
            source, "features: map_wgt_features(device.features()),",
            "features: map_wgt_features(device.features()),\n"
            "                    limits: map_wgt_limits(device.limits()),",
        )
        source = replace_once(
            source, "features: wgt::Features,\n    /// Unique identifier for this Device.",
            "features: wgt::Features,\n"
            "    /// Limits negotiated at creation; immutable while this device lives.\n"
            "    limits: wgt::Limits,\n    /// Unique identifier for this Device.",
        )
        marker = "impl dispatch::DeviceInterface for WebDevice"
        start = source.index(marker)
        source = source[:start] + replace_once(
            source[start:], "map_wgt_limits(self.inner.limits())", "self.limits.clone()"
        )
    return source


def stage(source, dest, crate=None, reuse_materials=False, bevy_crate=None, cache_limits=False, direct_uniforms=False):
    source, dest = source.resolve(), dest.resolve()
    if dest == source or dest in source.parents:
        raise ValueError("Stage outside the source directory, or in a new build subdirectory")
    if dest.exists() and any(dest.iterdir()):
        raise ValueError("Build stage must be empty")
    archive = read_crate(CRATE, "wgpu", SHA256, crate)
    if direct_uniforms and not reuse_materials:
        raise ValueError("Direct uniform updates require material buffer reuse")
    renderer_archive = (read_crate(BEVY_CRATE, "bevy_render", BEVY_SHA, bevy_crate)
                        if reuse_materials else None)
    dest.mkdir(parents=True, exist_ok=True)
    for name in (".cargo", "src", "assets"):
        if (source / name).is_dir():
            shutil.copytree(source / name, dest / name)
    for name in ("index.html", "build.rs"):
        if (source / name).is_file():
            shutil.copyfile(source / name, dest / name)
    manifest = (source / "Cargo.toml").read_text(encoding="utf-8")
    if "[patch.crates-io]" in manifest:
        raise ValueError("Unexpected existing crate patch table; re-review required")
    patches = f'\n[patch.crates-io]\nwgpu = {{ path = "vendor/{CRATE}" }}\n'
    if renderer_archive is not None:
        patches += f'bevy_render = {{ path = "vendor/{BEVY_CRATE}" }}\n'
    (dest / "Cargo.toml").write_text(manifest + patches, encoding="utf-8")
    lock = (source / "Cargo.lock").read_text(encoding="utf-8")
    ident = f'name = "wgpu"\nversion = "{VERSION}"\n'
    lock = replace_once(lock, ident + 'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
                        + f'checksum = "{SHA256}"\n', ident)
    vendor = dest / "vendor"
    unpack_crate(archive, CRATE, vendor)
    if renderer_archive is not None:
        from material_fast_patch import patch
        ident = f'name = "bevy_render"\nversion = "{BEVY_VERSION}"\n'
        lock = replace_once(lock, ident + 'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
                            + f'checksum = "{BEVY_SHA}"\n', ident)
        unpack_crate(renderer_archive, BEVY_CRATE, vendor)
        material = vendor / BEVY_CRATE / "src/material_bind_groups.rs"
        patched = patch(material.read_text(encoding="utf-8"))
        if direct_uniforms:
            from patch_direct_uniform import patch as patch_uniform
            patched = patch_uniform(patched)
        material.write_text(patched, encoding="utf-8")
    (dest / "Cargo.lock").write_text(lock, encoding="utf-8")
    web = vendor / CRATE / "src/backend/webgpu.rs"
    web.write_text(device_patch(web.read_text(encoding="utf-8"), cache_limits), encoding="utf-8")
    return dest

if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--source", type=Path, default=Path.cwd())
    cli.add_argument("--stage", type=Path, required=True)
    cli.add_argument("--crate", type=Path, help="Optional local copy of the locked upstream archive")
    cli.add_argument("--reuse-materials", action="store_true", help="Opt into experimental buffer and bind group reuse")
    cli.add_argument("--bevy-crate", type=Path, help="Optional source archive for bevy_render")
    cli.add_argument("--cache-limits", action="store_true", help="Also cache immutable per-device limits")
    cli.add_argument("--direct-uniforms", action="store_true", help="Enable experimental direct POD update API")
    args = cli.parse_args()
    print(stage(args.source, args.stage, args.crate, args.reuse_materials, args.bevy_crate,
                args.cache_limits, args.direct_uniforms))
