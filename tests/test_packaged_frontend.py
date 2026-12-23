"""QA the exact two packaged frontend entrypoints with the existing JS suite."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

p = argparse.ArgumentParser()
p.add_argument("--bundle", type=Path, required=True)
p.add_argument("--out", type=Path, required=True)
a = p.parse_args()
root = a.bundle.resolve()
tests = Path(__file__).resolve().parent
gate = root / "test_led_perf.cjs"
manifest = root / "qa_release_manifest.json"
new = "420be1b4bd21875571e0978997c063923edbd6fe"
old = "8ca2f7bc4e7ebfd33cb1404cb171a0ca4b82796e"
subprocess.run(["node", str(gate), str(root/"candidate"),str(root/"baseline"),
                "--verify-only", "--expected-new="+new, "--expected-stock="+old,
                "--manifest="+str(manifest)],check=True)
results = {}
a.out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    for label, rev in (("candidate", new), ("baseline", old)):
        site = root/label
        exact = (site/"index.html").read_bytes()
        html = exact.decode()
        # Confirm actual referenced files exist before adapting the test module
        # import roots. HTML itself and all module bytes stay unmodified.
        paths = set(re.findall(r"""['"]\./([^'"]+(?:\.mjs|\.js))['"]""", html))
        assert any(path.endswith("tiktok_live_ui.mjs") for path in paths)
        assert any(path.endswith("show3d.js") for path in paths)
        assert any(path.endswith("show3d_webgpu.js") for path in paths)
        for path in paths:
            assert (site/path).is_file(), (label, path)
        assert not re.search("aftermovie|am-capture|am-toggle", html, re.I)
        dest = Path(tmp)/label
        (dest/"public").mkdir(parents=True)
        (dest/"tests").mkdir()
        (dest/"index.html").write_bytes(exact)
        source = site/("public" if label == "candidate" else rev)
        modules = sorted(source.glob("tiktok*.mjs"))
        assert len(modules) == 5
        for module in modules:
            shutil.copyfile(module, dest/"public"/module.name)
        for test in tests.glob("*.test.mjs"):
            shutil.copyfile(test, dest/"tests"/test.name)
        proc = subprocess.run(["node","--test","--test-reporter=tap", *map(str,sorted((dest/"tests").glob("*.test.mjs")))],
                              text=True, capture_output=True)
        (a.out/(label+".tap")).write_text(proc.stdout+proc.stderr)
        assert proc.returncode == 0, (label, proc.stdout[-2000:])
        count = re.search(r"^# pass (\d+)$",proc.stdout,re.M)
        assert count and int(count[1]) == 28
        results[label] = {"revision": rev, "tests_passed":int(count[1]),
            "html_sha256":hashlib.sha256(exact).hexdigest(),
            "referenced_paths":sorted(paths),
            "tiktok_module_sha256": {f.name:hashlib.sha256(f.read_bytes()).hexdigest() for f in modules}}
assert results["candidate"]["tiktok_module_sha256"] == results["baseline"]["tiktok_module_sha256"]
(a.out/"summary.json").write_text(json.dumps(results,indent=2)+"\n")
print("PASS exact frontend artifacts: 28/28 each, 5/5 TikTok modules byte-identical")
